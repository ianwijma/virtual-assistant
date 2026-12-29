//! Claude Code as a conversation backend. One running `claude` process
//! serves one conversation, over its stream-json protocol. See
//! `docs/design/technical/harness/backends.md`.
//!
//! Real now: open, start a turn, interrupt, throw a turn away, check and
//! close. Add to a turn, copy and answer refuse until a part needs them.

mod process;
#[cfg(test)]
mod tests;
mod usage;
mod wire;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use futures::StreamExt as _;
use heem_core::ports::conversation_backend::{
    BackendAbilities, BackendCheck, BackendConversationId, BackendEvent, BackendQuestionId,
    Compaction, ConversationBackend, LoopRunner, OpenConversation, ProcessShare, ThrowAway,
    ToolAccess, ToolServerAccess, TurnInput, TurnMark,
};
use heem_core::ports::{PortError, Stream, boxed};
use process::{Launch, Process, Slot, command};
use serde::Deserialize;

pub use usage::plan_usage;

/// How long a process may stay unused before it is closed.
const IDLE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// How long a write to the tool's input may make no progress. After that
/// the tool is taken to have stopped reading, and the process is closed.
const INPUT_WRITE_LIMIT: Duration = Duration::from_secs(30);
/// How long a throw away waits for the tool's answer, the interrupt of a
/// running turn included. Other output from the tool does not extend it.
/// After that the throw away fails and the process is closed.
const REWIND_ANSWER_LIMIT: Duration = Duration::from_secs(60);
/// What a running process takes, in bytes: the top of the 200 to 360 MB
/// that was measured.
const BYTES_PER_PROCESS: u64 = 360 * 1024 * 1024;

/// Where the tool is and where it keeps its sign-in. The backend does not
/// look for either.
#[derive(Clone, Debug)]
pub struct ClaudeCodeConfig {
    /// The `claude` binary.
    pub binary_path: PathBuf,
    /// The tool's own home folder, given to it as `CLAUDE_CONFIG_DIR`.
    /// Empty leaves the tool to its default home, for a manual run only.
    pub home_dir: PathBuf,
    /// How long a process may stay unused. The default is 10 minutes.
    pub idle_timeout: Duration,
    /// How long a write to the tool's input may make no progress. The
    /// default is 30 seconds.
    pub input_write_limit: Duration,
    /// How long a throw away waits for the tool's answer. The default is
    /// 60 seconds.
    pub rewind_answer_limit: Duration,
    /// The most processes at once. Without it, the free memory sets it.
    pub max_processes: Option<usize>,
}

impl ClaudeCodeConfig {
    pub fn new(binary_path: PathBuf, home_dir: PathBuf) -> Self {
        Self {
            binary_path,
            home_dir,
            idle_timeout: IDLE_TIMEOUT,
            input_write_limit: INPUT_WRITE_LIMIT,
            rewind_answer_limit: REWIND_ANSWER_LIMIT,
            max_processes: None,
        }
    }
}

/// One open conversation.
struct Conversation {
    open: OpenConversation,
    process: Option<Arc<Process>>,
}

/// The backend for Claude Code.
pub struct ClaudeCodeBackend {
    config: ClaudeCodeConfig,
    conversations: Mutex<HashMap<String, Conversation>>,
    next_id: AtomicU64,
    /// The processes whose child is not reaped yet, closing ones included.
    live_processes: Arc<AtomicUsize>,
}

/// The process of a conversation, as `process_for` finds it.
enum Found {
    /// Running, or just started.
    Ready(Arc<Process>),
    /// Closing: the next starts once this one is reaped.
    Closing(Arc<Process>),
}

