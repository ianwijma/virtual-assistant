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

/// What a backend can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackendAbilities {
    /// How it throws a turn away.
    pub throw_away: ThrowAway,
    /// Whether it can copy a conversation.
    pub copy: bool,
    /// How many conversations a process serves.
    pub conversations_per_process: ProcessShare,
    /// Whether it can prepare a turn ahead and throw it away unused.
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

/// One piece of a turn.
#[derive(Clone, Debug, PartialEq)]
pub enum BackendEvent {
    /// The turn started.
    TurnStarted,
    /// A piece of the answer text.
    Text(String),
    /// The vendor's loop started a tool call.
    ToolCallStarted {
        /// The id of the call.
        call_id: String,
        /// The tool's name.
        tool_name: String,
    },
    /// A tool call is done.
    ToolCallDone {
        /// The id of the call.
        call_id: String,
    },
    /// The tokens used so far.
    Usage {
        /// Tokens read.
        input_tokens: u64,
        /// Tokens written.
        output_tokens: u64,
    },
    /// The vendor's own session id, to resume from later.
    SessionId(String),
    /// The turn is over.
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

    /// Copy a conversation with its history.
    async fn copy(
        &self,
        conversation: &BackendConversationId,
    ) -> Result<BackendConversationId, PortError>;

    /// Answer a question the backend asked.
    async fn answer(
        &self,
        conversation: &BackendConversationId,
        question: BackendQuestionId,
        answer: String,
    ) -> Result<(), PortError>;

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

    #[async_trait::async_trait]
    impl ConversationBackend for FakeBackend {
        fn abilities(&self) -> BackendAbilities {
            BackendAbilities {
                throw_away: ThrowAway::No,
                copy: false,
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
        ) -> Result<BackendConversationId, PortError> {
            Err(PortError::refused("not supported"))
        }

        async fn answer(
            &self,
            _conversation: &BackendConversationId,
            _question: BackendQuestionId,
            _answer: String,
        ) -> Result<(), PortError> {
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
