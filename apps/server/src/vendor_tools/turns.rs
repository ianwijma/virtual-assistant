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

use futures::StreamExt;
use heem_ai::cli::claude_code::{ClaudeCodeBackend, ClaudeCodeConfig};
use heem_core::ports::clock::Clock;
use heem_core::ports::conversation_backend::{
    BackendConversationId, BackendEvent, ConversationBackend, OpenConversation, TurnEndReason,
    TurnInput,
};
use heem_core::ports::{PortError, PortErrorKind, Stream, boxed};
use heem_protocol::vendor_tools::VendorToolName;
use tokio::sync::{Mutex as TurnLock, OwnedMutexGuard};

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
pub trait BackendSource: Send + Sync {
    /// The backend of the tool. Unavailable when the tool is not installed.
    fn backend(&self, tool: VendorToolName) -> Result<Arc<dyn ConversationBackend>, PortError>;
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
}

impl VendorBackends {
    pub fn new(database: Database, data_dir: PathBuf) -> Self {
        Self {
            installs: InstallStore::new(database),
            data_dir,
            built: Mutex::new(HashMap::new()),
        }
    }
}

impl BackendSource for VendorBackends {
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
            // PART 8c: the Codex backend (pull request #540) is built here.
            // Until then a Codex assistant fails as a provider that is not set up.
            VendorToolName::Codex => {
                return Err(PortError::unavailable(
                    "codex is not set up in this build yet",
                ));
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
}

impl Drop for OpenVendorConversation {
    fn drop(&mut self) {
        self.tool_server.close_conversation(&self.conversation_key);
        if self.backend_closed {
            return;
        }
        let backend = self.backend.clone();
        let conversation = self.backend_conversation.clone();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { backend.close(&conversation).await });
        }
    }
}

/// Held while a turn of a conversation runs: the conversation's next turn
/// waits for it.
type TurnHeld = OwnedMutexGuard<()>;

/// Interrupts the backend's turn when dropped while armed. Lets the
/// conversation's next turn start only once the turn has really ended: its
/// stream ended, or the interrupt returned.
struct InterruptOnDrop {
    armed: Arc<AtomicBool>,
    backend: Arc<dyn ConversationBackend>,
    conversation: BackendConversationId,
    turn_held: Option<TurnHeld>,
}

impl Drop for InterruptOnDrop {
    fn drop(&mut self) {
        let turn_held = self.turn_held.take();
        if !self.armed.load(Ordering::SeqCst) {
            return;
        }
        let backend = self.backend.clone();
        let conversation = self.conversation.clone();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                if let Err(error) = backend.interrupt(&conversation).await {
                    tracing::warn!("a vendor turn was not interrupted: {error}");
                }
                drop(turn_held);
            });
        }
    }
}

/// A turn that began: the guard, the events read so far and the rest.
struct Begun {
    guard: InterruptOnDrop,
    first_events: Vec<BackendEvent>,
    rest: Stream<'static, BackendEvent>,
}

