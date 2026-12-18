//! The types of Claude Code's stream-json protocol, written by us and
//! tested against the fixed version of the tool. Only what the backend
//! reads is typed; every other line or field is ignored.

use heem_core::ports::conversation_backend::{BackendEvent, TurnEndReason};
use serde::{Deserialize, Serialize};

/// A line we write to the tool's standard input.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum Input {
    /// What the person said.
    User { message: InputMessage },
    /// A request to the tool, such as an interrupt.
    ControlRequest {
        request_id: String,
        request: ControlRequest,
    },
}

/// The message of a user line.
#[derive(Serialize)]
pub(super) struct InputMessage {
    pub role: &'static str,
    pub content: String,
}

/// What a control request asks for.
#[derive(Serialize)]
#[serde(tag = "subtype", rename_all = "snake_case")]
pub(super) enum ControlRequest {
    /// Stop the turn that is running.
    Interrupt,
}

impl Input {
    pub fn user(text: String) -> Self {
        Self::User {
            message: InputMessage {
                role: "user",
                content: text,
            },
        }
    }

    pub fn interrupt(request_id: String) -> Self {
        Self::ControlRequest {
            request_id,
            request: ControlRequest::Interrupt,
        }
    }

    /// The line to write, with its line break.
    pub fn to_line(&self) -> String {
        let mut line = serde_json::to_string(self).unwrap_or_default();
        line.push('\n');
        line
    }
}

/// A line the tool writes to its standard output.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum Output {
    /// `init` carries the session id.
    System {
        subtype: String,
        #[serde(default)]
        session_id: Option<String>,
    },
    /// Partial messages: the text arrives in deltas, a tool call in a block.
    StreamEvent { event: StreamEvent },
    /// Tool results come back as a user line.
    User { message: UserMessage },
    /// The end of a turn.
    Result(ResultLine),
    /// `assistant` (a copy of what the deltas carried), rate limits,
    /// control responses and anything newer.
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum StreamEvent {
    ContentBlockStart {
        content_block: ContentBlock,
    },
    ContentBlockDelta {
        delta: Delta,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum ContentBlock {
    ToolUse {
        id: String,
        name: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum Delta {
    TextDelta {
        text: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub(super) struct UserMessage {
    #[serde(default)]
    pub content: UserContent,
}

/// The content of a user line is a text or a list of blocks.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum UserContent {
    Text(#[allow(dead_code)] String),
    Blocks(Vec<UserBlock>),
}

impl Default for UserContent {
    fn default() -> Self {
        Self::Blocks(Vec::new())
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum UserBlock {
    ToolResult {
        tool_use_id: String,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
pub(super) struct ResultLine {
    #[serde(default)]
    pub subtype: String,
    #[serde(default)]
    pub is_error: bool,
    #[serde(default)]
    pub result: Option<String>,
    #[serde(default)]
    pub usage: Option<Usage>,
}

#[derive(Deserialize, Default)]
pub(super) struct Usage {
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub cache_creation_input_tokens: u64,
    #[serde(default)]
    pub cache_read_input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
}

/// Turn one output line into backend events. `interrupted` says that we
/// asked the tool to stop this turn. A line that is not understood gives
/// no events.
pub(super) fn events_of_line(line: &str, interrupted: bool) -> Vec<BackendEvent> {
    let Ok(output) = serde_json::from_str::<Output>(line) else {
        return Vec::new();
    };
    match output {
        Output::System {
            subtype,
            session_id,
        } => match (subtype.as_str(), session_id) {
            ("init", Some(id)) => vec![BackendEvent::SessionId(id)],
            _ => Vec::new(),
        },
        Output::StreamEvent { event } => match event {
            StreamEvent::ContentBlockStart {
                content_block: ContentBlock::ToolUse { id, name },
            } => vec![BackendEvent::ToolCallStarted {
                call_id: id,
                tool_name: name,
            }],
            StreamEvent::ContentBlockDelta {
                delta: Delta::TextDelta { text },
            } if !text.is_empty() => vec![BackendEvent::Text(text)],
            _ => Vec::new(),
        },
        Output::User { message } => match message.content {
            UserContent::Blocks(blocks) => blocks
                .into_iter()
                .filter_map(|block| match block {
                    UserBlock::ToolResult { tool_use_id } => Some(BackendEvent::ToolCallDone {
                        call_id: tool_use_id,
                    }),
                    UserBlock::Other => None,
                })
                .collect(),
            UserContent::Text(_) => Vec::new(),
        },
        Output::Result(result) => {
            let mut events = Vec::new();
            if let Some(usage) = result.usage {
                events.push(BackendEvent::Usage {
                    input_tokens: usage.input_tokens
                        + usage.cache_creation_input_tokens
                        + usage.cache_read_input_tokens,
                    output_tokens: usage.output_tokens,
                });
            }
            let failed = result.is_error || result.subtype != "success";
            let reason = if failed && interrupted {
                TurnEndReason::Interrupted
            } else if failed {
                TurnEndReason::Failed(
                    result
                        .result
                        .filter(|text| !text.is_empty())
                        .unwrap_or(result.subtype),
                )
            } else {
                TurnEndReason::Done
            };
            events.push(BackendEvent::TurnEnded { reason });
            events
        }
        Output::Other => Vec::new(),
    }
}
