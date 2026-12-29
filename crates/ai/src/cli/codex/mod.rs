//! Codex as a conversation backend. One running `codex app-server` process
//! serves every conversation, over its JSON-RPC protocol. See
//! `docs/design/technical/harness/backends.md`.
//!
//! Real now: open, start a turn, interrupt, check, throw away and close.
//! Add to a turn, copy and answer refuse until a part needs them.
//!
//! One lock owns the process handle and its state (idle, in use, closing)
//! and the conversations. The process itself is owned by one task (see
//! `rpc`). A turn is carried by a task of its own, so a dropped stream
//! does not leave it half over, and a turn's stream ends exactly once:
//! with the vendor's end, or with a `Failed` end when the process dies or
//! stays silent too long. A new process starts only once the old one is
//! reaped: a process is in the table from its start, so a caller that gives
//! up during the start still leaves it to be reaped. A start of a turn is
//! tried again only when it never reached the process; one whose outcome
//! is unknown fails once and retires the process, since Codex may run the
//! turn with nobody listening. An open whose caller gave up unsubscribes
//! the thread Codex made. Closing runs in a task of its own, so a caller
//! that gives up does not leave a conversation half closed.
//!
//! Every thread runs in one empty folder under the tool's home, with
//! Codex's own tools, instruction files and memory switched off, and its
//! commands and patches denied (see `wire`).

mod rpc;
#[cfg(test)]
mod tests;
mod usage;
mod wire;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use heem_core::ports::conversation_backend::{
    BackendAbilities, BackendCheck, BackendConversationId, BackendEvent, BackendQuestionId,
    Compaction, ConversationBackend, LoopRunner, OpenConversation, ProcessShare, ThrowAway,
    ToolAccess, ToolServerAccess, TurnEndReason, TurnInput, TurnMark,
};
use heem_core::ports::{PortError, Stream, boxed};
use rpc::{Notification, RequestFailure, Rpc};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::process::Command;
use tokio::sync::{Mutex, mpsc, oneshot, watch};
use wire::{ThreadParams, ThreadResponse, TurnStartParams, TurnStartResponse};

pub use usage::plan_usage;

/// How long the process may stay unused before it is closed.
const IDLE_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// The longest a turn may go without a line from the process. After that
/// the turn fails and the process is closed.
const TURN_SILENCE_LIMIT: Duration = Duration::from_secs(5 * 60);
/// The empty folder under the tool's home that every thread runs in.
const WORK_FOLDER: &str = "workspace";
/// How long `--version` and `login status` may take.
const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
/// What Codex 0.174 says when it refuses to resume a thread it has no
/// record of: `no rollout found for thread id <id>`.
const NO_THREAD: &str = "no rollout found for thread id";

/// Where the tool is and where it keeps its sign-in. The backend does not
/// look for either.
#[derive(Clone, Debug)]
pub struct CodexConfig {
    /// The `codex` binary.
    pub binary_path: PathBuf,
    /// The tool's own home folder, given to it as `CODEX_HOME`. Empty leaves
    /// the tool to its default home, for a manual run only.
    pub home_dir: PathBuf,
    /// How long the process may stay unused. The default is 10 minutes.
    pub idle_timeout: Duration,
    /// How long a turn may go without a line. The default is 5 minutes.
    pub turn_silence_limit: Duration,
}

impl CodexConfig {
    pub fn new(binary_path: PathBuf, home_dir: PathBuf) -> Self {
        Self {
            binary_path,
            home_dir,
            idle_timeout: IDLE_TIMEOUT,
            turn_silence_limit: TURN_SILENCE_LIMIT,
        }
    }

    /// The empty folder the threads run in: under the tool's home, or under
    /// the system's temporary folder for a manual run.
    fn work_dir(&self) -> PathBuf {
        if self.home_dir.as_os_str().is_empty() {
            std::env::temp_dir().join("heem-codex").join(WORK_FOLDER)
        } else {
            self.home_dir.join(WORK_FOLDER)
        }
    }
}

/// What the running process is doing.
enum ServerState {
    /// It is being started. Seen by a later caller, it means the start was
    /// given up: the process is ended and waited for.
    Starting,
    /// No turn runs, since this moment.
    Idle { since: Instant },
    /// This many turns run.
    InUse { turns: usize },
    /// It is being ended and takes no new work.
    Closing,
}

