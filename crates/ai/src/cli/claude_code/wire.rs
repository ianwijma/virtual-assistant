//! The types of Claude Code's stream-json protocol, written by us and
//! tested against the fixed version of the tool. Only what the backend
//! reads is typed; every other line or field is ignored.

use heem_core::ports::conversation_backend::{BackendEvent, TurnEndReason};
use serde::{Deserialize, Serialize};

/// A line we write to the tool's standard input.
#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum Input {
    /// What the person said. `client_composed` tells the tool that no one
    /// typed the text, so it is never read as a slash command.
    User {
        message: InputMessage,
        client_composed: bool,
        /// The id of the message, to go back to it with a rewind.
        uuid: String,
    },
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
    /// Remove the user message with this id and everything after it. The
    /// tool refuses while a turn runs.
    RewindConversation { target_message_uuid: String },
}

impl Input {
    pub fn user(text: String, uuid: String) -> Self {
        Self::User {
            message: InputMessage {
                role: "user",
                content: text,
            },
            client_composed: true,
            uuid,
        }
    }

    pub fn rewind(request_id: String, target_message_uuid: String) -> Self {
        Self::ControlRequest {
            request_id,
            request: ControlRequest::RewindConversation {
                target_message_uuid,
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
    /// Why the turn stopped, such as `aborted_streaming` after an interrupt.
    #[serde(default)]
    pub terminal_reason: Option<String>,
    #[serde(default)]
    pub result: Option<String>,
    /// The details of a failure.
    #[serde(default)]
    pub errors: Vec<serde_json::Value>,
    #[serde(default)]
    pub usage: Option<Usage>,
    /// Why the process could not start, such as `resume_target_not_found`.
    #[serde(default)]
    pub startup_failure_reason: Option<String>,
}

/// Whether the line is the tool's refusal to resume a session it does not
/// know. Claude Code 2.1.348 writes it as soon as it starts, before any input:
/// a failed result with `"startup_failure_reason":"resume_target_not_found"`
/// and the error "No conversation found with session ID: <id>".
pub(super) fn refuses_resume(line: &str) -> bool {
    let Ok(Output::Result(result)) = serde_json::from_str::<Output>(line) else {
        return false;
    };
    result.is_error
        && (result.startup_failure_reason.as_deref() == Some("resume_target_not_found")
            || result.errors.iter().any(|error| {
                error
                    .as_str()
                    .is_some_and(|text| text.starts_with("No conversation found with session ID"))
            }))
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

/// The answer of the tool to a control request.
#[derive(Deserialize)]
struct ControlResponseLine {
    #[serde(rename = "type")]
    line_type: String,
    response: ControlResponse,
}

#[derive(Deserialize)]
struct ControlResponse {
    #[serde(default)]
    request_id: String,
    /// The text of an error answer.
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    response: Option<RewindAnswer>,
}

#[derive(Deserialize)]
struct RewindAnswer {
    #[serde(default)]
    rewound: bool,
    #[serde(default)]
    reason: Option<String>,
}

/// The answer to a control request in this line, by the id of the request:
/// `Ok` only when the tool says `rewound: true`, otherwise why it did not.
/// `None` for any other line.
pub(super) fn control_answer_of_line(line: &str) -> Option<(String, Result<(), String>)> {
    let line = serde_json::from_str::<ControlResponseLine>(line).ok()?;
    if line.line_type != "control_response" {
        return None;
    }
    let ControlResponse {
        request_id,
        error,
        response,
    } = line.response;
    let outcome = match (error, response) {
        (Some(error), _) => Err(error),
        (None, Some(answer)) if answer.rewound => Ok(()),
        (None, Some(answer)) => Err(answer
            .reason
            .unwrap_or_else(|| "the tool did not rewind".to_string())),
        (None, None) => Err("the tool did not say it rewound".to_string()),
    };
    Some((request_id, outcome))
}

/// Turn one output line into backend events. A line that is not understood
/// gives no events.
pub(super) fn events_of_line(line: &str) -> Vec<BackendEvent> {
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
            let aborted = result
                .terminal_reason
                .as_deref()
                .is_some_and(|reason| reason.starts_with("aborted_"));
            let reason = if aborted {
                TurnEndReason::Interrupted
            } else if failed {
                let mut parts: Vec<String> = result
                    .result
                    .into_iter()
                    .filter(|text| !text.is_empty())
                    .collect();
                parts.extend(result.errors.iter().map(|error| match error.as_str() {
                    Some(text) => text.to_string(),
                    None => error.to_string(),
                }));
                if parts.is_empty() {
                    parts.push(result.subtype);
                }
                TurnEndReason::Failed(parts.join("; "))
            } else {
                TurnEndReason::Done
            };
            events.push(BackendEvent::TurnEnded { reason });
            events
        }
        Output::Other => Vec::new(),
    }
}
