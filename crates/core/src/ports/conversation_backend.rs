//! A conversation backend: a vendor's tool that runs a whole conversation
//! with its own loop (Claude Code, Codex). It sits beside [`AiProvider`],
//! which answers one request at a time. The driver is a part of the server;
//! this port starts no process, so the core still builds for the browser.
//!
//! [`AiProvider`]: super::ai::AiProvider

use super::tool::ToolSpec;
use super::{PortError, SendOutsideWasm, Stream, SyncOutsideWasm};

/// The id the backend gives to one of its conversations.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BackendConversationId(pub String);

/// The id of a question the backend asked and waits to have answered.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BackendQuestionId(pub String);

/// How to reach our tool server from the vendor's tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolServerAccess {
    /// The address of the tool server.
    pub url: String,
    /// The key of this conversation. It tells the server whose tools to list.
    pub conversation_key: String,
}

/// What a backend needs to open a conversation.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenConversation {
    /// The system prompt.
    pub prompt: String,
    /// The model to use.
    pub model_name: String,
    /// The tools the model may call.
    pub tools: Vec<ToolSpec>,
    /// Where the tools are served, when the tool runs them through us.
    pub tool_server: Option<ToolServerAccess>,
    /// The vendor's own session to continue, kept from an earlier run.
    pub resume_session: Option<String>,
}

/// The input of one turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnInput {
    /// What the person said or typed.
    pub text: String,
}

/// A place in the conversation, by the turn that starts there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnMark {
    /// The index of the turn, counted from 0.
    pub turn_index: u32,
}

/// What a check of the tool found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackendCheck {
    /// The version installed, when there is one.
    pub installed_version: Option<String>,
    /// Whether the tool is signed in.
    pub signed_in: bool,
}

/// How a backend throws a turn away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThrowAway {
    /// In place, at once.
    AtOnce,
    /// By starting a new process.
    NewProcess,
    /// It cannot.
    No,
}

/// How many conversations one process serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessShare {
    /// One conversation to a process.
    One,
    /// Many conversations to a process.
    Many,
}

/// Who runs the loop of a conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopRunner {
    /// We do.
    Ours,
    /// The vendor's tool does.
    Vendor,
}

/// Who keeps a conversation short.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compaction {
    /// We do.
    Ours,
    /// The vendor's tool does, by itself.
    Vendor,
    /// The vendor's tool does, when asked.
    VendorOnRequest,
    /// It is switched off.
    Off,
}

/// How a backend gets our tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolAccess {
    /// Directly, as part of a request.
    Direct,
    /// Through our tool server, see [`ToolServerAccess`].
    ToolServer,
}

/// What a backend can do. These are the differences that
/// `docs/design/technical/harness/backends.md` lists between backends.
///
/// The abilities report what can be called now, so a caller can gate on
/// them. For the vendors' backends (Claude Code, Codex) these are fixed:
/// `loop_runner` is [`LoopRunner::Vendor`], `replaces_vendor_prompt` is
/// true and `tool_access` is [`ToolAccess::ToolServer`]. `copy` is false
/// until it is built (decision 1802). `prepared_turns` is true where a turn
/// can be thrown away in place (Claude Code, decision 982) and false until
/// it is built elsewhere. They differ in `throw_away`,
/// `conversations_per_process` and `compaction`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackendAbilities {
    /// Who runs the loop.
    pub loop_runner: LoopRunner,
    /// How it throws a turn away.
    pub throw_away: ThrowAway,
    /// Whether [`ConversationBackend::copy`] can be called, not only
    /// whether the vendor's tool could do it.
    pub copy: bool,
    /// Whether our prompt replaces the vendor's own.
    pub replaces_vendor_prompt: bool,
    /// Who keeps a conversation short.
    pub compaction: Compaction,
    /// How it gets our tools.
    pub tool_access: ToolAccess,
    /// How many conversations a process serves.
    pub conversations_per_process: ProcessShare,
    /// Whether it can prepare a turn ahead and throw it away unused, and
    /// this is built.
    pub prepared_turns: bool,
}

/// Why a turn ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnEndReason {
    /// The turn finished.
    Done,
    /// It was interrupted.
    Interrupted,
    /// It was thrown away.
    ThrownAway,
    /// It failed.
    Failed(String),
}

/// One piece of a turn. A backend answers with the events of the core
/// (`docs/design/technical/harness/core.md`); each variant says which
/// core event it becomes.
#[derive(Clone, Debug, PartialEq)]
pub enum BackendEvent {
    /// The turn started. Becomes the core event "turn started".
    TurnStarted,
    /// A piece of the answer text. Becomes "text".
    Text(String),
    /// The vendor's loop started a tool call. Becomes "tool call started".
    ToolCallStarted {
        /// The id of the call.
        call_id: String,
        /// The tool's name.
        tool_name: String,
    },
    /// A tool call is done. Becomes "tool call done".
    ToolCallDone {
        /// The id of the call.
        call_id: String,
    },
    /// The backend asks a question and waits for an answer. Becomes
    /// "approval asked". The turn ends after it; the answer, given with
    /// [`ConversationBackend::answer`], starts a new one, whose events
    /// that call returns.
    QuestionAsked {
        /// The id to answer with.
        question_id: BackendQuestionId,
        /// What the backend asks.
        prompt: String,
    },
    /// The tokens used so far. Becomes "usage".
    Usage {
        /// Tokens read.
        input_tokens: u64,
        /// Tokens written.
        output_tokens: u64,
    },
    /// The vendor's own session id, to resume from later. It has no core
    /// event; the driver keeps it.
    SessionId(String),
    /// The turn is over. Becomes "turn ended" with the same reason.
    TurnEnded {
        /// Why it ended.
        reason: TurnEndReason,
    },
}