/// The vendor turns of the server. 8b wires one into the conversations.
pub struct ServerVendorTurns {
    backends: Arc<dyn BackendSource>,
    tool_server: Arc<ToolServer>,
    sessions: VendorSessionStore,
    clock: Arc<dyn Clock>,
    /// Our conversation id -> the open conversation.
    open: Mutex<HashMap<String, OpenVendorConversation>>,
    /// Our conversation id -> what its running turn holds.
    turns_held: Mutex<HashMap<String, Arc<TurnLock<()>>>>,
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
            open: Mutex::new(HashMap::new()),
            turns_held: Mutex::new(HashMap::new()),
        }
    }

    /// Close an open conversation and take its key back.
    async fn close(&self, mut open: OpenVendorConversation) {
        open.backend.close(&open.backend_conversation).await;
        open.backend_closed = true;
    }

    /// Take the conversations that were not used for the idle time out of the list.
    fn take_idle(&self) -> Vec<OpenVendorConversation> {
        let now = self.clock.monotonic_ms();
        let mut open = self.open.lock().unwrap();
        let idle: Vec<String> = open
            .iter()
            .filter(|(_, conversation)| {
                now.saturating_sub(conversation.last_used_ms.load(Ordering::SeqCst)) >= IDLE_MS
            })
            .map(|(id, _)| id.clone())
            .collect();
        let mut turns_held = self.turns_held.lock().unwrap();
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
            }),
            Err(error) => {
                self.tool_server
                    .close_conversation(&access.conversation_key);
                Err(error)
            }
        }
    }

    /// Start the turn and read up to its first words, tool call or end. A turn
    /// that fails before any of those is the error, given back with what the
    /// turn held. A refusal of the backend to start the turn keeps its kind.
    async fn begin(
        open: &OpenVendorConversation,
        text: String,
        turn_held: TurnHeld,
    ) -> Result<Begun, (PortError, TurnHeld)> {
        let mut guard = InterruptOnDrop {
            armed: Arc::new(AtomicBool::new(true)),
            backend: open.backend.clone(),
            conversation: open.backend_conversation.clone(),
            turn_held: Some(turn_held),
        };
        fn failed(
            guard: &mut InterruptOnDrop,
            error: PortError,
        ) -> Result<Begun, (PortError, TurnHeld)> {
            guard.armed.store(false, Ordering::SeqCst);
            let turn_held = guard.turn_held.take().expect("held until the turn ends");
            Err((error, turn_held))
        }
        let started = open
            .backend
            .start_turn(&open.backend_conversation, TurnInput { text })
            .await;
        let mut rest = match started {
            Ok(rest) => rest,
            Err(error) => return failed(&mut guard, error),
        };
        let mut first_events = Vec::new();
        let failure = loop {
            match rest.next().await {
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
                        rest,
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
        for idle in self.take_idle() {
            self.close(idle).await;
        }
        let backend = self.backends.backend(tool)?;
        let fingerprint = fingerprint(&start);
        let existing = self.open.lock().unwrap().remove(&start.conversation_id);

        // The open conversation, whether it was opened now with a stored
        // session, and whether the vendor has no session of it.
        let (open, resumed_now, without_session) = match existing {
            Some(open)
                if open.tool == tool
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
                (open, false, false)
            }
            other => {
                if let Some(old) = other {
                    self.close(old).await;
                }
                let resume = self.sessions.get(&start.conversation_id, tool)?;
                let resumed = resume.is_some();
                let open = self
                    .open_in(&start, tool, backend.clone(), fingerprint, resume)
                    .await?;
                (open, resumed, !resumed)
            }
        };

        let text = turn_text(&start, without_session);
        let (open, begun) = match Self::begin(&open, text, turn_held).await {
            Ok(begun) => (open, begun),
            // The backend refused to resume the stored session: it is
            // forgotten. The turn starts again without it only when no tool
            // call was admitted, so no action can run twice.
            Err((error, turn_held)) if resumed_now && error.kind == PortErrorKind::NotFound => {
                self.sessions.forget(&start.conversation_id, tool)?;
                let admitted = self.tool_server.admitted_calls(&open.conversation_key);
                self.close(open).await;
                if admitted > 0 {
                    return Err(error);
                }
                tracing::warn!(
                    "the {} session of conversation {} could not be resumed, starting a new one: {error}",
                    tool_key(tool),
                    start.conversation_id
                );
                let open = self
                    .open_in(&start, tool, backend, fingerprint, None)
                    .await?;
                match Self::begin(&open, turn_text(&start, true), turn_held).await {
                    Ok(begun) => (open, begun),
                    Err((error, _)) => {
                        self.close(open).await;
                        return Err(error);
                    }
                }
            }
            Err((error, _)) => {
                self.close(open).await;
                return Err(error);
            }
        };

        let Begun {
            guard,
            first_events,
            rest,
        } = begun;
        open.last_used_ms
            .store(self.clock.monotonic_ms(), Ordering::SeqCst);
        let last_used_ms = open.last_used_ms.clone();
        self.open
            .lock()
            .unwrap()
            .insert(start.conversation_id.clone(), open);

        let sessions = self.sessions.clone();
        let clock = self.clock.clone();
        let armed = guard.armed.clone();
        let conversation_id = start.conversation_id;
        let events = futures::stream::iter(first_events)
            .chain(rest)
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
                    BackendEvent::TurnEnded { ref reason } => {
                        armed.store(false, Ordering::SeqCst);
                        if *reason == TurnEndReason::Done
                            && let Err(error) = sessions.turn_completed(&conversation_id, tool)
                        {
                            tracing::warn!("a vendor session's last turn was not stored: {error}");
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
