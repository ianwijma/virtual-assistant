//! One running `claude` process: it starts, takes turns one at a time,
//! reports their events, and closes when it is idle or has failed.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    /// Where the events of the running turn go. Empty between turns.
    turn: Mutex<TurnSlot>,
    last_used: Mutex<Instant>,
    session_id: Mutex<Option<String>>,
    alive: AtomicBool,
    kill: Notify,
    next_request: AtomicU64,
}

#[derive(Default)]
struct TurnSlot {
    sender: Option<mpsc::UnboundedSender<BackendEvent>>,
    interrupted: bool,
}

pub(super) struct Process {
    shared: Arc<Shared>,
    stdin: tokio::sync::Mutex<ChildStdin>,
}

/// The settings that give the tool our tool server and nothing else.
fn mcp_config(tool_server: Option<&ToolServerAccess>) -> String {
    let servers = match tool_server {
        Some(access) => serde_json::json!({
            TOOL_SERVER_NAME: {
                "type": "http",
                "url": access.url,
                "headers": { "Authorization": format!("Bearer {}", access.conversation_key) },
            }
        }),
        None => serde_json::json!({}),
    };
    serde_json::json!({ "mcpServers": servers }).to_string()
}

/// The arguments of a process.
pub(super) fn arguments(launch: &Launch) -> Vec<String> {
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
    // No built-in tools, no settings files: only our tool server.
    arguments.extend(
        [
            "--tools",
            "",
            "--setting-sources",
            "",
            "--strict-mcp-config",
        ]
        .map(String::from),
    );
    arguments.extend([
        "--mcp-config".to_string(),
        mcp_config(launch.tool_server.as_ref()),
    ]);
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
    /// Start the process and the tasks that read it and watch it.
    pub async fn start(launch: Launch) -> Result<Arc<Self>, PortError> {
        if !launch.home_dir.as_os_str().is_empty() {
            std::fs::create_dir_all(&launch.home_dir).map_err(|error| {
                PortError::other(format!("cannot make the tool's home: {error}"))
            })?;
        }
        let mut child = command(&launch.binary_path, &launch.home_dir)
            .args(arguments(&launch))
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
            turn: Mutex::new(TurnSlot::default()),
            last_used: Mutex::new(Instant::now()),
            session_id: Mutex::new(launch.resume_session.clone()),
            alive: AtomicBool::new(true),
            kill: Notify::new(),
            next_request: AtomicU64::new(1),
        });
        tokio::spawn(read_output(shared.clone(), BufReader::new(stdout)));
        tokio::spawn(watch(shared.clone(), child, launch.idle_timeout));
        Ok(Arc::new(Self {
            shared,
            stdin: tokio::sync::Mutex::new(stdin),
        }))
    }

    pub fn is_alive(&self) -> bool {
        self.shared.alive.load(Ordering::SeqCst)
    }

    /// The session id the tool gave, to resume from.
    pub fn session_id(&self) -> Option<String> {
        self.shared.session_id.lock().unwrap().clone()
    }

    /// Send a turn. The events come on the receiver, up to and including
    /// `TurnEnded`.
    pub async fn start_turn(
        &self,
        text: String,
    ) -> Result<mpsc::UnboundedReceiver<BackendEvent>, PortError> {
        if !self.is_alive() {
            return Err(PortError::unavailable("claude is not running"));
        }
        let (sender, receiver) = mpsc::unbounded_channel();
        {
            let mut slot = self.shared.turn.lock().unwrap();
            if slot.sender.is_some() {
                return Err(PortError::refused("a turn is already running"));
            }
            let _ = sender.send(BackendEvent::TurnStarted);
            slot.sender = Some(sender);
            slot.interrupted = false;
        }
        if let Err(error) = self.write(&Input::user(text)).await {
            self.shared.turn.lock().unwrap().sender = None;
            self.shared.kill.notify_one();
            return Err(error);
        }
        Ok(receiver)
    }

    /// Ask the tool to stop the running turn. Nothing happens between turns.
    pub async fn interrupt(&self) -> Result<(), PortError> {
        {
            let mut slot = self.shared.turn.lock().unwrap();
            if slot.sender.is_none() {
                return Ok(());
            }
            slot.interrupted = true;
        }
        let request = self.shared.next_request.fetch_add(1, Ordering::SeqCst);
        self.write(&Input::interrupt(format!("interrupt-{request}")))
            .await
    }

    /// Close the process.
    pub fn close(&self) {
        self.shared.kill.notify_one();
    }

    async fn write(&self, input: &Input) -> Result<(), PortError> {
        let mut stdin = self.stdin.lock().await;
        stdin
            .write_all(input.to_line().as_bytes())
            .await
            .map_err(|error| PortError::unavailable(format!("cannot write to claude: {error}")))?;
        stdin
            .flush()
            .await
            .map_err(|error| PortError::unavailable(format!("cannot write to claude: {error}")))
    }
}

/// Read the lines of the tool and hand the events to the running turn. When
/// the output ends in the middle of a turn, the turn failed.
async fn read_output(shared: Arc<Shared>, stdout: BufReader<tokio::process::ChildStdout>) {
    let mut lines = stdout.lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let interrupted = shared.turn.lock().unwrap().interrupted;
        for event in events_of_line(&line, interrupted) {
            if let BackendEvent::SessionId(id) = &event {
                *shared.session_id.lock().unwrap() = Some(id.clone());
            }
            let ends = matches!(event, BackendEvent::TurnEnded { .. });
            let mut slot = shared.turn.lock().unwrap();
            if let Some(sender) = &slot.sender {
                let _ = sender.send(event);
            }
            if ends {
                slot.sender = None;
                slot.interrupted = false;
                *shared.last_used.lock().unwrap() = Instant::now();
            }
        }
    }
    shared.alive.store(false, Ordering::SeqCst);
    if let Some(sender) = shared.turn.lock().unwrap().sender.take() {
        let _ = sender.send(BackendEvent::TurnEnded {
            reason: TurnEndReason::Failed("claude stopped".to_string()),
        });
    }
}

/// Own the child: close it when asked or when it has been idle too long.
async fn watch(shared: Arc<Shared>, mut child: Child, idle_timeout: Duration) {
    loop {
        let idle = shared.last_used.lock().unwrap().elapsed();
        tokio::select! {
            _ = child.wait() => break,
            () = shared.kill.notified() => {
                let _ = child.kill().await;
                break;
            }
            () = tokio::time::sleep(idle_timeout.saturating_sub(idle)) => {
                let busy = shared.turn.lock().unwrap().sender.is_some();
                if busy {
                    *shared.last_used.lock().unwrap() = Instant::now();
                } else if shared.last_used.lock().unwrap().elapsed() >= idle_timeout {
                    let _ = child.kill().await;
                    break;
                }
            }
        }
    }
    shared.alive.store(false, Ordering::SeqCst);
}
