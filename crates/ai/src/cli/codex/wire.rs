//! The few messages of Codex's app server that the backend uses, written
//! from the JSON Schema that `codex app-server generate-json-schema` makes
//! for the fixed version (0.174.0). Codex's own crate for these types
//! cannot be used: it pulls in `libsqlite3-sys` 0.39, and the server has 0.40.
//!
//! Requests are sent as one JSON object a line, without a `jsonrpc` field.
//! Unknown fields are ignored on the way in.

use std::path::Path;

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
    /// Codex asks before every command and patch of its own tools, and the
    /// backend denies each (see [`answer_to_server_request`]).
    approval_policy: &'static str,
    /// Nothing may be written, should a tool of Codex's own be left that
    /// has no setting to switch it off.
    sandbox: &'static str,
    /// An empty folder, so no project's settings or instruction files are
    /// found.
    cwd: &'a Path,
    config: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    exclude_turns: Option<bool>,
}

impl<'a> ThreadParams<'a> {
    /// A new thread, or the one of `thread_id` when it is given, run in the
    /// empty folder `cwd`.
    pub(super) fn new(
        open: &'a OpenConversation,
        thread_id: Option<&'a str>,
        cwd: &'a Path,
    ) -> Self {
        let mut config = vendor_features_off();
        // The key goes in a header, in this message on the process's input,
        // never in the arguments of the process. Our tools run without
        // asking: the tool server decides what is allowed.
        if let Some(access) = &open.tool_server {
            config["mcp_servers"] = json!({
                TOOL_SERVER_NAME: {
                    "url": access.url,
                    "http_headers": {
                        "Authorization": format!("Bearer {}", access.conversation_key),
                    },
                    "default_tools_approval_mode": "approve",
                },
            });
        }
        Self {
            thread_id,
            model: Some(open.model_name.as_str()).filter(|name| !name.is_empty()),
            base_instructions: &open.prompt,
            approval_policy: APPROVAL_POLICY,
            sandbox: "read-only",
            cwd,
            config,
            exclude_turns: thread_id.map(|_| false),
        }
    }
}

/// The approval policy of 0.174.0 that asks before every command and every
/// patch not allowed by a rule: "untrusted".
const APPROVAL_POLICY: &str = "untrusted";

/// The settings of 0.174.0 that switch off Codex's own features: its own
/// tools (shell, command runner, image viewing and making, web search,
/// agents and their native tools, apps, plugins, sleep, goals, tool
/// suggestions, questions to the user, browser and computer use), its
/// hooks and memory, the loading of instruction files (`AGENTS.md` and the
/// like) and skills' instructions. Each name was checked against the
/// version: Codex warns about a setting it does not know.
///
/// Some tools have no setting: `exec` and `wait` (which carry its patch
/// tool, its tools for reading a tool server's resources, and the clock)
/// and `send_message_to_user_async`. A command or patch they start asks for
/// approval and is denied; the read-only sandbox is the second guard.
fn vendor_features_off() -> Value {
    json!({
        "tools": { "experimental_request_user_input": { "enabled": false } },
        "features": {
            "multi_agent_v2": { "disable_native_tools": true },
            "shell_tool": false,
            "unified_exec": false,
            "view_image": false,
            "image_generation": false,
            "multi_agent": false,
            "apps": false,
            "plugins": false,
            "hooks": false,
            "memories": false,
            "browser_use": false,
            "computer_use": false,
            "goals": false,
            "tool_suggest": false,
            "sleep_tool": false,
        },
        "web_search": "disabled",
        "project_doc_max_bytes": 0,
        "skills": { "include_instructions": false },
    })
}

/// The answer to a request of the server, or `None` to refuse it. Every
/// approval for Codex's own tools is denied, and no permission is given:
/// a command, a file change (also in the older form of each), more
/// permissions, and a form a tool server asks to be filled. Our own tools
/// need none of these.
pub(super) fn answer_to_server_request(method: &str) -> Option<Value> {
    match method {
        "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => {
            Some(json!({"decision": "decline"}))
        }
        // The older form's `ReviewDecision` takes `denied` only with a
        // rejection.
        "execCommandApproval" | "applyPatchApproval" => {
            Some(json!({"decision": {"denied": {"rejection": "Not allowed"}}}))
        }
        "item/permissions/requestApproval" => Some(json!({"permissions": {}, "scope": "turn"})),
        "mcpServer/elicitation/request" => Some(json!({"action": "decline"})),
        _ => None,
    }
}

/// The parameters of `turn/start`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TurnStartParams<'a> {
    pub thread_id: &'a str,
    pub input: [TextInput<'a>; 1],
    /// The same as the thread's, so a turn never runs with fewer approvals.
    pub approval_policy: &'static str,
}

impl<'a> TurnStartParams<'a> {
    pub(super) fn new(thread_id: &'a str, text: &'a str) -> Self {
        Self {
            thread_id,
            input: [TextInput::new(text)],
            approval_policy: APPROVAL_POLICY,
        }
    }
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
/// shown, since its own tools are switched off.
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
