//! The turns of an assistant whose provider is a vendor's tool (Claude Code or
//! Codex). [`ServerVendorTurns`] opens the conversation in the tool's backend,
//! gives it a key of our tool server, keeps the tool's session id in the table
//! `vendor_conversation_sessions` and runs each turn.
//!
//! The open conversations are kept in memory and forgotten on a restart: the
//! next turn opens the conversation again and resumes the stored session. A
//! conversation with no session starts with our stored conversation as a plain
//! transcript (decision 1811).

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use futures::StreamExt;
use heem_ai::cli::claude_code::{ClaudeCodeBackend, ClaudeCodeConfig};
use heem_ai::cli::codex::{CodexBackend, CodexConfig};
use heem_core::ports::clock::Clock;
use heem_core::ports::conversation_backend::{
    BackendConversationId, BackendEvent, ConversationBackend, OpenConversation, TurnEndReason,
    TurnInput,
};
use heem_core::ports::{PortError, PortErrorKind, Stream, boxed};
use heem_protocol::vendor_tools::VendorToolName;
use tokio::sync::{Mutex as TurnLock, OwnedMutexGuard};
use tokio::task::JoinSet;

use super::releases::{home_folder, tool_key};
use super::sessions::VendorSessionStore;
use super::store::InstallStore;
use super::tool_server::ToolServer;
use crate::conversation::{VendorTurn, VendorTurnStart, VendorTurns};
use crate::db::Database;

/// How long an open conversation may stay unused before its key is taken back.
/// The backends close their idle processes after the same time (decision 1803).
const IDLE_MS: u64 = 10 * 60 * 1000;

/// The tool a provider name stands for.
fn tool_for(provider_name: &str) -> Option<VendorToolName> {
    [VendorToolName::ClaudeCode, VendorToolName::Codex]
        .into_iter()
        .find(|tool| tool_key(*tool) == provider_name)
}

/// Where the backend of a tool comes from.
#[async_trait::async_trait]
pub trait BackendSource: Send + Sync {
    /// The backend of the tool. Unavailable when the tool is not installed.
    fn backend(&self, tool: VendorToolName) -> Result<Arc<dyn ConversationBackend>, PortError>;

    /// End the processes the backends share, such as Codex's app server: the
    /// server shuts down, after its conversations were closed.
    async fn shut_down(&self) {}
}

/// A backend and the installed version it was built for.
type BuiltBackend = (String, Arc<dyn ConversationBackend>);

/// The backends of the installed tools, each built on first use and built again
/// after the tool was updated.
pub struct VendorBackends {
    installs: InstallStore,
    data_dir: PathBuf,
    /// The tool's key -> its backend.
    built: Mutex<HashMap<&'static str, BuiltBackend>>,
    /// The Codex backends built, whose shared processes shutdown ends.
    codex: Mutex<Vec<Arc<CodexBackend>>>,
}

