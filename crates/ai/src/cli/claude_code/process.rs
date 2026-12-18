//! One running `claude` process: it starts, takes turns one at a time,
//! reports their events, and closes when it is idle or has failed.
//!
//! Everything that changes while the process runs sits in one state,
//! behind one lock: idle, in a turn, or closing. A turn is accepted, an
//! idle close is decided and a failure is recorded only under that lock, so
//! they cannot cross each other.

use std::io::Write as _;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use heem_core::ports::PortError;
use heem_core::ports::conversation_backend::{BackendEvent, ToolServerAccess, TurnEndReason};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{Notify, mpsc};

use super::wire::{Input, events_of_line};

/// The name of our tool server in the tool's own list of servers.
const TOOL_SERVER_NAME: &str = "heem";
/// The longest a turn may go without a line from the tool. After that the
/// turn fails and the process is closed.
const TURN_SILENCE_LIMIT: Duration = Duration::from_secs(5 * 60);
/// The tool settings that name no tool server at all.
const NO_TOOL_SERVERS: &str = r#"{"mcpServers":{}}"#;

/// What it takes to start a process.
pub(super) struct Launch {
    pub binary_path: PathBuf,
    pub home_dir: PathBuf,
    pub prompt: String,
    pub model_name: String,
    pub tool_server: Option<ToolServerAccess>,
    pub resume_session: Option<String>,
    pub idle_timeout: Duration,
}

/// What the process and its tasks share.
struct Shared {
    state: Mutex<State>,
    /// Woken when the process is closing, so the child is killed.
    closing: Notify,
}

struct State {
    phase: Phase,
    /// The last line from the tool, or the start of the turn or the process.
    last_activity: Instant,
    session_id: Option<String>,
}

enum Phase {
    /// No turn runs.
    Idle,
    /// A turn runs, until its result is read. The events go to the sender.
    InTurn(mpsc::UnboundedSender<BackendEvent>),
    /// The process is closed or closing. It takes no turn.
    Closing,
}

impl Shared {
    /// Close the process. A turn that runs ends with one failure.
    fn close(&self, reason: &str) {
        self.close_locked(&mut self.state.lock().unwrap(), reason);
    }

    fn close_locked(&self, state: &mut State, reason: &str) {
        if let Phase::InTurn(sender) = std::mem::replace(&mut state.phase, Phase::Closing) {
            let _ = sender.send(BackendEvent::TurnEnded {
                reason: TurnEndReason::Failed(reason.to_string()),
            });
        }
        self.closing.notify_one();
    }
}

pub(super) struct Process {
    shared: Arc<Shared>,
    /// The lines for the tool's standard input, written in order by one task.
    lines: mpsc::UnboundedSender<String>,
    next_request: AtomicU64,
}

/// A file that only we can read, removed when it is dropped.
struct PrivateFile(PathBuf);

impl PrivateFile {
    fn create(folder: &Path, contents: &str) -> std::io::Result<Self> {
        static NEXT_FILE: AtomicU64 = AtomicU64::new(1);
        let path = folder.join(format!(
            "heem-mcp-{}-{}.json",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::SeqCst)
        ));
        // A file left by a run that crashed has the same name.
        let _ = std::fs::remove_file(&path);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        options.mode(0o600);
        let mut file = options.open(&path)?;
        let private = Self(path);
        file.write_all(contents.as_bytes())?;
        Ok(private)
    }
}

impl Drop for PrivateFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The settings that give the tool our tool server and nothing else.
fn mcp_config(access: &ToolServerAccess) -> String {
    serde_json::json!({
        "mcpServers": {
            TOOL_SERVER_NAME: {
                "type": "http",
                "url": access.url,
                "headers": { "Authorization": format!("Bearer {}", access.conversation_key) },
            }
        }
    })
    .to_string()
}