/// The running process.
struct Server {
    /// Tells this process from an earlier one.
    generation: u64,
    rpc: Arc<Rpc>,
    state: ServerState,
}

impl Server {
    fn begin_turn(&mut self) {
        self.state = match self.state {
            ServerState::InUse { turns } => ServerState::InUse { turns: turns + 1 },
            _ => ServerState::InUse { turns: 1 },
        };
    }

    fn end_turn(&mut self) {
        self.state = match self.state {
            ServerState::InUse { turns } if turns > 1 => ServerState::InUse { turns: turns - 1 },
            ServerState::Closing => ServerState::Closing,
            _ => ServerState::Idle {
                since: Instant::now(),
            },
        };
    }

    /// Count the moment as use, so the idle time starts again.
    fn touch(&mut self) {
        if let ServerState::Idle { since } = &mut self.state {
            *since = Instant::now();
        }
    }
}

/// The turn that runs in a conversation.
struct RunningTurn {
    turn_id: String,
    /// Turns true, or closes, once the turn's stream has ended.
    ended: watch::Receiver<bool>,
}

/// One open conversation: a thread of Codex.
struct Conversation {
    open: OpenConversation,
    /// The process this thread is loaded in.
    loaded_in: u64,
    /// The ids of the turns so far, oldest first.
    turn_ids: Vec<String>,
    running: Option<RunningTurn>,
    /// It is being closed and takes no new work.
    closing: bool,
}

#[derive(Default)]
struct Inner {
    server: Option<Server>,
    last_generation: u64,
    conversations: HashMap<String, Conversation>,
}

impl Inner {
    /// The running process of a generation.
    fn server_of(&mut self, generation: u64) -> Option<&mut Server> {
        self.server
            .as_mut()
            .filter(|server| server.generation == generation)
    }
}

/// The backend for Codex.
pub struct CodexBackend {
    config: Arc<CodexConfig>,
    inner: Arc<Mutex<Inner>>,
}

impl CodexBackend {
    pub fn new(config: CodexConfig) -> Self {
        Self {
            config: Arc::new(config),
            inner: Arc::new(Mutex::new(Inner::default())),
        }
    }

    /// Run the tool for a quick answer. `None` when it does not run, takes
    /// too long or fails.
    async fn run_tool(&self, args: &[&str]) -> Option<String> {
        let mut command = Command::new(&self.config.binary_path);
        command
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        if !self.config.home_dir.as_os_str().is_empty() {
            command.env("CODEX_HOME", &self.config.home_dir);
        }
        let output = tokio::time::timeout(CHECK_TIMEOUT, command.output())
            .await
            .ok()?
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// The running process, started when there is none. A process that is
    /// ending is waited for until it is reaped, before another starts.
    async fn ensure_server(&self, inner: &mut Inner) -> Result<(Arc<Rpc>, u64), PortError> {
        if let Some(server) = &inner.server {
            if matches!(
                server.state,
                ServerState::Idle { .. } | ServerState::InUse { .. }
            ) && server.rpc.is_alive()
            {
                return Ok((server.rpc.clone(), server.generation));
            }
            let old = server.rpc.clone();
            old.kill();
            old.reaped().await;
            inner.server = None;
        }
        let rpc = Rpc::start(rpc::Launch {
            binary_path: &self.config.binary_path,
            home_dir: &self.config.home_dir,
            work_dir: &self.config.work_dir(),
            silence_limit: self.config.turn_silence_limit,
        })?;
        // In the table before the first wait, so a caller that gives up
        // here leaves the process to be ended and reaped, not forgotten.
        inner.last_generation += 1;
        let generation = inner.last_generation;
        inner.server = Some(Server {
            generation,
            rpc: rpc.clone(),
            state: ServerState::Starting,
        });
        tokio::spawn(forget_when_ended(
            self.inner.clone(),
            rpc.clone(),
            generation,
        ));
        let mut give_up = KillOnDrop(Some(rpc.clone()));
        let hello = rpc
            .request(
                "initialize",
                json!({"clientInfo": {"name": "heem", "version": env!("CARGO_PKG_VERSION")}}),
            )
            .await;
        give_up.0 = None;
        if let Err(error) = hello {
            rpc.kill();
            rpc.reaped().await;
            inner.server = None;
            return Err(error);
        }
        rpc.notify("initialized");
        if let Some(server) = inner.server_of(generation) {
            server.state = ServerState::Idle {
                since: Instant::now(),
            };
        }
        tokio::spawn(close_when_idle(
            self.inner.clone(),
            generation,
            self.config.idle_timeout,
        ));
        Ok((rpc, generation))
    }

    /// The process, with the thread of a conversation loaded in it.
    async fn ready(&self, inner: &mut Inner, key: &str) -> Result<(Arc<Rpc>, u64), PortError> {
        match inner.conversations.get(key) {
            None => return Err(PortError::not_found("no such conversation")),
            Some(conversation) if conversation.closing => {
                return Err(PortError::refused("the conversation is closing"));
            }
            Some(_) => {}
        }
        let (rpc, generation) = self.ensure_server(inner).await?;
        let work_dir = self.config.work_dir();
        let conversation = inner.conversations.get_mut(key).expect("checked above");
        if conversation.loaded_in != generation {
            // A new process starts with no thread loaded: it reads it from
            // Codex's own home. A thread Codex has no record of is `NotFound`,
            // as at the open, so the caller can start anew.
            let params = ThreadParams::new(&conversation.open, Some(key), &work_dir);
            let response = open_thread(
                self.inner.clone(),
                rpc.clone(),
                generation,
                "thread/resume",
                params,
            )
            .await?;
            conversation.turn_ids = response
                .thread
                .turns
                .into_iter()
                .map(|turn| turn.id)
                .collect();
            conversation.loaded_in = generation;
        }
        Ok((rpc, generation))
    }

    /// End the shared process now, not after the idle time, and wait until it
    /// is reaped: the server shuts down. Close the conversations first.
    pub async fn shut_down(&self) {
        let rpc = {
            let mut inner = self.inner.lock().await;
            let Some(server) = inner.server.as_mut() else {
                return;
            };
            server.state = ServerState::Closing;
            server.rpc.clone()
        };
        rpc.kill();
        rpc.reaped().await;
    }
}

/// Ends the process it holds when dropped, unless it was emptied first.
struct KillOnDrop(Option<Arc<Rpc>>);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if let Some(rpc) = &self.0 {
            rpc.kill();
        }
    }
}

