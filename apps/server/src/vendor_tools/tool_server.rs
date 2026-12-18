//! Our tool server for the vendors' AI tools (Claude Code and Codex).
//!
//! It is a small MCP server (JSON-RPC over the streamable HTTP transport, plain
//! JSON answers) on the loopback address, so only programs on this machine can
//! reach it. Each conversation gets its own key, sent as a bearer token. A
//! request with a conversation's key sees and may call exactly the tools of that
//! conversation, and a call is carried out by the tool gateway, the same one the
//! built-in loop uses, so the checks, the arguments and the approval rule are the
//! same. A call that needs an approval does not run and is not held open: the
//! tool reads that an approval was asked (backends.md, "The vendor's loop").
//!
//! The keys and the tool lists are kept in memory, forgotten on restart: a
//! restarted conversation is opened again and gets a new key. Nothing is stored.
//!
//! The turn wiring calls [`ToolServer::start`] once, then
//! [`ToolServer::open_conversation`] when it opens a conversation in a backend
//! and [`ToolServer::close_conversation`] when the conversation closes.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use heem_core::ports::ai::ToolCall;
use heem_core::ports::conversation_backend::ToolServerAccess;
use heem_core::ports::tool::ToolSpec;
use heem_modules::gateway::{Caller, Gateway, ToolOutcome};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// The newest MCP version this server speaks. A client that asks for another
/// one is answered with this one and decides itself.
const PROTOCOL_VERSION: &str = "2025-06-18";

/// What one open conversation may do.
struct OpenedConversation {
    /// Who the calls are made for.
    caller: Caller,
    /// The tools the conversation may see and call.
    tools: Vec<ToolSpec>,
}

/// What the request handler shares.
struct Shared {
    gateway: Arc<Gateway>,
    // Kept in memory, forgotten on restart: key -> conversation.
    conversations: Mutex<HashMap<String, OpenedConversation>>,
}

/// The tool server. Dropping it stops the listening.
pub struct ToolServer {
    shared: Arc<Shared>,
    address: SocketAddr,
    listening: JoinHandle<()>,
}

impl ToolServer {
    /// Start listening on a free port of the loopback address. Calls go
    /// through `gateway`.
    pub async fn start(gateway: Arc<Gateway>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared {
            gateway,
            conversations: Mutex::new(HashMap::new()),
        });
        let router = Router::new()
            .route(
                "/mcp",
                post(handle_post).get(refuse_method).delete(end_session),
            )
            .with_state(shared.clone());
        let listening = tokio::spawn(async move {
            if let Err(error) = axum::serve(listener, router).await {
                tracing::warn!("the tool server stopped: {error}");
            }
        });
        Ok(Self {
            shared,
            address,
            listening,
        })
    }

    /// Open a conversation: give it a new key and the tools it may use. The
    /// access goes into `OpenConversation::tool_server`.
    pub fn open_conversation(&self, caller: Caller, tools: Vec<ToolSpec>) -> ToolServerAccess {
        let conversation_key = new_key();
        self.shared
            .conversations
            .lock()
            .expect("the key list is never left locked by a panic")
            .insert(
                conversation_key.clone(),
                OpenedConversation { caller, tools },
            );
        ToolServerAccess {
            url: format!("http://{}/mcp", self.address),
            conversation_key,
        }
    }

    /// The conversation closed: take its key back. The key is refused from now on.
    pub fn close_conversation(&self, conversation_key: &str) {
        self.shared
            .conversations
            .lock()
            .expect("the key list is never left locked by a panic")
            .remove(conversation_key);
    }
}

impl Drop for ToolServer {
    fn drop(&mut self) {
        self.listening.abort();
    }
}

/// A key nobody can guess: 32 random bytes in hex.
fn new_key() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).expect("the system has a source of random numbers");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The name the vendor's tool sees: the vendors allow letters, digits, `_` and
/// `-` only, so a dot is written as `__`, as the AI providers do.
fn wire_name(name: &str) -> String {
    name.replace('.', "__")
}

async fn refuse_method() -> StatusCode {
    StatusCode::METHOD_NOT_ALLOWED
}

async fn end_session() -> StatusCode {
    StatusCode::OK
}

async fn handle_post(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let key = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let found = key.and_then(|key| {
        let conversations = shared
            .conversations
            .lock()
            .expect("the key list is never left locked by a panic");
        conversations
            .get(key)
            .map(|conversation| (conversation.caller.clone(), conversation.tools.clone()))
    });
    let Some((caller, tools)) = found else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(request) = serde_json::from_slice::<Value>(&body) else {
        return rpc_error(Value::Null, -32700, "the body is not JSON");
    };
    let id = request.get("id").cloned();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let Some(id) = id else {
        // A notification, such as `notifications/initialized`: no answer.
        return StatusCode::ACCEPTED.into_response();
    };
    match method {
        "initialize" => {
            let version = request
                .pointer("/params/protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or(PROTOCOL_VERSION);
            rpc_result(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "heem", "version": env!("CARGO_PKG_VERSION") },
                }),
            )
        }
        "ping" => rpc_result(id, json!({})),
        "tools/list" => {
            let listed: Vec<Value> = tools
                .iter()
                .map(|tool| {
                    json!({
                        "name": wire_name(&tool.name),
                        "description": tool.description,
                        "inputSchema": tool.parameters,
                    })
                })
                .collect();
            rpc_result(id, json!({ "tools": listed }))
        }
        "tools/call" => {
            let asked = request
                .pointer("/params/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let Some(tool) = tools.iter().find(|tool| wire_name(&tool.name) == asked) else {
                return rpc_error(id, -32602, "there is no such tool");
            };
            let arguments = request
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let call = ToolCall {
                id: id.to_string(),
                name: tool.name.clone(),
                args: arguments,
            };
            let outcome = shared.gateway.call(&caller, &call).await;
            let failed = !matches!(outcome, ToolOutcome::Done(_));
            rpc_result(
                id,
                json!({
                    "content": [{ "type": "text", "text": outcome.for_model().to_string() }],
                    "isError": failed,
                }),
            )
        }
        _ => rpc_error(id, -32601, "the method is not known"),
    }
}

