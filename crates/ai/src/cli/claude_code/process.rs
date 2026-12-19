//! One running `claude` process: it starts, takes turns one at a time,
//! reports their events, and closes when it is idle or has failed.
//!
//! One task owns the child. It alone reads the tool's output, writes its
//! input, waits on the child and keeps the running turn; callers talk to it
//! over a channel. So accepting a turn, closing when idle and noticing that
//! the child ended happen one after the other, in that task, and cannot
//! cross. The task holds the process's place under the cap until it has
//! reaped the child.

use std::io::Write as _;
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::conversation_backend::{BackendEvent, ToolServerAccess, TurnEndReason};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;

use super::wire::{Input, control_answer_of_line, events_of_line, refuses_resume};

/// The name of our tool server in the tool's own list of servers.
const TOOL_SERVER_NAME: &str = "heem";
/// The longest a turn may go without a line from the tool. After that the
/// turn fails and the process is closed.
const TURN_SILENCE_LIMIT: Duration = Duration::from_secs(5 * 60);
/// How long the output is still read after the child has ended, for the
/// lines it wrote just before.
const DRAIN_LIMIT: Duration = Duration::from_secs(2);
/// The tool settings that name no tool server at all.
const NO_TOOL_SERVERS: &str = r#"{"mcpServers":{}}"#;

/// A place under the cap of running processes, given back when dropped.
pub(super) struct Slot(Arc<AtomicUsize>);

impl Slot {
    pub fn take(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count.clone())
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// What it takes to start a process.
pub(super) struct Launch {
    pub binary_path: PathBuf,
    pub home_dir: PathBuf,
    pub prompt: String,
    pub model_name: String,
    pub tool_server: Option<ToolServerAccess>,
    pub resume_session: Option<String>,
    /// The index in the conversation of the first turn this process takes:
    /// the turns of the processes before it are counted on.
    pub first_turn_index: u32,
    pub idle_timeout: Duration,
    /// How long a write to the tool's input may make no progress.
    pub input_write_limit: Duration,
    /// How long a throw away may wait for the tool's answer, whatever else
    /// the tool writes meanwhile.
    pub rewind_answer_limit: Duration,
    /// Held until the child is reaped.
    pub slot: Slot,
}

/// What a caller asks of the task that owns the child.
enum Request {
    StartTurn {
        text: String,
        reply: oneshot::Sender<Result<mpsc::UnboundedReceiver<BackendEvent>, PortError>>,
    },
    /// Stop the turn with this id, if it is still the running one.
    Interrupt {
        turn_id: u64,
    },
    /// Go back to before the turn with this index in the conversation. A
    /// running turn is interrupted first.
    ThrowAway {
        turn_index: u32,
        reply: oneshot::Sender<Result<(), PortError>>,
    },
    Close,
}

/// A throw-away that is not answered yet.
struct Rewind {
    /// The turn to go back to, counted from the first turn of this process.
    process_turn: usize,
    target_message_uuid: String,
    /// Set once the request is written, which waits for the running turn
    /// to end.
    request_id: Option<String>,
    /// The turn that was running, and how it really ended. Its end is told
    /// once the tool has answered: thrown away only when it went back.
    held_end: Option<(RunningTurn, TurnEndReason)>,
    reply: oneshot::Sender<Result<(), PortError>>,
    /// When the process is closed if the tool has not answered. Output
    /// does not move it.
    deadline: Instant,
}

impl Rewind {
    /// Tell the held turn how it ended and the caller how the rewind went.
    fn finish(self, outcome: Result<(), PortError>) {
        if let Some((held, reason)) = self.held_end {
            let reason = if outcome.is_ok() {
                TurnEndReason::ThrownAway
            } else {
                reason
            };
            let _ = held.events.send(BackendEvent::TurnEnded { reason });
        }
        let _ = self.reply.send(outcome);
    }
}

/// A message id that no other message of the session has: the time and a
/// count, in the shape of a version 4 id.
fn new_message_uuid() -> String {
    static NEXT_MESSAGE: AtomicU64 = AtomicU64::new(1);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_nanos()).ok())
        .unwrap_or(0);
    let hex = format!(
        "{nanos:016x}{:016x}",
        NEXT_MESSAGE.fetch_add(1, Ordering::SeqCst)
    );
    format!(
        "{}-{}-4{}-8{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    )
}