/// Read a reply as the type the backend expects.
fn parse<T: DeserializeOwned>(value: Value, method: &str) -> Result<T, PortError> {
    serde_json::from_value(value)
        .map_err(|error| PortError::other(format!("Codex gave an unreadable {method}: {error}")))
}

/// End a process whose state is no longer known: it takes no new work.
fn retire(inner: &mut Inner, rpc: &Rpc, generation: u64) {
    rpc.kill();
    if let Some(server) = inner.server_of(generation) {
        server.state = ServerState::Closing;
    }
}

/// Ask Codex to start or resume a thread, in a task of its own. When the
/// caller gives up before the reply, the thread Codex subscribed is
/// unsubscribed again, since nothing here knows it to close it. When the
/// outcome stays unknown, the process is retired: it may hold a thread
/// nobody can close.
async fn open_thread(
    inner: Arc<Mutex<Inner>>,
    rpc: Arc<Rpc>,
    generation: u64,
    method: &'static str,
    params: ThreadParams<'_>,
) -> Result<ThreadResponse, PortError> {
    let params = serde_json::to_value(params)
        .map_err(|error| PortError::other(format!("bad request: {error}")))?;
    let (reply, answer) = oneshot::channel();
    tokio::spawn(async move {
        let outcome = match rpc.try_request(method, params).await {
            Ok(value) => parse::<ThreadResponse>(value, method).map_err(RequestFailure::Unknown),
            // Codex has no record of the thread: the caller may start anew.
            Err(RequestFailure::Refused(error))
                if method == "thread/resume" && error.message.contains(NO_THREAD) =>
            {
                Err(RequestFailure::Refused(PortError::not_found(error.message)))
            }
            Err(failure) => Err(failure),
        };
        let unknown = matches!(outcome, Err(RequestFailure::Unknown(_)));
        if unknown {
            rpc.kill();
        }
        // The reply goes first: the caller holds the lock while it waits.
        if let Err(Ok(response)) = reply.send(outcome.map_err(RequestFailure::into_error)) {
            let _ = rpc
                .request(
                    "thread/unsubscribe",
                    json!({"threadId": response.thread.id}),
                )
                .await;
        }
        if unknown && let Some(server) = inner.lock().await.server_of(generation) {
            server.state = ServerState::Closing;
        }
    });
    answer
        .await
        .unwrap_or_else(|_| Err(PortError::other("the open of a Codex thread stopped")))
}