fn rpc_result(id: Value, result: Value) -> Response {
    json_response(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn rpc_error(id: Value, code: i32, message: &str) -> Response {
    json_response(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    }))
}

fn json_response(body: Value) -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use heem_core::fakes::{FakePermissionCheck, FakeTool};
    use heem_core::ports::permission::{Actor, Risk, Role};
    use heem_core::ports::tool::Tool;
    use heem_modules::gateway::AssistantModules;
    use heem_protocol::ids::{AssistantId, DeviceId, PersonId};

    use super::*;

    fn spec(name: &str) -> ToolSpec {
        ToolSpec {
            name: name.to_string(),
            module: "lists".to_string(),
            description: "A fake tool.".to_string(),
            parameters: json!({ "type": "object", "properties": { "text": { "type": "string" } } }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    fn caller() -> Caller {
        Caller {
            actor: Actor {
                device: DeviceId("device-1".to_string()),
                person: Some(PersonId("person-1".to_string())),
                role: Some(Role::Member),
            },
            assistant: AssistantId("assistant-1".to_string()),
            assistant_modules: AssistantModules::Named(BTreeSet::from(["lists".to_string()])),
            guest_assistant: false,
            capabilities: Default::default(),
            turn_read_outside: false,
        }
    }

    /// A server with two fake tools, `lists.first` and `lists.second`.
    async fn server() -> (ToolServer, Arc<FakeTool>) {
        let first = Arc::new(FakeTool::new(spec("lists.first"), Ok(json!({ "ok": 1 }))));
        let second = Arc::new(FakeTool::new(spec("lists.second"), Ok(json!({ "ok": 2 }))));
        let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
        gateway.register(first.clone() as Arc<dyn Tool>);
        gateway.register(second);
        (ToolServer::start(Arc::new(gateway)).await.unwrap(), first)
    }

    async fn post_rpc(access: &ToolServerAccess, key: &str, body: Value) -> reqwest::Response {
        reqwest::Client::new()
            .post(&access.url)
            .bearer_auth(key)
            .json(&body)
            .send()
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_key_sees_only_its_conversations_tools() {
        let (server, _) = server().await;
        let access = server.open_conversation(caller(), vec![spec("lists.first")]);
        let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
        let answer: Value = post_rpc(&access, &access.conversation_key, list)
            .await
            .json()
            .await
            .unwrap();
        let names: Vec<&str> = answer["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["lists__first"]);
        // A tool of the gateway that is not on the conversation's list is not callable.
        let call = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "lists__second", "arguments": {} } });
        let answer: Value = post_rpc(&access, &access.conversation_key, call)
            .await
            .json()
            .await
            .unwrap();
        assert!(answer.get("error").is_some());
    }

    #[tokio::test]
    async fn an_unknown_or_returned_key_is_refused() {
        let (server, _) = server().await;
        let access = server.open_conversation(caller(), vec![spec("lists.first")]);
        let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
        let unknown = post_rpc(&access, "not-a-key", list.clone()).await;
        assert_eq!(unknown.status(), StatusCode::UNAUTHORIZED);
        server.close_conversation(&access.conversation_key);
        let returned = post_rpc(&access, &access.conversation_key, list).await;
        assert_eq!(returned.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn a_call_reaches_the_tool_and_its_result_comes_back() {
        let (server, tool) = server().await;
        let access = server.open_conversation(caller(), vec![spec("lists.first")]);
        let call = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "lists__first", "arguments": { "text": "milk" } } });
        let answer: Value = post_rpc(&access, &access.conversation_key, call)
            .await
            .json()
            .await
            .unwrap();
        assert_eq!(answer["result"]["isError"], json!(false));
        assert_eq!(
            answer["result"]["content"][0]["text"],
            json!(json!({ "ok": 1 }).to_string())
        );
        let calls = tool.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, json!({ "text": "milk" }));
    }

    /// The proof with the real `claude`: run by hand, with
    /// `cargo nextest run -p heem-server --run-ignored only real_claude`.
    #[tokio::test]
    #[ignore = "needs the claude tool, signed in, and the network"]
    async fn real_claude_lists_and_calls_a_tool() {
        let (server, tool) = server().await;
        let access = server.open_conversation(caller(), vec![spec("lists.first")]);
        let config = json!({ "mcpServers": { "heem": {
            "type": "http",
            "url": access.url,
            "headers": { "Authorization": format!("Bearer {}", access.conversation_key) },
        } } });
        let output = tokio::process::Command::new("claude")
            .args([
                "-p",
                "Call the tool lists__first once with text \"milk\", then say done.",
                "--mcp-config",
                &config.to_string(),
                "--strict-mcp-config",
                "--allowedTools",
                "mcp__heem__lists__first",
                "--output-format",
                "text",
            ])
            .output()
            .await
            .unwrap();
        println!("{}", String::from_utf8_lossy(&output.stdout));
        assert_eq!(tool.calls().len(), 1);
    }
}
