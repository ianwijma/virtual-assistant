//! The few messages of Codex's app server that the backend uses, written
//! from the JSON Schema that `codex app-server generate-json-schema` makes
//! for the fixed version (0.174.0). Codex's own crate for these types
//! cannot be used: it pulls in `libsqlite3-sys` 0.39, and the server has 0.40.
//!
//! Requests are sent as one JSON object a line, without a `jsonrpc` field.
//! Unknown fields are ignored on the way in.

use heem_core::ports::conversation_backend::{BackendEvent, OpenConversation, TurnEndReason};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The name our tool server has in Codex's settings.
const TOOL_SERVER_NAME: &str = "heem";

/// The parameters of `thread/start` and `thread/resume`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ThreadParams<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_id: Option<&'a str>,
    /// Left out when empty, so Codex uses its own default.
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<&'a str>,
    base_instructions: &'a str,
    /// Nothing is asked of a person: Codex never waits for an approval.
    approval_policy: &'static str,
    /// Codex's own tools can only read. Our tools come through the tool server.
    sandbox: &'static str,
    config: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    exclude_turns: Option<bool>,
}

impl<'a> ThreadParams<'a> {
    /// A new thread, or the one of `thread_id` when it is given.
    pub(super) fn new(open: &'a OpenConversation, thread_id: Option<&'a str>) -> Self {
        // The key goes in a header, in this message on the process's input,
        // never in the arguments of the process.
        let config = match &open.tool_server {
            Some(access) => json!({
                "mcp_servers": {
                    TOOL_SERVER_NAME: {
                        "url": access.url,
                        "http_headers": {
                            "Authorization": format!("Bearer {}", access.conversation_key),
                        },
                    },
                },
            }),
            None => json!({}),
        };
        Self {
            thread_id,
            model: Some(open.model_name.as_str()).filter(|name| !name.is_empty()),
            base_instructions: &open.prompt,
            approval_policy: "never",
            sandbox: "read-only",
            config,
            exclude_turns: thread_id.map(|_| false),
        }
    }
}

/// The parameters of `turn/start`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TurnStartParams<'a> {
    pub thread_id: &'a str,
    pub input: [TextInput<'a>; 1],
}

/// One piece of text of a person's input.
#[derive(Serialize)]
pub(super) struct TextInput<'a> {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub text: &'a str,
}

impl<'a> TextInput<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        Self { kind: "text", text }
    }
}

/// The answer to `thread/start` and `thread/resume`.
#[derive(Deserialize)]
pub(super) struct ThreadResponse {
    pub thread: ThreadSummary,
}

/// A thread as Codex describes it.
#[derive(Deserialize)]
pub(super) struct ThreadSummary {
    pub id: String,
    /// The turns so far, oldest first. Only a resumed thread has them.
    #[serde(default)]
    pub turns: Vec<TurnSummary>,
}

/// A turn as Codex describes it.
#[derive(Deserialize)]
pub(super) struct TurnSummary {
    pub id: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub error: Option<TurnError>,
}

/// Why a turn failed.
#[derive(Deserialize)]
pub(super) struct TurnError {
    pub message: String,
}

/// The answer to `turn/start`.
#[derive(Deserialize)]
pub(super) struct TurnStartResponse {
    pub turn: TurnSummary,
}

/// What one notification of Codex means for a turn.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Mapped {
    /// The turn this notification is about, when it says.
    pub turn_id: Option<String>,
    /// Whether it says the turn started.
    pub started: bool,
    /// The events it gives.
    pub events: Vec<BackendEvent>,
    /// Set when it ends the turn.
    pub end: Option<TurnEndReason>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeltaParams {
    turn_id: String,
    delta: String,
}

#[derive(Deserialize)]
struct TurnParams {
    turn: TurnSummary,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemParams {
    turn_id: String,
    item: Item,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    /// The tool's name, for a tool call.
    #[serde(default)]
    tool: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsageParams {
    turn_id: String,
    token_usage: TokenUsage,
}

#[derive(Deserialize)]
struct TokenUsage {
    last: TokenCounts,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenCounts {
    input_tokens: u64,
    output_tokens: u64,
}

/// Map one notification of the app server to what it means for a turn.
/// Notifications that do not matter, and ones that do not parse, give
/// nothing. A tool call is one of the tools served by our tool server (or
/// one the client gave); Codex's own commands and file changes are not
/// shown, since its own tools are read only.
pub(super) fn map_notification(method: &str, params: &Value) -> Mapped {
    match method {
        "turn/started" => match TurnParams::deserialize(params) {
            Ok(note) => Mapped {
                turn_id: Some(note.turn.id),
                started: true,
                events: vec![BackendEvent::TurnStarted],
                end: None,
            },
            Err(_) => Mapped::default(),
        },
        "item/agentMessage/delta" => match DeltaParams::deserialize(params) {
            Ok(note) => Mapped {
                turn_id: Some(note.turn_id),
                events: vec![BackendEvent::Text(note.delta)],
                ..Mapped::default()
            },
            Err(_) => Mapped::default(),
        },
        "item/started" | "item/completed" => match ItemParams::deserialize(params) {
            Ok(note) => {
                let is_call = matches!(note.item.kind.as_str(), "mcpToolCall" | "dynamicToolCall");
                let event = match (is_call, method, note.item.tool) {
                    (true, "item/started", Some(tool_name)) => {
                        Some(BackendEvent::ToolCallStarted {
                            call_id: note.item.id,
                            tool_name,
                        })
                    }
                    (true, "item/completed", _) => Some(BackendEvent::ToolCallDone {
                        call_id: note.item.id,
                    }),
                    _ => None,
                };
                Mapped {
                    turn_id: Some(note.turn_id),
                    events: event.into_iter().collect(),
                    ..Mapped::default()
                }
            }
            Err(_) => Mapped::default(),
        },
        "thread/tokenUsage/updated" => match UsageParams::deserialize(params) {
            Ok(note) => Mapped {
                turn_id: Some(note.turn_id),
                events: vec![BackendEvent::Usage {
                    input_tokens: note.token_usage.last.input_tokens,
                    output_tokens: note.token_usage.last.output_tokens,
                }],
                ..Mapped::default()
            },
            Err(_) => Mapped::default(),
        },
        "turn/completed" => match TurnParams::deserialize(params) {
            Ok(note) => {
                let end = match note.turn.status.as_deref() {
                    Some("completed") => Some(TurnEndReason::Done),
                    Some("interrupted") => Some(TurnEndReason::Interrupted),
                    Some("failed") => Some(TurnEndReason::Failed(
                        note.turn
                            .error
                            .map(|error| error.message)
                            .unwrap_or_else(|| "the turn failed".to_string()),
                    )),
                    _ => None,
                };
                Mapped {
                    turn_id: Some(note.turn.id),
                    end,
                    ..Mapped::default()
                }
            }
            Err(_) => Mapped::default(),
        },
        _ => Mapped::default(),
    }
}