/// A tool that runs a conversation with its own loop.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait ConversationBackend: SendOutsideWasm + SyncOutsideWasm {
    /// What this backend can do.
    fn abilities(&self) -> BackendAbilities;

    /// Whether the tool is installed and signed in.
    async fn check(&self) -> Result<BackendCheck, PortError>;

    /// Open a conversation.
    async fn open(&self, open: OpenConversation) -> Result<BackendConversationId, PortError>;

    /// Start a turn. Dropping the stream does not end the turn: use
    /// [`interrupt`](Self::interrupt).
    async fn start_turn(
        &self,
        conversation: &BackendConversationId,
        input: TurnInput,
    ) -> Result<Stream<'static, BackendEvent>, PortError>;

    /// Add text to the turn that is running.
    async fn add_to_turn(
        &self,
        conversation: &BackendConversationId,
        text: String,
    ) -> Result<(), PortError>;

    /// Stop the turn that is running.
    async fn interrupt(&self, conversation: &BackendConversationId) -> Result<(), PortError>;

    /// Go back to the start of the marked turn, dropping it and the later ones.
    async fn throw_away(
        &self,
        conversation: &BackendConversationId,
        mark: TurnMark,
    ) -> Result<(), PortError>;

    /// Copy a conversation with its history. The copy gets its own tool
    /// server key, in `tool_server`, when the backend runs our tools through us.
    async fn copy(
        &self,
        conversation: &BackendConversationId,
        tool_server: Option<ToolServerAccess>,
    ) -> Result<BackendConversationId, PortError>;

    /// Answer a question the backend asked with
    /// [`BackendEvent::QuestionAsked`]. The turn ended when the question
    /// was asked, so the answer starts a new turn and gives back its
    /// events, like [`start_turn`](Self::start_turn).
    async fn answer(
        &self,
        conversation: &BackendConversationId,
        question: BackendQuestionId,
        answer: String,
    ) -> Result<Stream<'static, BackendEvent>, PortError>;

    /// Close a conversation and free what it holds.
    async fn close(&self, conversation: &BackendConversationId);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::boxed;
    use futures::StreamExt;
    use futures::executor::block_on;
    use std::sync::Arc;

    struct FakeBackend;

    #[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
    #[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
    impl ConversationBackend for FakeBackend {
        fn abilities(&self) -> BackendAbilities {
            BackendAbilities {
                loop_runner: LoopRunner::Vendor,
                throw_away: ThrowAway::No,
                copy: false,
                replaces_vendor_prompt: true,
                compaction: Compaction::Off,
                tool_access: ToolAccess::ToolServer,
                conversations_per_process: ProcessShare::One,
                prepared_turns: false,
            }
        }

        async fn check(&self) -> Result<BackendCheck, PortError> {
            Ok(BackendCheck {
                installed_version: Some("1".to_string()),
                signed_in: true,
            })
        }

        async fn open(&self, _open: OpenConversation) -> Result<BackendConversationId, PortError> {
            Ok(BackendConversationId("c1".to_string()))
        }

        async fn start_turn(
            &self,
            _conversation: &BackendConversationId,
            input: TurnInput,
        ) -> Result<Stream<'static, BackendEvent>, PortError> {
            Ok(boxed(futures::stream::iter(vec![
                BackendEvent::Text(input.text),
                BackendEvent::TurnEnded {
                    reason: TurnEndReason::Done,
                },
            ])))
        }

        async fn add_to_turn(
            &self,
            _conversation: &BackendConversationId,
            _text: String,
        ) -> Result<(), PortError> {
            Err(PortError::refused("not supported"))
        }

        async fn interrupt(&self, _conversation: &BackendConversationId) -> Result<(), PortError> {
            Ok(())
        }

        async fn throw_away(
            &self,
            _conversation: &BackendConversationId,
            _mark: TurnMark,
        ) -> Result<(), PortError> {
            Err(PortError::refused("not supported"))
        }

        async fn copy(
            &self,
            _conversation: &BackendConversationId,
            _tool_server: Option<ToolServerAccess>,
        ) -> Result<BackendConversationId, PortError> {
            Err(PortError::refused("not supported"))
        }

        async fn answer(
            &self,
            _conversation: &BackendConversationId,
            _question: BackendQuestionId,
            _answer: String,
        ) -> Result<Stream<'static, BackendEvent>, PortError> {
            Err(PortError::refused("not supported"))
        }

        async fn close(&self, _conversation: &BackendConversationId) {}
    }

    #[test]
    fn a_backend_behind_a_trait_object_streams_a_turn() {
        let backend: Arc<dyn ConversationBackend> = Arc::new(FakeBackend);
        let events: Vec<BackendEvent> = block_on(async {
            let conversation = backend
                .open(OpenConversation {
                    prompt: String::new(),
                    model_name: "m".to_string(),
                    tools: Vec::new(),
                    tool_server: None,
                    resume_session: None,
                })
                .await
                .unwrap();
            let stream = backend
                .start_turn(
                    &conversation,
                    TurnInput {
                        text: "hi".to_string(),
                    },
                )
                .await
                .unwrap();
            stream.collect().await
        });
        assert_eq!(
            events,
            vec![
                BackendEvent::Text("hi".to_string()),
                BackendEvent::TurnEnded {
                    reason: TurnEndReason::Done
                },
            ]
        );
    }
}