/// The arguments of a process. `mcp_config` is a path or the settings
/// themselves; the key of the tool server never goes here, so the process
/// list does not show it.
pub(super) fn arguments(launch: &Launch, mcp_config: &str) -> Vec<String> {
    let mut arguments: Vec<String> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--system-prompt",
    ]
    .map(String::from)
    .to_vec();
    arguments.push(launch.prompt.clone());
    arguments.extend(["--model".to_string(), launch.model_name.clone()]);
    // No built-in tools, no settings files, no skills or commands: only
    // our tool server.
    arguments.extend(
        [
            "--tools",
            "",
            "--setting-sources",
            "",
            "--disable-slash-commands",
            "--strict-mcp-config",
        ]
        .map(String::from),
    );
    arguments.extend(["--mcp-config".to_string(), mcp_config.to_string()]);
    if launch.tool_server.is_some() {
        arguments.extend([
            "--allowedTools".to_string(),
            format!("mcp__{TOOL_SERVER_NAME}"),
        ]);
    }
    if let Some(session) = &launch.resume_session {
        arguments.extend(["--resume".to_string(), session.clone()]);
    }
    arguments
}

/// A command that runs the tool in its own home folder. An empty home
/// leaves the tool to its default one (for a manual run only).
pub(super) fn command(binary_path: &Path, home_dir: &Path) -> Command {
    let mut command = Command::new(binary_path);
    if !home_dir.as_os_str().is_empty() {
        // A start fails, with its own message, when this cannot be made.
        let _ = std::fs::create_dir_all(home_dir);
        command
            .env("CLAUDE_CONFIG_DIR", home_dir)
            .current_dir(home_dir);
    }
    command
}

impl Process {
    /// Start the process and the tasks that write to it, read it and watch
    /// it. Must run inside the runtime.
    pub fn start(launch: Launch) -> Result<Arc<Self>, PortError> {
        let file_folder = if launch.home_dir.as_os_str().is_empty() {
            std::env::temp_dir()
        } else {
            std::fs::create_dir_all(&launch.home_dir).map_err(|error| {
                PortError::other(format!("cannot make the tool's home: {error}"))
            })?;
            launch.home_dir.clone()
        };
        // The key goes in a private file, removed when the process closes.
        let mcp_file = launch
            .tool_server
            .as_ref()
            .map(|access| PrivateFile::create(&file_folder, &mcp_config(access)))
            .transpose()
            .map_err(|error| {
                PortError::other(format!("cannot write the tool settings: {error}"))
            })?;
        let mcp_argument = mcp_file.as_ref().map_or_else(
            || NO_TOOL_SERVERS.to_string(),
            |file| file.0.display().to_string(),
        );
        let mut child = command(&launch.binary_path, &launch.home_dir)
            .args(arguments(&launch, &mcp_argument))
            // The tool's own memory and its search for tools stay off.
            .env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")
            .env("ENABLE_TOOL_SEARCH", "false")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| PortError::unavailable(format!("cannot start claude: {error}")))?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(PortError::other("claude has no standard input or output"));
        };
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                phase: Phase::Idle,
                last_activity: Instant::now(),
                session_id: launch.resume_session.clone(),
            }),
            closing: Notify::new(),
        });
        let (lines, line_receiver) = mpsc::unbounded_channel();
        tokio::spawn(write_input(shared.clone(), stdin, line_receiver));
        tokio::spawn(read_output(shared.clone(), BufReader::new(stdout)));
        tokio::spawn(watch(shared.clone(), child, launch.idle_timeout, mcp_file));
        Ok(Arc::new(Self {
            shared,
            lines,
            next_request: AtomicU64::new(1),
        }))
    }

    pub fn is_alive(&self) -> bool {
        !matches!(self.shared.state.lock().unwrap().phase, Phase::Closing)
    }

    /// The session id the tool gave, to resume from.
    pub fn session_id(&self) -> Option<String> {
        self.shared.state.lock().unwrap().session_id.clone()
    }

    /// Send a turn. The events come on the receiver, up to and including
    /// `TurnEnded`. `None` says the process is closing: start another.
    pub fn start_turn(
        &self,
        text: String,
    ) -> Result<Option<mpsc::UnboundedReceiver<BackendEvent>>, PortError> {
        let mut state = self.shared.state.lock().unwrap();
        match state.phase {
            Phase::Closing => return Ok(None),
            Phase::InTurn(_) => return Err(PortError::refused("a turn is already running")),
            Phase::Idle => {}
        }
        if self.lines.send(Input::user(text).to_line()).is_err() {
            self.shared.close_locked(&mut state, "claude stopped");
            return Ok(None);
        }
        let (sender, receiver) = mpsc::unbounded_channel();
        let _ = sender.send(BackendEvent::TurnStarted);
        state.phase = Phase::InTurn(sender);
        state.last_activity = Instant::now();
        Ok(Some(receiver))
    }

    /// Ask the tool to stop the running turn. Nothing happens between turns.
    /// The turn is still running, and takes no other, until its result is
    /// read.
    pub fn interrupt(&self) -> Result<(), PortError> {
        let state = self.shared.state.lock().unwrap();
        if !matches!(state.phase, Phase::InTurn(_)) {
            return Ok(());
        }
        let request = self.next_request.fetch_add(1, Ordering::SeqCst);
        self.lines
            .send(Input::interrupt(format!("interrupt-{request}")).to_line())
            .map_err(|_| PortError::unavailable("claude is not running"))
    }

    /// Close the process.
    pub fn close(&self) {
        self.shared.close("claude was closed");
    }
}