/// A handle to a running process. The task that owns the child ends when
/// it is closed, idle or silent too long, or when the child ends.
pub(super) struct Process {
    requests: mpsc::UnboundedSender<Request>,
    session_id: Arc<Mutex<Option<String>>>,
    /// The id of the running turn as the owning task sees it, 0 for none.
    running_turn: Arc<AtomicU64>,
    /// How many turns the conversation has, the earlier processes' included.
    turn_count: Arc<AtomicU32>,
    reaped: watch::Receiver<bool>,
    /// Started to resume a session.
    resumes: bool,
    /// The tool refused to resume the session: it does not know it.
    refused_resume: Arc<AtomicBool>,
}

/// The turn that is running, and where its events go.
struct RunningTurn {
    id: u64,
    events: mpsc::UnboundedSender<BackendEvent>,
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
/// leaves the tool to its default one (for a manual run only). The home is
/// absolute: the backend makes it so.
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
    /// Start the process and the task that owns it. Must run inside the
    /// runtime.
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
        let (requests, request_receiver) = mpsc::unbounded_channel();
        let session_id = Arc::new(Mutex::new(launch.resume_session.clone()));
        let (reaped_sender, reaped) = watch::channel(false);
        let running_turn = Arc::new(AtomicU64::new(0));
        let resumes = launch.resume_session.is_some();
        let refused_resume = Arc::new(AtomicBool::new(false));
        let turn_count = Arc::new(AtomicU32::new(launch.first_turn_index));
        tokio::spawn(own_child(Owned {
            child,
            stdin,
            stdout,
            requests: request_receiver,
            session_id: session_id.clone(),
            running_turn: running_turn.clone(),
            refused_resume: refused_resume.clone(),
            first_turn_index: launch.first_turn_index,
            turn_count: turn_count.clone(),
            idle_timeout: launch.idle_timeout,
            input_write_limit: launch.input_write_limit,
            rewind_answer_limit: launch.rewind_answer_limit,
            reaped: reaped_sender,
            slot: launch.slot,
            mcp_file,
        }));
        Ok(Arc::new(Self {
            requests,
            session_id,
            running_turn,
            turn_count,
            reaped,
            resumes,
            refused_resume,
        }))
    }

    /// Whether the process was started to resume a session.
    pub fn resumes(&self) -> bool {
        self.resumes
    }

    /// Whether the tool refused to resume the session, as it does not know it.
    pub fn refused_resume(&self) -> bool {
        self.refused_resume.load(Ordering::SeqCst)
    }

    /// How many turns the conversation has, the earlier processes' included.
    /// The next process counts on from here.
    pub fn turn_count(&self) -> u32 {
        self.turn_count.load(Ordering::SeqCst)
    }

    /// Whether the process still takes requests. A process that does not is
    /// closing, and holds its place until it is reaped.
    pub fn is_open(&self) -> bool {
        !self.requests.is_closed()
    }

    pub fn is_reaped(&self) -> bool {
        *self.reaped.borrow()
    }

    /// Wait until the child has ended and was reaped.
    pub async fn reaped(&self) {
        let mut reaped = self.reaped.clone();
        // An error means the task is gone, which it is only once reaped.
        let _ = reaped.wait_for(|done| *done).await;
    }

    /// The session id the tool gave, to resume from.
    pub fn session_id(&self) -> Option<String> {
        self.session_id.lock().unwrap().clone()
    }

    /// Send a turn. The events come on the receiver, up to and including
    /// `TurnEnded`. `None` says the process is closing: wait until it is
    /// reaped, and start another.
    pub async fn start_turn(
        &self,
        text: String,
    ) -> Result<Option<mpsc::UnboundedReceiver<BackendEvent>>, PortError> {
        let (reply, answer) = oneshot::channel();
        if self
            .requests
            .send(Request::StartTurn { text, reply })
            .is_err()
        {
            return Ok(None);
        }
        match answer.await {
            Ok(result) => result.map(Some),
            Err(_) => Ok(None),
        }
    }

    /// Ask the tool to stop the turn that is running now. Nothing happens
    /// between turns, nor to a later turn when this one has ended first.
    /// The turn is still running, and takes no other, until its result is
    /// read.
    pub fn interrupt(&self) {
        self.interrupt_turn(self.running_turn.load(Ordering::SeqCst));
    }

    /// Ask the tool to stop the turn with this id, if it is still running.
    pub(super) fn interrupt_turn(&self, turn_id: u64) {
        if turn_id != 0 {
            let _ = self.requests.send(Request::Interrupt { turn_id });
        }
    }

    /// Go back to before the turn with this index in the conversation, in
    /// this process, so the conversation goes on as if that turn and the
    /// later ones never happened. A turn that is running is interrupted
    /// first; it ends as thrown away only when the tool went back. A turn
    /// an earlier process took is refused. Returns when the tool has
    /// answered.
    pub async fn throw_away(&self, turn_index: u32) -> Result<(), PortError> {
        let (reply, answer) = oneshot::channel();
        self.requests
            .send(Request::ThrowAway { turn_index, reply })
            .map_err(|_| PortError::unavailable("claude is closing"))?;
        answer
            .await
            .map_err(|_| PortError::unavailable("claude ended before it answered"))?
    }

    /// Close the process. It keeps its place until the child is reaped.
    pub fn close(&self) {
        let _ = self.requests.send(Request::Close);
    }
}