impl VendorBackends {
    pub fn new(database: Database, data_dir: PathBuf) -> Self {
        Self {
            installs: InstallStore::new(database),
            data_dir,
            built: Mutex::new(HashMap::new()),
            codex: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait::async_trait]
impl BackendSource for VendorBackends {
    async fn shut_down(&self) {
        let codex = self.codex.lock().unwrap().clone();
        for backend in codex {
            backend.shut_down().await;
        }
    }

    fn backend(&self, tool: VendorToolName) -> Result<Arc<dyn ConversationBackend>, PortError> {
        let installed = self.installs.installed(tool)?.ok_or_else(|| {
            PortError::unavailable(format!("{} is not installed", tool_key(tool)))
        })?;
        let mut built = self.built.lock().unwrap();
        if let Some((version, backend)) = built.get(tool_key(tool))
            && *version == installed.installed_version
        {
            return Ok(backend.clone());
        }
        let backend: Arc<dyn ConversationBackend> = match tool {
            VendorToolName::ClaudeCode => Arc::new(ClaudeCodeBackend::new(ClaudeCodeConfig::new(
                PathBuf::from(&installed.binary_path),
                home_folder(&self.data_dir, tool),
            ))),
            VendorToolName::Codex => {
                let codex = Arc::new(CodexBackend::new(CodexConfig::new(
                    PathBuf::from(&installed.binary_path),
                    home_folder(&self.data_dir, tool),
                )));
                self.codex.lock().unwrap().push(codex.clone());
                codex
            }
        };
        built.insert(
            tool_key(tool),
            (installed.installed_version, backend.clone()),
        );
        Ok(backend)
    }
}

/// A conversation that is open in a backend. Memory only. Dropping it takes
/// its key of the tool server back, on every path, also when a turn is dropped
/// before its first event.
struct OpenVendorConversation {
    tool: VendorToolName,
    backend: Arc<dyn ConversationBackend>,
    backend_conversation: BackendConversationId,
    tool_server: Arc<ToolServer>,
    conversation_key: String,
    /// Of the provider, model, prompt and tool names it was opened with.
    fingerprint: u64,
    /// When the conversation was last used, on the monotonic clock.
    last_used_ms: Arc<AtomicU64>,
    /// Set once the backend's conversation was closed.
    backend_closed: bool,
    closing: Closing,
}

impl Drop for OpenVendorConversation {
    fn drop(&mut self) {
        self.tool_server.close_conversation(&self.conversation_key);
        if self.backend_closed {
            return;
        }
        let backend = self.backend.clone();
        let conversation = self.backend_conversation.clone();
        spawn_closing(
            &self.closing,
            async move { backend.close(&conversation).await },
        );
    }
}

/// The closing tasks that run detached, such as a cancelled turn's clean-up.
/// Shutdown waits for them.
type Closing = Arc<Mutex<JoinSet<()>>>;

/// How long shutdown waits for the detached closing tasks: an interrupted
/// turn's wait, then its close.
const CLOSING_WAIT: Duration = Duration::from_secs(2 * INTERRUPT_WAIT.as_secs());

/// Run a closing task detached, kept in `closing` so shutdown can wait for it.
fn spawn_closing(closing: &Closing, task: impl Future<Output = ()> + Send + 'static) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };
    let mut closing = closing.lock().unwrap();
    // The finished ones are let go.
    while closing.try_join_next().is_some() {}
    closing.spawn_on(task, &runtime);
}

/// Held while a turn of a conversation runs: the conversation's next turn
/// waits for it.
type TurnHeld = OwnedMutexGuard<()>;

/// Our conversation id -> the conversation open in a backend.
type OpenList = Arc<Mutex<HashMap<String, OpenVendorConversation>>>;

/// The rest of a turn's events, shared by the turn's reader and its guard, so
/// the guard can read the turn to its end after the reader let go.
type SharedRest = Arc<Mutex<Option<Stream<'static, BackendEvent>>>>;

/// How long an interrupted turn may take to end. Past it, its conversation
/// starts again from our stored history.
const INTERRUPT_WAIT: Duration = Duration::from_secs(5);

/// The next event of a shared rest. None when it ended or was taken.
fn poll_rest(rest: &SharedRest, context: &mut Context<'_>) -> Poll<Option<BackendEvent>> {
    match rest.lock().unwrap().as_mut() {
        Some(stream) => stream.poll_next_unpin(context),
        None => Poll::Ready(None),
    }
}

/// Guards a running turn. Holds the conversation's turn lock until the turn
/// has really ended, so the next turn never meets a running one.
///
/// Dropped after the turn ended: a turn that completed marks its session's
/// last turn, after what it said is saved. Dropped while armed (the turn is
/// cancelled): the key is taken back at once; then the turn is interrupted
/// and read to its end, at most for [`INTERRUPT_WAIT`], and the conversation
/// is closed under the turn lock. A turn that did not end in time also loses
/// its stored session, so the next turn starts from our stored history.
struct InterruptOnDrop {
    armed: Arc<AtomicBool>,
    /// The turn ended done or interrupted: the vendor's session holds it.
    completed: Arc<AtomicBool>,
    rest: SharedRest,
    backend: Arc<dyn ConversationBackend>,
    backend_conversation: BackendConversationId,
    conversation_key: String,
    conversation_id: String,
    tool: VendorToolName,
    tool_server: Arc<ToolServer>,
    open: OpenList,
    sessions: VendorSessionStore,
    turn_held: Option<TurnHeld>,
    closing: Closing,
}

impl Drop for InterruptOnDrop {
    fn drop(&mut self) {
        let turn_held = self.turn_held.take();
        if !self.armed.load(Ordering::SeqCst) {
            if self.completed.load(Ordering::SeqCst)
                && let Err(error) = self
                    .sessions
                    .turn_completed(&self.conversation_id, self.tool)
            {
                tracing::warn!("a vendor session's last turn was not stored: {error}");
            }
            return;
        }
        // No tool call of a cancelled turn is admitted.
        self.tool_server.close_conversation(&self.conversation_key);
        let rest = self.rest.lock().unwrap().take();
        let backend = self.backend.clone();
        let backend_conversation = self.backend_conversation.clone();
        let conversation_id = self.conversation_id.clone();
        let tool = self.tool;
        let open = self.open.clone();
        let sessions = self.sessions.clone();
        spawn_closing(&self.closing, async move {
            if let Err(error) = backend.interrupt(&backend_conversation).await {
                tracing::warn!("a vendor turn was not interrupted: {error}");
            }
            let ended = match rest {
                Some(mut rest) => tokio::time::timeout(INTERRUPT_WAIT, async {
                    while let Some(event) = rest.next().await {
                        if matches!(event, BackendEvent::TurnEnded { .. }) {
                            break;
                        }
                    }
                })
                .await
                .is_ok(),
                None => false,
            };
            let taken = {
                let mut open = open.lock().unwrap();
                match open.get(&conversation_id) {
                    Some(held) if held.backend_conversation == backend_conversation => {
                        open.remove(&conversation_id)
                    }
                    _ => None,
                }
            };
            if let Some(mut taken) = taken {
                taken.backend.close(&taken.backend_conversation).await;
                taken.backend_closed = true;
            }
            if !ended {
                tracing::warn!(
                    "an interrupted {} turn of conversation {conversation_id} did not end, \
                     its session is dropped",
                    tool_key(tool)
                );
                if let Err(error) = sessions.forget(&conversation_id, tool) {
                    tracing::warn!("a vendor session was not forgotten: {error}");
                }
            }
            drop(turn_held);
        });
    }
}

/// A turn that began: the guard and the events read so far. The rest is in
/// the guard.
struct Begun {
    guard: InterruptOnDrop,
    first_events: Vec<BackendEvent>,
}

/// The vendor turns of the server. 8b wires one into the conversations.
pub struct ServerVendorTurns {
    backends: Arc<dyn BackendSource>,
    tool_server: Arc<ToolServer>,
    sessions: VendorSessionStore,
    clock: Arc<dyn Clock>,
    /// Our conversation id -> the open conversation.
    open: OpenList,
    /// Our conversation id -> what its running turn holds.
    turns_held: Mutex<HashMap<String, Arc<TurnLock<()>>>>,
    closing: Closing,
}

impl ServerVendorTurns {
    /// The vendor turns over the installed tools in `data_dir`.
    pub fn new(
        database: Database,
        clock: Arc<dyn Clock>,
        data_dir: PathBuf,
        tool_server: Arc<ToolServer>,
    ) -> Self {
        let backends = Arc::new(VendorBackends::new(database.clone(), data_dir));
        Self::with_backends(backends, database, clock, tool_server)
    }

    /// The vendor turns over the backends `backends` gives.
    pub fn with_backends(
        backends: Arc<dyn BackendSource>,
        database: Database,
        clock: Arc<dyn Clock>,
        tool_server: Arc<ToolServer>,
    ) -> Self {
        Self {
            backends,
            tool_server,
            sessions: VendorSessionStore::new(database, clock.clone()),
            clock,
            open: Arc::new(Mutex::new(HashMap::new())),
            turns_held: Mutex::new(HashMap::new()),
            closing: Arc::new(Mutex::new(JoinSet::new())),
        }
    }

    /// Close an open conversation and take its key back.
    async fn close(&self, mut open: OpenVendorConversation) {
        open.backend.close(&open.backend_conversation).await;
        open.backend_closed = true;
    }

    /// Close every open conversation, with its backend's processes: the server
    /// shuts down.
    pub async fn close_all(&self) {
        let open: Vec<OpenVendorConversation> = {
            let mut open = self.open.lock().unwrap();
            open.drain().map(|(_, conversation)| conversation).collect()
        };
        for conversation in open {
            self.close(conversation).await;
        }
        // A cancelled turn's clean-up may have taken its conversation out of
        // the list first: it is waited for too.
        let mut closing = std::mem::take(&mut *self.closing.lock().unwrap());
        let ended = tokio::time::timeout(CLOSING_WAIT, async {
            while closing.join_next().await.is_some() {}
        })
        .await;
        if ended.is_err() {
            tracing::warn!("a vendor conversation was still closing at shutdown");
        }
        // Then the processes the backends share, such as Codex's app server.
        if tokio::time::timeout(CLOSING_WAIT, self.backends.shut_down())
            .await
            .is_err()
        {
            tracing::warn!("a vendor tool's process was still ending at shutdown");
        }
    }

    /// Take the conversations that were not used for the idle time out of the
    /// list. A conversation whose turn runs is never taken, except `own`,
    /// whose turn lock the caller holds.
    fn take_idle(&self, own: &str) -> Vec<OpenVendorConversation> {
        let now = self.clock.monotonic_ms();
        let mut open = self.open.lock().unwrap();
        let mut turns_held = self.turns_held.lock().unwrap();
        let idle: Vec<String> = open
            .iter()
            .filter(|(id, conversation)| {
                now.saturating_sub(conversation.last_used_ms.load(Ordering::SeqCst)) >= IDLE_MS
                    && (id.as_str() == own
                        || turns_held
                            .get(id.as_str())
                            .is_none_or(|held| held.try_lock().is_ok()))
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in &idle {
            // Kept while a turn still holds it.
            if turns_held
                .get(id)
                .is_some_and(|held| Arc::strong_count(held) == 1)
            {
                turns_held.remove(id);
            }
        }
        idle.into_iter().filter_map(|id| open.remove(&id)).collect()
    }

    /// Open the conversation in the backend with a new key of the tool server.
    async fn open_in(
        &self,
        start: &VendorTurnStart,
        tool: VendorToolName,
        backend: Arc<dyn ConversationBackend>,
        fingerprint: u64,
        resume_session: Option<String>,
    ) -> Result<OpenVendorConversation, PortError> {
        let access = self
            .tool_server
            .open_conversation(
                &start.conversation_id,
                start.caller.clone(),
                start.tools.clone(),
            )
            .map_err(PortError::other)?;
        let opened = backend
            .open(OpenConversation {
                prompt: start.prompt.clone(),
                model_name: start.model_name.clone(),
                tools: start.tools.clone(),
                tool_server: Some(access.clone()),
                resume_session,
            })
            .await;
        match opened {
            Ok(backend_conversation) => Ok(OpenVendorConversation {
                tool,
                backend,
                backend_conversation,
                tool_server: self.tool_server.clone(),
                conversation_key: access.conversation_key,
                fingerprint,
                last_used_ms: Arc::new(AtomicU64::new(self.clock.monotonic_ms())),
                backend_closed: false,
                closing: self.closing.clone(),
            }),
            Err(error) => {
                self.tool_server
                    .close_conversation(&access.conversation_key);
                Err(error)
            }
        }
    }

    /// Take the conversation's open conversation out of the list.
    fn take_open(&self, conversation_id: &str) -> Option<OpenVendorConversation> {
        self.open.lock().unwrap().remove(conversation_id)
    }

    /// Put the open conversation in the list and start its turn there, so a
    /// turn cancelled before its first event is closed under its turn lock.
    /// On an error the conversation is still in the list.
    async fn begin(
        &self,
        tool: VendorToolName,
        conversation_id: &str,
        open: OpenVendorConversation,
        text: String,
        turn_held: TurnHeld,
    ) -> Result<Begun, (PortError, TurnHeld)> {
        let mut guard = InterruptOnDrop {
            armed: Arc::new(AtomicBool::new(true)),
            completed: Arc::new(AtomicBool::new(false)),
            rest: Arc::new(Mutex::new(None)),
            backend: open.backend.clone(),
            backend_conversation: open.backend_conversation.clone(),
            conversation_key: open.conversation_key.clone(),
            conversation_id: conversation_id.to_string(),
            tool,
            tool_server: self.tool_server.clone(),
            open: self.open.clone(),
            sessions: self.sessions.clone(),
            turn_held: Some(turn_held),
            closing: self.closing.clone(),
        };
        self.open
            .lock()
            .unwrap()
            .insert(conversation_id.to_string(), open);
        fn failed(
            guard: &mut InterruptOnDrop,
            error: PortError,
        ) -> Result<Begun, (PortError, TurnHeld)> {
            guard.armed.store(false, Ordering::SeqCst);
            let turn_held = guard.turn_held.take().expect("held until the turn ends");
            Err((error, turn_held))
        }
        let started = guard
            .backend
            .start_turn(&guard.backend_conversation, TurnInput { text })
            .await;
        match started {
            Ok(rest) => *guard.rest.lock().unwrap() = Some(rest),
            Err(error) => return failed(&mut guard, error),
        }
        let rest = guard.rest.clone();
        let mut first_events = Vec::new();
        let failure = loop {
            match futures::future::poll_fn(|context| poll_rest(&rest, context)).await {
                None => break "the turn ended before it began".to_string(),
                Some(BackendEvent::TurnEnded {
                    reason: TurnEndReason::Failed(message),
                }) => break message,
                Some(
                    event @ (BackendEvent::TurnStarted
                    | BackendEvent::SessionId(_)
                    | BackendEvent::Usage { .. }),
                ) => first_events.push(event),
                Some(event) => {
                    first_events.push(event);
                    return Ok(Begun {
                        guard,
                        first_events,
                    });
                }
            }
        };
        failed(
            &mut guard,
            PortError::other(format!("the vendor turn failed: {failure}")),
        )
    }
}

/// The fingerprint of what a conversation is opened with: when it changes, the
/// conversation is opened again.
fn fingerprint(start: &VendorTurnStart) -> u64 {
    let mut tool_names: Vec<&str> = start.tools.iter().map(|tool| tool.name.as_str()).collect();
    tool_names.sort_unstable();
    let mut hasher = DefaultHasher::new();
    (
        &start.provider_name,
        &start.model_name,
        &start.prompt,
        tool_names,
    )
        .hash(&mut hasher);
    hasher.finish()
}

/// The input of a turn, with the transcript first when the vendor has no
/// session of the conversation.
fn turn_text(start: &VendorTurnStart, with_transcript: bool) -> String {
    if with_transcript && !start.earlier_transcript.is_empty() {
        format!(
            "What was said in this conversation before:\n\n{}\n\nThe new message:\n\n{}",
            start.earlier_transcript, start.input_text
        )
    } else {
        start.input_text.clone()
    }
}

#[async_trait::async_trait]
impl VendorTurns for ServerVendorTurns {
    fn handles(&self, provider_name: &str) -> bool {
        tool_for(provider_name).is_some()
    }

    async fn start_turn(&self, start: VendorTurnStart) -> Result<VendorTurn, PortError> {
        let tool = tool_for(&start.provider_name)
            .ok_or_else(|| PortError::not_found("not a vendor tool"))?;
        // The conversation's previous turn has really ended first: its stream
        // ended, or the backend's interrupt returned.
        let turn_lock = self
            .turns_held
            .lock()
            .unwrap()
            .entry(start.conversation_id.clone())
            .or_default()
            .clone();
        let turn_held = turn_lock.lock_owned().await;
        for idle in self.take_idle(&start.conversation_id) {
            self.close(idle).await;
        }
        let backend = self.backends.backend(tool)?;
        let fingerprint = fingerprint(&start);
        // Our stored history is the truth: when it moved on without the
        // vendor's session, such as turns of another provider, the session
        // is dropped and the conversation starts again with the transcript.
        let left_behind =
            self.sessions
                .left_behind(&start.conversation_id, tool, start.earlier_saved_until)?;
        if left_behind {
            tracing::info!(
                "conversation {} went on without its {} session, starting a new one",
                start.conversation_id,
                tool_key(tool)
            );
            self.sessions.forget(&start.conversation_id, tool)?;
        }
        let existing = self.take_open(&start.conversation_id);

        // The open conversation, and whether the vendor has no session of it.
        let (open, without_session) = match existing {
            Some(open)
                if !left_behind
                    && open.tool == tool
                    && open.fingerprint == fingerprint
                    && Arc::ptr_eq(&open.backend, &backend) =>
            {
                // This turn's person, device and capabilities make the calls.
                let updated = self.tool_server.update_conversation(
                    &open.conversation_key,
                    start.caller.clone(),
                    start.tools.clone(),
                );
                if let Err(reason) = updated {
                    self.close(open).await;
                    return Err(PortError::other(reason));
                }
                (open, false)
            }
            other => {
                if let Some(old) = other {
                    self.close(old).await;
                }
                let resume = self.sessions.get(&start.conversation_id, tool)?;
                let resumed = resume.is_some();
                let opened = self
                    .open_in(&start, tool, backend.clone(), fingerprint, resume)
                    .await;
                match opened {
                    Ok(open) => (open, !resumed),
                    // Codex refuses an unknown session when the conversation
                    // is opened, before any turn: it starts anew.
                    Err(error) if resumed && error.kind == PortErrorKind::NotFound => {
                        tracing::warn!(
                            "the {} session of conversation {} could not be resumed, starting a new one: {error}",
                            tool_key(tool),
                            start.conversation_id,
                        );
                        self.sessions.forget(&start.conversation_id, tool)?;
                        let open = self
                            .open_in(&start, tool, backend.clone(), fingerprint, None)
                            .await?;
                        (open, true)
                    }
                    Err(error) => return Err(error),
                }
            }
        };

        let id = start.conversation_id.clone();
        let last_used_ms = open.last_used_ms.clone();
        // Used from the turn's start, not only from its end.
        last_used_ms.store(self.clock.monotonic_ms(), Ordering::SeqCst);
        let text = turn_text(&start, without_session);
        let begun = match self.begin(tool, &id, open, text, turn_held).await {
            Ok(begun) => begun,
            // The backend refused to resume the session, opened now or kept
            // open while its process died: it is forgotten. The turn starts
            // again without it only when no tool call was admitted, so no
            // action can run twice. The key is closed before the calls are
            // counted, so none comes after.
            Err((error, turn_held)) if error.kind == PortErrorKind::NotFound => {
                self.sessions.forget(&id, tool)?;
                let open = self.take_open(&id);
                let admitted = open.as_ref().map_or(0, |open| {
                    self.tool_server.close_conversation(&open.conversation_key)
                });
                if let Some(open) = open {
                    self.close(open).await;
                }
                if admitted > 0 {
                    return Err(error);
                }
                tracing::warn!(
                    "the {} session of conversation {id} could not be resumed, starting a new one: {error}",
                    tool_key(tool),
                );
                let open = self
                    .open_in(&start, tool, backend, fingerprint, None)
                    .await?;
                let text = turn_text(&start, true);
                match self.begin(tool, &id, open, text, turn_held).await {
                    Ok(begun) => begun,
                    Err((error, _)) => {
                        if let Some(open) = self.take_open(&id) {
                            self.close(open).await;
                        }
                        return Err(error);
                    }
                }
            }
            Err((error, _)) => {
                if let Some(open) = self.take_open(&id) {
                    self.close(open).await;
                }
                return Err(error);
            }
        };

        let Begun {
            guard,
            first_events,
        } = begun;
        last_used_ms.store(self.clock.monotonic_ms(), Ordering::SeqCst);

        let sessions = self.sessions.clone();
        let clock = self.clock.clone();
        let armed = guard.armed.clone();
        let completed = guard.completed.clone();
        let rest = guard.rest.clone();
        let conversation_id = start.conversation_id;
        let events = futures::stream::iter(first_events)
            .chain(futures::stream::poll_fn(move |context| {
                poll_rest(&rest, context)
            }))
            .filter_map(move |event| {
                last_used_ms.store(clock.monotonic_ms(), Ordering::SeqCst);
                let passed = match event {
                    BackendEvent::SessionId(vendor_session_id) => {
                        if let Err(error) =
                            sessions.save(&conversation_id, tool, &vendor_session_id)
                        {
                            tracing::warn!("a vendor session id was not stored: {error}");
                        }
                        None
                    }
                    // The session's last turn is marked when the guard is
                    // dropped, after the answer is saved.
                    BackendEvent::TurnEnded { ref reason } => {
                        armed.store(false, Ordering::SeqCst);
                        if matches!(reason, TurnEndReason::Done | TurnEndReason::Interrupted) {
                            completed.store(true, Ordering::SeqCst);
                        }
                        Some(event)
                    }
                    other => Some(other),
                };
                futures::future::ready(passed)
            });
        Ok(VendorTurn {
            events: boxed(events),
            interrupt_on_drop: Box::new(guard),
        })
    }
}