impl ClaudeCodeBackend {
    pub fn new(mut config: ClaudeCodeConfig) -> Self {
        // The tool reads a relative path from inside its home, which is
        // also its working folder, so the home is made absolute first.
        if !config.home_dir.as_os_str().is_empty()
            && let Ok(home_dir) = std::path::absolute(&config.home_dir)
        {
            config.home_dir = home_dir;
        }
        Self {
            config,
            conversations: Mutex::new(HashMap::new()),
            next_id: AtomicU64::new(1),
            live_processes: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// The most processes that may run at once.
    fn process_cap(&self) -> usize {
        self.config
            .max_processes
            .unwrap_or_else(|| cap_for_free_memory(free_memory_bytes()))
    }

    /// The running process of a conversation, started when there is none.
    /// The count against the cap, the start and the publishing of the
    /// process all happen under the one lock of the table, so two starts
    /// cannot both take the last place or replace each other's process. A
    /// process counts until its child is reaped, also after its
    /// conversation was closed, and a conversation's next process starts
    /// only once the last one is reaped.
    fn process_for(&self, conversation: &BackendConversationId) -> Result<Found, PortError> {
        let mut conversations = self.conversations.lock().unwrap();
        let entry = conversations
            .get_mut(&conversation.0)
            .ok_or_else(|| PortError::not_found("no such conversation"))?;
        if let Some(process) = &entry.process {
            if process.is_open() {
                return Ok(Found::Ready(process.clone()));
            }
            if !process.is_reaped() {
                return Ok(Found::Closing(process.clone()));
            }
        }
        if self.live_processes.load(Ordering::SeqCst) >= self.process_cap() {
            return Err(PortError::unavailable(
                "too many Claude Code processes are running",
            ));
        }
        // A process that ended is started again where it left off.
        let resume_session = entry
            .process
            .as_ref()
            .and_then(|process| process.session_id())
            .or_else(|| entry.open.resume_session.clone());
        // The turns of the conversation are counted on across processes.
        let first_turn_index = entry
            .process
            .as_ref()
            .map_or(0, |process| process.turn_count());
        let process = Process::start(Launch {
            binary_path: self.config.binary_path.clone(),
            home_dir: self.config.home_dir.clone(),
            prompt: entry.open.prompt.clone(),
            model_name: entry.open.model_name.clone(),
            tool_server: entry.open.tool_server.clone(),
            resume_session,
            first_turn_index,
            idle_timeout: self.config.idle_timeout,
            input_write_limit: self.config.input_write_limit,
            rewind_answer_limit: self.config.rewind_answer_limit,
            slot: Slot::take(&self.live_processes),
        })?;
        entry.process = Some(process.clone());
        Ok(Found::Ready(process))
    }

    fn running_process(&self, conversation: &BackendConversationId) -> Option<Arc<Process>> {
        self.conversations
            .lock()
            .unwrap()
            .get(&conversation.0)
            .and_then(|entry| entry.process.clone())
    }

    /// Run the tool with the arguments and read what it prints.
    async fn run_tool(&self, arguments: &[&str]) -> Option<String> {
        let output = command(&self.config.binary_path, &self.config.home_dir)
            .args(arguments)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .output()
            .await
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

/// How many processes the free memory holds, at least 1.
pub(crate) fn cap_for_free_memory(free_bytes: Option<u64>) -> usize {
    let count = free_bytes.map_or(1, |bytes| bytes / BYTES_PER_PROCESS);
    usize::try_from(count).unwrap_or(usize::MAX).max(1)
}

/// The memory that is free, from the system, where it can be read.
pub fn free_memory_bytes() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text
        .lines()
        .find(|line| line.starts_with("MemAvailable:"))?;
    let kibibytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kibibytes * 1024)
}

fn refusal(what: &str) -> PortError {
    PortError::refused(format!("Claude Code does not support {what} yet"))
}

/// The tool does not know the session it was started to resume.
fn resume_refused() -> PortError {
    PortError::not_found("Claude Code has no conversation with this session id")
}

#[derive(Deserialize)]
struct AuthStatus {
    #[serde(rename = "loggedIn", default)]
    logged_in: bool,
}

#[async_trait::async_trait]
impl ConversationBackend for ClaudeCodeBackend {
    fn abilities(&self) -> BackendAbilities {
        BackendAbilities {
            loop_runner: LoopRunner::Vendor,
            // Throwing a turn away works in the running process. Copying,
            // and so prepared turns, are not built (decision 1802).
            throw_away: ThrowAway::AtOnce,
            copy: false,
            replaces_vendor_prompt: true,
            compaction: Compaction::Vendor,
            tool_access: ToolAccess::ToolServer,
            conversations_per_process: ProcessShare::One,
            prepared_turns: false,
        }
    }

    async fn check(&self) -> Result<BackendCheck, PortError> {
        let installed_version = self
            .run_tool(&["--version"])
            .await
            .and_then(|text| text.split_whitespace().next().map(str::to_string));
        if installed_version.is_none() {
            return Ok(BackendCheck {
                installed_version: None,
                signed_in: false,
            });
        }
        // Only the yes or no is read, never the account.
        let signed_in = self
            .run_tool(&["auth", "status", "--json"])
            .await
            .and_then(|text| serde_json::from_str::<AuthStatus>(&text).ok())
            .is_some_and(|status| status.logged_in);
        Ok(BackendCheck {
            installed_version,
            signed_in,
        })
    }

    async fn open(&self, open: OpenConversation) -> Result<BackendConversationId, PortError> {
        let id = format!(
            "claude-code-{}",
            self.next_id.fetch_add(1, Ordering::SeqCst)
        );
        // The process starts with the first turn.
        self.conversations.lock().unwrap().insert(
            id.clone(),
            Conversation {
                open,
                process: None,
            },
        );
        Ok(BackendConversationId(id))
    }

    async fn start_turn(
        &self,
        conversation: &BackendConversationId,
        input: TurnInput,
    ) -> Result<Stream<'static, BackendEvent>, PortError> {
        // A process that is closing takes no turn: the next one starts once
        // it is reaped.
        let mut started = None;
        for _ in 0..3 {
            match self.process_for(conversation)? {
                Found::Ready(process) => {
                    if let Some(receiver) = process.start_turn(input.text.clone()).await? {
                        started = Some((process, receiver));
                        break;
                    }
                    if process.resumes() && process.refused_resume() {
                        return Err(resume_refused());
                    }
                    process.reaped().await;
                }
                Found::Closing(process) => process.reaped().await,
            }
        }
        let (process, mut receiver) =
            started.ok_or_else(|| PortError::unavailable("claude closed as the turn started"))?;
        // A process that resumes a session may refuse it at its start, before
        // the turn's own output: that is told by kind, so the caller can start
        // without the session. The refusal is noted before any later event.
        let mut first_events = Vec::new();
        if process.resumes() {
            loop {
                let event = receiver.recv().await;
                if process.refused_resume() {
                    return Err(resume_refused());
                }
                let Some(event) = event else { break };
                let started = matches!(event, BackendEvent::TurnStarted);
                first_events.push(event);
                if !started {
                    break;
                }
            }
        }
        Ok(boxed(futures::stream::iter(first_events).chain(
            futures::stream::unfold(receiver, |mut receiver| async move {
                let event = receiver.recv().await?;
                Some((event, receiver))
            }),
        )))
    }

    async fn add_to_turn(
        &self,
        _conversation: &BackendConversationId,
        _text: String,
    ) -> Result<(), PortError> {
        Err(refusal("adding to a turn"))
    }

    async fn interrupt(&self, conversation: &BackendConversationId) -> Result<(), PortError> {
        if let Some(process) = self.running_process(conversation) {
            process.interrupt();
        }
        Ok(())
    }

    /// Goes back in the running process, with the tool's `rewind_conversation`
    /// control request: the marked turn and the later ones are removed from
    /// the conversation and the next turn continues from before them. No
    /// new process starts. The tool refuses it while a turn runs, so a
    /// running turn is interrupted first; it ends as thrown away only when
    /// the tool went back, and otherwise as it really ended, with an error
    /// here. The turns are counted across restarts of the process, but a
    /// mark for a turn an earlier process took is refused: the message ids
    /// to go back to belong to the process that sent them.
    async fn throw_away(
        &self,
        conversation: &BackendConversationId,
        mark: TurnMark,
    ) -> Result<(), PortError> {
        let process = self
            .running_process(conversation)
            .filter(|process| process.is_open())
            .ok_or_else(|| PortError::not_found("no running process to throw a turn away in"))?;
        process.throw_away(mark.turn_index).await
    }

    async fn copy(
        &self,
        _conversation: &BackendConversationId,
        _tool_server: Option<ToolServerAccess>,
    ) -> Result<BackendConversationId, PortError> {
        Err(refusal("copying a conversation"))
    }

    async fn answer(
        &self,
        _conversation: &BackendConversationId,
        _question: BackendQuestionId,
        _answer: String,
    ) -> Result<Stream<'static, BackendEvent>, PortError> {
        Err(refusal("answering a question"))
    }

    async fn close(&self, conversation: &BackendConversationId) {
        let entry = self.conversations.lock().unwrap().remove(&conversation.0);
        if let Some(process) = entry.and_then(|entry| entry.process) {
            process.close();
            // The old child is gone before the session can be opened again.
            process.reaped().await;
        }
    }
}