/// All that the owning task holds.
struct Owned {
    child: Child,
    stdin: ChildStdin,
    stdout: ChildStdout,
    requests: mpsc::UnboundedReceiver<Request>,
    session_id: Arc<Mutex<Option<String>>>,
    running_turn: Arc<AtomicU64>,
    refused_resume: Arc<AtomicBool>,
    first_turn_index: u32,
    turn_count: Arc<AtomicU32>,
    idle_timeout: Duration,
    input_write_limit: Duration,
    rewind_answer_limit: Duration,
    reaped: watch::Sender<bool>,
    slot: Slot,
    mcp_file: Option<PrivateFile>,
}

/// Why the task stopped taking requests.
enum Ending {
    /// The child ended, or its pipes did: what it wrote is still read.
    Stopped,
    /// We end it, for this reason.
    Kill(&'static str),
}

/// Own the child until it is reaped.
async fn own_child(owned: Owned) {
    let Owned {
        mut child,
        mut stdin,
        stdout,
        mut requests,
        session_id,
        running_turn,
        refused_resume,
        first_turn_index,
        turn_count,
        idle_timeout,
        input_write_limit,
        rewind_answer_limit,
        reaped,
        slot,
        mcp_file,
    } = owned;
    // Each line the tool writes: a refusal to resume is noted.
    let note_refusal = |line: &str| {
        if refuses_resume(line) {
            refused_resume.store(true, Ordering::SeqCst);
        }
    };
    let mut output = BufReader::new(stdout).lines();
    let mut turn: Option<RunningTurn> = None;
    let mut last_activity = Instant::now();
    let mut next_request: u64 = 1;
    let mut next_turn: u64 = 1;
    // The id of the user message that started each turn of this process,
    // from the turn with index `first_turn_index` on.
    let mut turn_messages: Vec<String> = Vec::new();
    let mut rewind: Option<Rewind> = None;
    // What is still to be written to the tool's input. It is written a
    // piece at a time between the other work, so a tool that stops reading
    // does not hold up the output, the requests or the limits.
    let mut outgoing: Vec<u8> = Vec::new();
    let mut write_deadline = Instant::now();
    let ending = loop {
        let limit = if turn.is_some() {
            TURN_SILENCE_LIMIT
        } else {
            idle_timeout
        };
        let rewind_deadline = rewind.as_ref().map(|waiting| waiting.deadline);
        tokio::select! {
            biased;
            // Before the output, so a tool that keeps writing cannot hold
            // it off.
            () = tokio::time::sleep_until(rewind_deadline.unwrap_or(last_activity)),
                if rewind_deadline.is_some() => {
                break Ending::Kill("claude did not answer the throw away");
            }
            // Output next, so a line the tool wrote is read before its end.
            line = output.next_line() => match line {
                Ok(Some(line)) => {
                    last_activity = Instant::now();
                    note_refusal(&line);
                    answer_rewind(&line, &mut rewind, &mut turn_messages, &turn_count, first_turn_index);
                    let held = hand_on(&line, &mut turn, &session_id, &running_turn, rewind.is_some());
                    if let Some(waiting) = rewind.as_mut()
                        && held.is_some()
                    {
                        waiting.held_end = held;
                    }
                    // The turn that was in the way has ended: go back now.
                    if turn.is_none()
                        && let Some(waiting) = rewind.as_mut()
                        && waiting.request_id.is_none()
                    {
                        let line = start_rewind(waiting, &mut next_request);
                        queue_line(&mut outgoing, &mut write_deadline, input_write_limit, &line);
                    }
                }
                _ => break Ending::Stopped,
            },
            _ = child.wait() => break Ending::Stopped,
            written = stdin.write(&outgoing), if !outgoing.is_empty() => match written {
                Ok(count) if count > 0 => {
                    outgoing.drain(..count);
                    write_deadline = Instant::now() + input_write_limit;
                }
                _ => break Ending::Stopped,
            },
            () = tokio::time::sleep_until(write_deadline), if !outgoing.is_empty() => {
                break Ending::Kill("claude stopped reading its input");
            }
            request = requests.recv() => match request {
                Some(Request::StartTurn { text, reply }) => {
                    if turn.is_some() {
                        let _ = reply.send(Err(PortError::refused("a turn is already running")));
                        continue;
                    }
                    if rewind.is_some() {
                        let _ = reply.send(Err(PortError::refused("a throw away is running")));
                        continue;
                    }
                    let message_uuid = new_message_uuid();
                    turn_messages.push(message_uuid.clone());
                    turn_count.fetch_add(1, Ordering::SeqCst);
                    queue_line(
                        &mut outgoing,
                        &mut write_deadline,
                        input_write_limit,
                        &Input::user(text, message_uuid).to_line(),
                    );
                    let (sender, receiver) = mpsc::unbounded_channel();
                    let _ = sender.send(BackendEvent::TurnStarted);
                    turn = Some(RunningTurn {
                        id: next_turn,
                        events: sender,
                    });
                    running_turn.store(next_turn, Ordering::SeqCst);
                    next_turn += 1;
                    last_activity = Instant::now();
                    let _ = reply.send(Ok(receiver));
                }
                Some(Request::Interrupt { turn_id }) => {
                    // An interrupt for a turn that has ended is dropped.
                    if turn.as_ref().is_some_and(|turn| turn.id == turn_id) {
                        let line = Input::interrupt(format!("interrupt-{next_request}")).to_line();
                        next_request += 1;
                        queue_line(&mut outgoing, &mut write_deadline, input_write_limit, &line);
                    }
                }
                Some(Request::ThrowAway { turn_index, reply }) => {
                    if rewind.is_some() {
                        let _ = reply.send(Err(PortError::refused("a throw away is running")));
                        continue;
                    }
                    // Message ids do not carry over to a restarted process.
                    let Some(index) = turn_index.checked_sub(first_turn_index) else {
                        let _ = reply.send(Err(PortError::refused(
                            "the turn was taken before claude restarted, and cannot be thrown away",
                        )));
                        continue;
                    };
                    let index = usize::try_from(index).unwrap_or(usize::MAX);
                    let Some(target) = turn_messages.get(index).cloned() else {
                        let _ = reply.send(Err(PortError::not_found("no such turn")));
                        continue;
                    };
                    let mut waiting = Rewind {
                        process_turn: index,
                        target_message_uuid: target,
                        request_id: None,
                        held_end: None,
                        reply,
                        deadline: Instant::now() + rewind_answer_limit,
                    };
                    // The tool goes back only between turns.
                    let line = if turn.is_some() {
                        let line = Input::interrupt(format!("interrupt-{next_request}")).to_line();
                        next_request += 1;
                        line
                    } else {
                        start_rewind(&mut waiting, &mut next_request)
                    };
                    queue_line(&mut outgoing, &mut write_deadline, input_write_limit, &line);
                    rewind = Some(waiting);
                }
                Some(Request::Close) | None => break Ending::Kill("claude was closed"),
            },
            () = tokio::time::sleep_until(last_activity + limit) => {
                break Ending::Kill("claude went silent");
            }
        }
    };
    // No more requests: a caller that waits starts another process once
    // this one is reaped. The input closes with it.
    drop(requests);
    drop(stdin);
    let reason = match ending {
        Ending::Stopped => {
            // Read what the tool wrote before it ended, such as the result
            // of the turn.
            let _ = tokio::time::timeout(DRAIN_LIMIT, async {
                while let Ok(Some(line)) = output.next_line().await {
                    note_refusal(&line);
                    answer_rewind(
                        &line,
                        &mut rewind,
                        &mut turn_messages,
                        &turn_count,
                        first_turn_index,
                    );
                    let held = hand_on(
                        &line,
                        &mut turn,
                        &session_id,
                        &running_turn,
                        rewind.is_some(),
                    );
                    if let Some(waiting) = rewind.as_mut()
                        && held.is_some()
                    {
                        waiting.held_end = held;
                    }
                }
            })
            .await;
            "claude stopped"
        }
        Ending::Kill(reason) => reason,
    };
    let _ = child.start_kill();
    let _ = child.wait().await;
    // A turn whose result was not read ends here, once.
    running_turn.store(0, Ordering::SeqCst);
    if let Some(turn) = turn.take() {
        let _ = turn.events.send(BackendEvent::TurnEnded {
            reason: TurnEndReason::Failed(reason.to_string()),
        });
    }
    if let Some(waiting) = rewind.take() {
        waiting.finish(Err(PortError::unavailable(reason)));
    }
    drop(mcp_file);
    // The place is free before anyone is told, so a waiting caller can
    // take it.
    drop(slot);
    let _ = reaped.send(true);
}

/// If the line is the tool's answer to the waiting throw away, finish it:
/// on success the turns from the one thrown away on are forgotten.
fn answer_rewind(
    line: &str,
    rewind: &mut Option<Rewind>,
    turn_messages: &mut Vec<String>,
    turn_count: &AtomicU32,
    first_turn_index: u32,
) {
    let Some((request_id, outcome)) = control_answer_of_line(line) else {
        return;
    };
    let Some(done) =
        rewind.take_if(|waiting| waiting.request_id.as_deref() == Some(request_id.as_str()))
    else {
        return;
    };
    if outcome.is_ok() {
        turn_messages.truncate(done.process_turn);
        let kept = u32::try_from(turn_messages.len()).unwrap_or(u32::MAX);
        turn_count.store(first_turn_index + kept, Ordering::SeqCst);
    }
    done.finish(
        outcome.map_err(|reason| PortError::other(format!("claude did not go back: {reason}"))),
    );
}

/// The line that asks the tool to go back, and the id to know its answer by.
fn start_rewind(rewind: &mut Rewind, next_request: &mut u64) -> String {
    let request_id = format!("rewind-{next_request}");
    *next_request += 1;
    rewind.request_id = Some(request_id.clone());
    Input::rewind(request_id, rewind.target_message_uuid.clone()).to_line()
}

/// Hand the events of one line to the running turn. The turn ends with its
/// result. While a throw away waits (`hold_end`), the end is not told but
/// given back with the turn, to be told once the tool has answered.
fn hand_on(
    line: &str,
    turn: &mut Option<RunningTurn>,
    session_id: &Mutex<Option<String>>,
    running_turn: &AtomicU64,
    hold_end: bool,
) -> Option<(RunningTurn, TurnEndReason)> {
    for event in events_of_line(line) {
        if let BackendEvent::SessionId(id) = &event {
            *session_id.lock().unwrap() = Some(id.clone());
        }
        let Some(running) = turn.as_ref() else {
            continue;
        };
        if let BackendEvent::TurnEnded { reason } = event {
            running_turn.store(0, Ordering::SeqCst);
            let ended = turn.take()?;
            if hold_end {
                return Some((ended, reason));
            }
            let _ = ended.events.send(BackendEvent::TurnEnded { reason });
        } else {
            let _ = running.events.send(event);
        }
    }
    None
}

/// Add a line to what is still to be written. The deadline starts when
/// the input has nothing waiting, and moves on with each piece written.
fn queue_line(outgoing: &mut Vec<u8>, deadline: &mut Instant, limit: Duration, line: &str) {
    if outgoing.is_empty() {
        *deadline = Instant::now() + limit;
    }
    outgoing.extend_from_slice(line.as_bytes());
}