/// Write the lines to the tool, in order. A write that fails closes the
/// process.
async fn write_input(
    shared: Arc<Shared>,
    mut stdin: ChildStdin,
    mut lines: mpsc::UnboundedReceiver<String>,
) {
    while let Some(line) = lines.recv().await {
        if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
            shared.close("cannot write to claude");
            return;
        }
    }
}

/// Read the lines of the tool and hand the events to the running turn. When
/// the output ends in the middle of a turn, the turn failed.
async fn read_output(shared: Arc<Shared>, stdout: BufReader<tokio::process::ChildStdout>) {
    let mut lines = stdout.lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let events = events_of_line(&line);
        let mut state = shared.state.lock().unwrap();
        state.last_activity = Instant::now();
        for event in events {
            if let BackendEvent::SessionId(id) = &event {
                state.session_id = Some(id.clone());
            }
            let ends = matches!(event, BackendEvent::TurnEnded { .. });
            if let Phase::InTurn(sender) = &state.phase {
                let _ = sender.send(event);
                if ends {
                    state.phase = Phase::Idle;
                }
            }
        }
    }
    shared.close("claude stopped");
}

/// Own the child: close it when asked, when it has been idle too long or
/// when a turn has been silent too long.
async fn watch(
    shared: Arc<Shared>,
    mut child: Child,
    idle_timeout: Duration,
    _mcp_file: Option<PrivateFile>,
) {
    loop {
        let deadline = {
            let state = shared.state.lock().unwrap();
            match state.phase {
                Phase::Closing => break,
                Phase::InTurn(_) => state.last_activity + TURN_SILENCE_LIMIT,
                Phase::Idle => state.last_activity + idle_timeout,
            }
        };
        tokio::select! {
            _ = child.wait() => {
                shared.close("claude stopped");
                break;
            }
            () = shared.closing.notified() => break,
            () = tokio::time::sleep_until(tokio::time::Instant::from_std(deadline)) => {
                // Decided under the lock: a turn that was just accepted is
                // not silent.
                let mut state = shared.state.lock().unwrap();
                let silent = state.last_activity.elapsed();
                let expired = match state.phase {
                    Phase::InTurn(_) => silent >= TURN_SILENCE_LIMIT,
                    Phase::Idle => silent >= idle_timeout,
                    Phase::Closing => false,
                };
                if expired {
                    shared.close_locked(&mut state, "claude went silent");
                }
            }
        }
    }
    let _ = child.kill().await;
}
