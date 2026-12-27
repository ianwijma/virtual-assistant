//! The language model. A provider part of the server (the `ai` crate) fills it in.

use super::tool::ToolSpec;
use super::{PortError, SendOutsideWasm, Stream, SyncOutsideWasm};

/// Who wrote a chat message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatRole {
    /// The instructions.
    System,
    /// The person.
    User,
    /// The assistant.
    Assistant,
    /// A tool result.
    Tool,
}

/// A tool the model wants to call.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    /// The id of this call.
    pub id: String,
    /// The tool's name.
    pub name: String,
    /// The arguments.
    pub args: serde_json::Value,
}

/// One message of the chat.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatMessage {
    /// Who wrote it.
    pub role: ChatRole,
    /// The text.
    pub text: String,
    /// The tool calls the assistant made in this message.
    pub tool_calls: Vec<ToolCall>,
    /// For a tool result: the id of the call it answers.
    pub tool_call_id: Option<String>,
}

/// A request for one model turn.
#[derive(Clone, Debug, PartialEq)]
pub struct AiRequest {
    /// The model to use.
    pub model: String,
    /// The chat so far.
    pub messages: Vec<ChatMessage>,
    /// The tools the model may call.
    pub tools: Vec<ToolSpec>,
}

/// Why a model turn ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopReason {
    /// The model finished its answer.
    Finished,
    /// The model wants tool calls to run.
    ToolCalls,
    /// The answer was cut off.
    Length,
    /// The model gave no sign of life, or no words, for too long.
    TimedOut,
    /// Something went wrong.
    Error(String),
}

/// One piece of a model turn.
#[derive(Clone, Debug, PartialEq)]
pub enum AiEvent {
    /// A piece of the answer text.
    Text(String),
    /// A tool call.
    ToolCall(ToolCall),
    /// A piece of a tool call's arguments, as raw JSON text.
    ///
    /// The pieces are a preview. The final `ToolCall` decides the tool's name
    /// and its arguments. A consumer never acts on pieces alone. It drops what
    /// it made from them when the `ToolCall` differs.
    ///
    /// The `ToolCall` follows only when the stream completes. A stream that
    /// fails may have sent pieces and no `ToolCall`.
    ///
    /// The pieces of one call join to its final arguments apart from leading
    /// whitespace. There may be no pieces at all, also for a provider that
    /// streams.
    ToolCallPiece {
        /// Which call of this model turn the piece belongs to.
        call_index: u32,
        /// The tool's name.
        tool_name: String,
        /// The next part of the arguments' JSON text.
        arguments_piece: String,
    },
    /// The turn is over.
    Done {
        /// Why it ended.
        stop: StopReason,
    },
}

/// A language model.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait AiProvider: SendOutsideWasm + SyncOutsideWasm {
    /// Stream one model turn. Dropping the stream cancels it.
    async fn stream(&self, request: AiRequest) -> Result<Stream<'static, AiEvent>, PortError>;
}