/// Once a process has ended and was reaped, forget it.
async fn forget_when_ended(inner: Arc<Mutex<Inner>>, rpc: Arc<Rpc>, generation: u64) {
    rpc.reaped().await;
    let mut inner = inner.lock().await;
    if inner.server_of(generation).is_some() {
        inner.server = None;
    }
}

/// Close the process when it has been unused for the idle time.
async fn close_when_idle(inner: Arc<Mutex<Inner>>, generation: u64, idle_timeout: Duration) {
    loop {
        let wait = {
            let mut inner = inner.lock().await;
            let Some(server) = inner.server_of(generation) else {
                return;
            };
            match server.state {
                ServerState::Idle { since } if since.elapsed() >= idle_timeout => {
                    server.state = ServerState::Closing;
                    server.rpc.kill();
                    return;
                }
                ServerState::Idle { since } => idle_timeout - since.elapsed(),
                ServerState::Starting | ServerState::InUse { .. } => idle_timeout,
                ServerState::Closing => return,
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/// What a turn's task needs to follow the turn and leave things tidy.
struct TurnTask {
    inner: Arc<Mutex<Inner>>,
    rpc: Arc<Rpc>,
    generation: u64,
    key: String,
    turn_id: String,
    /// Set once the stream has ended.
    ended: watch::Sender<bool>,
}

impl TurnTask {
    /// Follow the turn until it ends, send its events, then tidy up and send
    /// the end. The tidying comes first, so a caller that sees the end can
    /// start the next turn.
    async fn run(
        self,
        mut notes: mpsc::UnboundedReceiver<Notification>,
        out: mpsc::UnboundedSender<BackendEvent>,
    ) {
        let _ = out.send(BackendEvent::SessionId(self.key.clone()));
        let reason = loop {
            // The channel closes only once the process was reaped.
            let Some(note) = notes.recv().await else {
                break TurnEndReason::Failed(self.rpc.ending());
            };
            let mapped = wire::map_notification(&note.method, &note.params);
            if mapped
                .turn_id
                .as_deref()
                .is_some_and(|id| id != self.turn_id)
            {
                continue;
            }
            for event in mapped.events {
                let _ = out.send(event);
            }
            if let Some(reason) = mapped.end {
                break reason;
            }
        };
        self.tidy().await;
        let _ = out.send(BackendEvent::TurnEnded { reason });
        let _ = self.ended.send(true);
    }

    /// The turn is over: free the conversation and the process.
    async fn tidy(&self) {
        let mut inner = self.inner.lock().await;
        if let Some(conversation) = inner.conversations.get_mut(&self.key) {
            conversation.running = None;
        }
        if let Some(server) = inner.server_of(self.generation) {
            server.end_turn();
        }
        self.rpc.stop_listening(&self.key);
    }
}

#[async_trait::async_trait]
impl ConversationBackend for CodexBackend {
    fn abilities(&self) -> BackendAbilities {
        BackendAbilities {
            loop_runner: LoopRunner::Vendor,
            throw_away: ThrowAway::AtOnce,
            copy: false,
            replaces_vendor_prompt: true,
            compaction: Compaction::VendorOnRequest,
            tool_access: ToolAccess::ToolServer,
            conversations_per_process: ProcessShare::Many,
            prepared_turns: false,
        }
    }

    async fn check(&self) -> Result<BackendCheck, PortError> {
        let installed_version = self.run_tool(&["--version"]).await.and_then(|text| {
            text.lines()
                .next()
                .and_then(|line| line.split_whitespace().last())
                .map(str::to_string)
        });
        if installed_version.is_none() {
            return Ok(BackendCheck {
                installed_version: None,
                signed_in: false,
            });
        }
        // Only the yes or no is read, never the account.
        let signed_in = self.run_tool(&["login", "status"]).await.is_some();
        Ok(BackendCheck {
            installed_version,
            signed_in,
        })
    }

    async fn open(&self, open: OpenConversation) -> Result<BackendConversationId, PortError> {
        let mut inner = self.inner.lock().await;
        // A second open of the same thread would replace what is known of
        // it here, while Codex may keep the first one's tool server key.
        if let Some(session) = open.resume_session.as_deref()
            && inner.conversations.contains_key(session)
        {
            return Err(PortError::refused("this conversation is already open"));
        }
        let (rpc, generation) = self.ensure_server(&mut inner).await?;
        let work_dir = self.config.work_dir();
        let session = open.resume_session.as_deref();
        let method = match session {
            Some(_) => "thread/resume",
            None => "thread/start",
        };
        let response = open_thread(
            self.inner.clone(),
            rpc,
            generation,
            method,
            ThreadParams::new(&open, session, &work_dir),
        )
        .await?;
        let key = response.thread.id;
        if inner.conversations.contains_key(&key) {
            return Err(PortError::refused("this conversation is already open"));
        }
        inner.conversations.insert(
            key.clone(),
            Conversation {
                open,
                loaded_in: generation,
                turn_ids: response
                    .thread
                    .turns
                    .into_iter()
                    .map(|turn| turn.id)
                    .collect(),
                running: None,
                closing: false,
            },
        );
        if let Some(server) = inner.server_of(generation) {
            server.touch();
        }
        Ok(BackendConversationId(key))
    }

    async fn start_turn(
        &self,
        conversation: &BackendConversationId,
        input: TurnInput,
    ) -> Result<Stream<'static, BackendEvent>, PortError> {
        let key = conversation.0.clone();
        let mut inner = self.inner.lock().await;
        // A process that was ending as the turn came is replaced once.
        let mut attempts_left = 2;
        let (rpc, generation, notes, turn_id) = loop {
            attempts_left -= 1;
            let (rpc, generation) = self.ready(&mut inner, &key).await?;
            let known = inner.conversations.get(&key).expect("ready checked it");
            if known.running.is_some() {
                return Err(PortError::refused("a turn is already running"));
            }
            // Listen before asking, so no notification is missed.
            let notes = match rpc.listen(&key) {
                Ok(notes) => notes,
                Err(_) if attempts_left > 0 => {
                    rpc.reaped().await;
                    continue;
                }
                Err(error) => return Err(error),
            };
            let params = TurnStartParams::new(&key, &input.text);
            // Codex starts the turn before it replies. So only a request
            // that never reached the process is tried again, and a refusal
            // says the turn did not start. Any other outcome is unknown:
            // Codex may run the turn with nobody listening, so the process
            // is retired and the turn fails once. The same holds when the
            // caller gives up while waiting.
            let mut give_up = KillOnDrop(Some(rpc.clone()));
            let started = match rpc.try_request("turn/start", params).await {
                Ok(value) => {
                    parse::<TurnStartResponse>(value, "turn/start").map_err(RequestFailure::Unknown)
                }
                Err(failure) => Err(failure),
            };
            give_up.0 = None;
            match started {
                Ok(response) => break (rpc, generation, notes, response.turn.id),
                Err(failure) => {
                    rpc.stop_listening(&key);
                    match failure {
                        RequestFailure::NotSent(_) if attempts_left > 0 => {
                            // The process was ending: wait for it to go.
                            rpc.reaped().await;
                            continue;
                        }
                        RequestFailure::NotSent(error) | RequestFailure::Refused(error) => {
                            return Err(error);
                        }
                        RequestFailure::Unknown(error) => {
                            retire(&mut inner, &rpc, generation);
                            let events = [
                                BackendEvent::SessionId(key),
                                BackendEvent::TurnEnded {
                                    reason: TurnEndReason::Failed(error.message),
                                },
                            ];
                            return Ok(boxed(futures::stream::iter(events)));
                        }
                    }
                }
            }
        };
        let (ended, ended_receiver) = watch::channel(false);
        let conversation = inner.conversations.get_mut(&key).expect("ready checked it");
        conversation.running = Some(RunningTurn {
            turn_id: turn_id.clone(),
            ended: ended_receiver,
        });
        conversation.turn_ids.push(turn_id.clone());
        if let Some(server) = inner.server_of(generation) {
            server.begin_turn();
        }

        let (out, events) = mpsc::unbounded_channel();
        let task = TurnTask {
            inner: self.inner.clone(),
            rpc,
            generation,
            key,
            turn_id,
            ended,
        };
        tokio::spawn(task.run(notes, out));
        Ok(boxed(futures::stream::unfold(events, |mut events| async {
            events.recv().await.map(|event| (event, events))
        })))
    }

    async fn add_to_turn(
        &self,
        _conversation: &BackendConversationId,
        _text: String,
    ) -> Result<(), PortError> {
        Err(PortError::refused(
            "Codex cannot take words into a running turn yet",
        ))
    }

    async fn interrupt(&self, conversation: &BackendConversationId) -> Result<(), PortError> {
        let inner = self.inner.lock().await;
        let known = inner
            .conversations
            .get(&conversation.0)
            .ok_or_else(|| PortError::not_found("no such conversation"))?;
        let Some(running) = &known.running else {
            return Ok(());
        };
        let Some(server) = inner
            .server
            .as_ref()
            .filter(|server| server.generation == known.loaded_in && server.rpc.is_alive())
        else {
            return Ok(());
        };
        // The turn then ends with the vendor's "interrupted".
        server
            .rpc
            .request(
                "turn/interrupt",
                json!({"threadId": conversation.0, "turnId": running.turn_id}),
            )
            .await?;
        Ok(())
    }

    async fn throw_away(
        &self,
        conversation: &BackendConversationId,
        mark: TurnMark,
    ) -> Result<(), PortError> {
        let mut inner = self.inner.lock().await;
        let key = conversation.0.as_str();
        let known = inner
            .conversations
            .get(key)
            .ok_or_else(|| PortError::not_found("no such conversation"))?;
        if known.running.is_some() {
            return Err(PortError::refused("a turn is running"));
        }
        let index = mark.turn_index as usize;
        let turn_id = known
            .turn_ids
            .get(index)
            .cloned()
            .ok_or_else(|| PortError::not_found("no such turn"))?;
        let (rpc, generation) = self.ready(&mut inner, key).await?;
        rpc.request(
            "thread/revert",
            json!({"threadId": key, "beforeTurnId": turn_id}),
        )
        .await?;
        if let Some(known) = inner.conversations.get_mut(key) {
            known.turn_ids.truncate(index);
        }
        if let Some(server) = inner.server_of(generation) {
            server.touch();
        }
        Ok(())
    }

    async fn copy(
        &self,
        _conversation: &BackendConversationId,
        _tool_server: Option<ToolServerAccess>,
    ) -> Result<BackendConversationId, PortError> {
        Err(PortError::refused(
            "copying a Codex conversation is not built yet",
        ))
    }

    async fn answer(
        &self,
        _conversation: &BackendConversationId,
        _question: BackendQuestionId,
        _answer: String,
    ) -> Result<Stream<'static, BackendEvent>, PortError> {
        Err(PortError::refused("Codex asks no questions yet"))
    }

    async fn close(&self, conversation: &BackendConversationId) {
        // A task of the backend does the work, so a caller that gives up
        // waiting does not leave the conversation half closed.
        let closing = tokio::spawn(close_conversation(
            self.inner.clone(),
            conversation.0.clone(),
        ));
        let _ = closing.await;
    }
}

/// Close a conversation. A running turn is interrupted and its stream ended
/// first, so Codex is not left with a turn nobody follows.
async fn close_conversation(inner: Arc<Mutex<Inner>>, key: String) {
    let running_turn = {
        let inner = &mut *inner.lock().await;
        let Some(known) = inner.conversations.get_mut(&key) else {
            return;
        };
        if known.closing {
            return;
        }
        known.closing = true;
        let running = known
            .running
            .as_ref()
            .map(|running| (running.turn_id.clone(), running.ended.clone()));
        let server = inner
            .server
            .as_ref()
            .filter(|server| server.generation == known.loaded_in && server.rpc.is_alive());
        if let (Some((turn_id, _)), Some(server)) = (&running, server) {
            // The turn then ends with the vendor's "interrupted". If Codex
            // does not answer, the silence limit ends it.
            let _ = server
                .rpc
                .request(
                    "turn/interrupt",
                    json!({"threadId": key, "turnId": turn_id}),
                )
                .await;
        }
        running.map(|(_, ended)| ended)
    };
    if let Some(mut ended) = running_turn {
        let _ = ended.wait_for(|ended| *ended).await;
    }
    let mut inner = inner.lock().await;
    let Some(known) = inner.conversations.remove(&key) else {
        return;
    };
    if let Some(server) = inner
        .server
        .as_ref()
        .filter(|server| server.generation == known.loaded_in && server.rpc.is_alive())
    {
        // Best effort: the thread stays in Codex's home to be resumed.
        let _ = server
            .rpc
            .request("thread/unsubscribe", json!({"threadId": key}))
            .await;
    }
}
