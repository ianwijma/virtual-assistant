//! Our tool server for the vendors' AI tools (Claude Code and Codex).
//!
//! It is a small MCP server (JSON-RPC over the streamable HTTP transport, plain
//! JSON answers) on the loopback address, so only programs on this machine can
//! reach it. Each conversation gets its own key, sent as a bearer token. A
//! request with a conversation's key sees and may call exactly the tools of that
//! conversation, and a call is carried out by the tool gateway, the same one the
//! built-in loop uses, so the checks, the arguments and the approval rule are the
//! same. A call that needs an approval does not run and is not held open: for
//! now the tool reads an error, as no approval can be asked from a vendor turn
//! yet (decision 1808).
//!
//! The keys and the tool lists are kept in memory, forgotten on restart: a
//! restarted conversation is opened again and gets a new key.
//!
//! A call whose result comes from outside the house, such as an email, marks
//! the conversation at once (decision 1815): every later call of the key sees
//! the mark, also in later turns. The mark is also stored through
//! [`OutsideReadMarks`], where the built-in loop keeps it, so the next turn
//! starts marked, also after a restart.
//!
//! The turn wiring calls [`ToolServer::start`] once, then
//! [`ToolServer::open_conversation`] when it opens a conversation in a backend,
//! [`ToolServer::update_conversation`] at each later turn and
//! [`ToolServer::close_conversation`] when the conversation closes.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use axum::Router;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use heem_core::character::without_tag_brackets;
use heem_core::ports::PortError;
use heem_core::ports::ai::ToolCall;
use heem_core::ports::conversation_backend::ToolServerAccess;
use heem_core::ports::tool::ToolSpec;
use heem_modules::gateway::{Caller, Gateway, ToolOutcome};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use crate::conversation::{Conversations, STEP_LIMIT, TimedOutTools, UsedTools};

/// Where the tool server stores that a conversation read text from outside the
/// house: the store the built-in loop marks.
pub trait OutsideReadMarks: Send + Sync {
    /// Mark the conversation. `email_id` is the email that was read, when known.
    fn mark_read_outside(
        &self,
        conversation_id: &str,
        email_id: Option<&str>,
    ) -> Result<(), PortError>;

    /// Where the tools of the turn that just started are noted.
    fn used_tools(&self, _conversation_id: &str) -> Option<Arc<UsedTools>> {
        None
    }
}

impl OutsideReadMarks for Conversations {
    fn mark_read_outside(
        &self,
        conversation_id: &str,
        email_id: Option<&str>,
    ) -> Result<(), PortError> {
        Conversations::mark_read_outside(self, conversation_id, email_id)
    }

    fn used_tools(&self, conversation_id: &str) -> Option<Arc<UsedTools>> {
        self.used_tools_of_vendor_turn(conversation_id)
    }
}

/// The one MCP version this server speaks. `initialize` always answers it, and
/// the client decides whether it can work with it.
const PROTOCOL_VERSION: &str = "2025-06-18";

/// The error a call that needs an approval gets, until a vendor turn can ask one.
pub const NO_APPROVAL_YET: &str =
    "this tool needs an approval, which this assistant cannot ask yet";

/// The error a call past the turn's limit of tool calls gets. The limit is the
/// built-in loop's step limit, [`STEP_LIMIT`].
pub const TOOL_CALL_LIMIT_REACHED: &str = "this turn has reached its limit of tool calls: call no more tools and answer the person in words";

/// The count of admitted calls of a closed key: no call is admitted past it.
const KEY_CLOSED: usize = usize::MAX;

/// What one open conversation may do in its current turn.
struct OpenedConversation {
    /// The tool calls admitted in the current turn. A new turn gets a new
    /// `OpenedConversation`, so the count starts again at each turn.
    admitted_calls: AtomicUsize,
    /// Our conversation id.
    conversation_id: String,
    /// Who the calls are made for. Its outside-read mark is `read_outside`.
    caller: Caller,
    /// The conversation has read text from outside the house. Set by a call
    /// whose result comes from outside, and carried into the next turn.
    read_outside: AtomicBool,
    /// Where the tools of this turn are noted. Kept with the turn: a call that
    /// ends after it is never noted for the next one.
    used_tools: Option<Arc<UsedTools>>,
    /// The tools that ran out of time in this turn.
    timed_out: TimedOutTools,
    /// The tools the conversation may see and call.
    tools: Vec<ToolSpec>,
    /// The outgoing name of each tool -> its place in `tools`. No two tools
    /// share an outgoing name, so a call reaches exactly the tool it names.
    by_outgoing_name: HashMap<String, usize>,
}

/// What the request handler shares.
struct Shared {
    gateway: Arc<Gateway>,
    /// Where an outside read is stored. Without it, the mark lives only as
    /// long as the key. Held weakly: the conversations own the vendor turns,
    /// which own this server, so a strong hold would keep all of them alive.
    marks: OnceLock<Weak<dyn OutsideReadMarks>>,
    // Kept in memory, forgotten on restart: SHA-256 of the key -> conversation.
    // The key itself is not kept, and is looked up by its hash, so no key is
    // compared byte by byte.
    conversations: Mutex<HashMap<[u8; 32], Arc<OpenedConversation>>>,
}

impl Shared {
    /// Where the tools of the turn that starts now are noted.
    fn used_tools(&self, conversation_id: &str) -> Option<Arc<UsedTools>> {
        self.marks.get()?.upgrade()?.used_tools(conversation_id)
    }
}

/// The hash a conversation's key is kept under.
fn key_hash(key: &str) -> [u8; 32] {
    Sha256::digest(key.as_bytes()).into()
}

/// The tool server. [`ToolServer::shutdown`] or dropping it stops the listening.
pub struct ToolServer {
    shared: Arc<Shared>,
    address: SocketAddr,
    /// Taken by [`ToolServer::shutdown`].
    listening: Mutex<Option<JoinHandle<()>>>,
}

impl ToolServer {
    /// Start listening on a free port of the loopback address. Calls go
    /// through `gateway`.
    pub async fn start(gateway: Arc<Gateway>) -> std::io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared {
            gateway,
            marks: OnceLock::new(),
            conversations: Mutex::new(HashMap::new()),
        });
        let router = Router::new()
            .route(
                "/mcp",
                post(handle_post).get(refuse_method).delete(refuse_method),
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
            listening: Mutex::new(Some(listening)),
        })
    }

    /// The loopback address the server listens on.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Stop listening and wait until the port is let go.
    pub async fn shutdown(&self) {
        let listening = self
            .listening
            .lock()
            .expect("the listening task is never left locked by a panic")
            .take();
        if let Some(listening) = listening {
            listening.abort();
            let _ = listening.await;
        }
    }

    /// Store outside reads here, where the built-in loop marks: the server
    /// wiring sets the conversations once. Held weakly, so the caller keeps
    /// `marks` alive.
    pub fn set_outside_read_marks(&self, marks: Arc<dyn OutsideReadMarks>) {
        let _ = self.shared.marks.set(Arc::downgrade(&marks));
    }

    /// Open conversation `conversation_id`: give it a new key and the tools it
    /// may use. The access goes into `OpenConversation::tool_server`.
    ///
    /// Refused, with the reason, when two tools would go out under the same
    /// name or a tool's input schema does not have the top-level type
    /// `"object"` (the vendors' tool discovery breaks on it).
    pub fn open_conversation(
        &self,
        conversation_id: &str,
        caller: Caller,
        tools: Vec<ToolSpec>,
    ) -> Result<ToolServerAccess, String> {
        let mut opened = opened_conversation(conversation_id, caller, tools)?;
        opened.used_tools = self.shared.used_tools(conversation_id);
        let conversation_key = new_key();
        self.shared
            .conversations
            .lock()
            .expect("the key list is never left locked by a panic")
            .insert(key_hash(&conversation_key), Arc::new(opened));
        Ok(ToolServerAccess {
            url: format!("http://{}/mcp", self.address),
            conversation_key,
        })
    }

    /// A new turn of an open conversation: its calls run for this turn's
    /// caller (person, device, capabilities) and tools. An outside read of an
    /// earlier turn stays marked. Refused like [`Self::open_conversation`], and
    /// when the key is not open.
    pub fn update_conversation(
        &self,
        conversation_key: &str,
        caller: Caller,
        tools: Vec<ToolSpec>,
    ) -> Result<(), String> {
        let mut conversations = self
            .shared
            .conversations
            .lock()
            .expect("the key list is never left locked by a panic");
        match conversations.get_mut(&key_hash(conversation_key)) {
            Some(slot) => {
                let mut opened = opened_conversation(&slot.conversation_id, caller, tools)?;
                opened.used_tools = self.shared.used_tools(&slot.conversation_id);
                if slot.read_outside.load(Ordering::SeqCst) {
                    opened.read_outside.store(true, Ordering::SeqCst);
                }
                *slot = Arc::new(opened);
                Ok(())
            }
            None => Err("the conversation key is not open".to_string()),
        }
    }

    /// The conversation closed: take its key back. The key is refused from now
    /// on, also by a request that already holds it, so no call is admitted
    /// after this. Returns the calls admitted in its current turn; zero when
    /// the key was not open.
    pub fn close_conversation(&self, conversation_key: &str) -> usize {
        let removed = self
            .shared
            .conversations
            .lock()
            .expect("the key list is never left locked by a panic")
            .remove(&key_hash(conversation_key));
        removed.map_or(0, |opened| {
            opened.admitted_calls.swap(KEY_CLOSED, Ordering::SeqCst)
        })
    }

    /// The tool calls admitted in the conversation's current turn. Zero when
    /// the key is not open.
    #[cfg(test)]
    pub(crate) fn admitted_calls(&self, conversation_key: &str) -> usize {
        self.shared
            .conversations
            .lock()
            .expect("the key list is never left locked by a panic")
            .get(&key_hash(conversation_key))
            .map_or(0, |opened| opened.admitted_calls.load(Ordering::SeqCst))
    }

    /// How many keys are open.
    #[cfg(test)]
    pub(crate) fn open_keys(&self) -> usize {
        self.shared
            .conversations
            .lock()
            .expect("the key list is never left locked by a panic")
            .len()
    }
}

impl Drop for ToolServer {
    fn drop(&mut self) {
        if let Ok(mut listening) = self.listening.lock()
            && let Some(listening) = listening.take()
        {
            listening.abort();
        }
    }
}

/// What a conversation may do with these tools. Refused, with the reason, when
/// two tools would go out under the same name or a tool's input schema does
/// not have the top-level type `"object"`.
fn opened_conversation(
    conversation_id: &str,
    caller: Caller,
    tools: Vec<ToolSpec>,
) -> Result<OpenedConversation, String> {
    let mut by_outgoing_name = HashMap::new();
    for (place, tool) in tools.iter().enumerate() {
        if tool.parameters.get("type") != Some(&json!("object")) {
            return Err(format!(
                "the input schema of the tool {} is not an object schema (its type is not \"object\")",
                tool.name
            ));
        }
        if let Some(earlier) = by_outgoing_name.insert(wire_name(&tool.name), place) {
            return Err(format!(
                "the tools {} and {} would go out under the same name {}",
                tools[earlier].name,
                tool.name,
                wire_name(&tool.name)
            ));
        }
    }
    Ok(OpenedConversation {
        admitted_calls: AtomicUsize::new(0),
        conversation_id: conversation_id.to_string(),
        read_outside: AtomicBool::new(caller.turn_read_outside),
        used_tools: None,
        timed_out: TimedOutTools::default(),
        caller,
        tools,
        by_outgoing_name,
    })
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

/// Whether an `Origin` header names this machine. A web page in a browser sends
/// its origin, and a page of another site must not reach the server.
fn is_loopback_origin(origin: &str) -> bool {
    let Some((scheme, rest)) = origin.split_once("://") else {
        return false;
    };
    if scheme != "http" && scheme != "https" {
        return false;
    }
    let host = if rest.starts_with('[') {
        rest.find(']').map(|end| &rest[..=end])
    } else {
        rest.split([':', '/']).next()
    };
    matches!(host, Some("localhost" | "127.0.0.1" | "[::1]"))
}

async fn handle_post(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Some(origin) = headers.get(header::ORIGIN)
        && !origin.to_str().is_ok_and(is_loopback_origin)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let key = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let found = key.and_then(|key| {
        shared
            .conversations
            .lock()
            .expect("the key list is never left locked by a panic")
            .get(&key_hash(key))
            .cloned()
    });
    let Some(conversation) = found else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let tools = &conversation.tools;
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
        "initialize" => rpc_result(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "heem", "version": env!("CARGO_PKG_VERSION") },
            }),
        ),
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
            let Some(tool) = conversation
                .by_outgoing_name
                .get(asked)
                .map(|place| &tools[*place])
            else {
                return rpc_error(id, -32602, "there is no such tool");
            };
            // A turn may make at most as many calls as the built-in loop has
            // steps, so a vendor's loop that gets stuck calling tools stops.
            let admitted = conversation.admitted_calls.try_update(
                Ordering::SeqCst,
                Ordering::SeqCst,
                |count| (count < STEP_LIMIT).then_some(count + 1),
            );
            if admitted == Err(KEY_CLOSED) {
                return StatusCode::UNAUTHORIZED.into_response();
            }
            if admitted.is_err() {
                let refused = json!({ "error": TOOL_CALL_LIMIT_REACHED });
                return rpc_result(
                    id,
                    json!({
                        "content": [{ "type": "text", "text": refused.to_string() }],
                        "isError": true,
                    }),
                );
            }
            let arguments = request
                .pointer("/params/arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let call = ToolCall {
                id: id.to_string(),
                name: tool.name.clone(),
                args: arguments,
            };
            // The call sees the conversation's mark as it is now.
            let caller = Caller {
                turn_read_outside: conversation.read_outside.load(Ordering::SeqCst),
                ..conversation.caller.clone()
            };
            let outcome = match conversation.timed_out.refusal(&call.name) {
                Some(refusal) => refusal,
                None => {
                    let running = shared.gateway.call(&caller, &call);
                    match &conversation.used_tools {
                        Some(used_tools) => used_tools.time(&call.name, running).await,
                        None => running.await,
                    }
                }
            };
            conversation.timed_out.note(&call.name, &outcome);
            if matches!(outcome, ToolOutcome::Done(_))
                && let Some(used_tools) = &conversation.used_tools
            {
                used_tools.note(&call.name);
            }
            let mut is_outside = false;
            if let ToolOutcome::Done(value) = &outcome
                && shared.gateway.result_comes_from_outside(&call.name)
            {
                is_outside = true;
                conversation.read_outside.store(true, Ordering::SeqCst);
                if let Some(marks) = shared.marks.get().and_then(Weak::upgrade) {
                    let email_id = value["email_id"].as_str();
                    if let Err(error) =
                        marks.mark_read_outside(&conversation.conversation_id, email_id)
                    {
                        tracing::warn!("the outside read was not stored: {error}");
                    }
                }
            }
            let failed = !matches!(outcome, ToolOutcome::Done(_));
            // No approval can be asked from a vendor turn yet: the call does
            // not run and the tool reads an error (decision 1808).
            let result = match outcome {
                ToolOutcome::NeedsApproval { .. } => json!({ "error": NO_APPROVAL_YET }),
                other => other.for_model(),
            };
            let mut text = result.to_string();
            if is_outside {
                // What the model reads out of it is then no tag of its own.
                text = without_tag_brackets(&text);
            }
            rpc_result(
                id,
                json!({
                    "content": [{ "type": "text", "text": text }],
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
    use heem_core::ports::tool::{Tool, ToolContext};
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
            speaker_is_known: true,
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
        let access = server
            .open_conversation("conversation-1", caller(), vec![spec("lists.first")])
            .unwrap();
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
        let access = server
            .open_conversation("conversation-1", caller(), vec![spec("lists.first")])
            .unwrap();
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
        let access = server
            .open_conversation("conversation-1", caller(), vec![spec("lists.first")])
            .unwrap();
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

    #[tokio::test]
    async fn a_call_that_needs_an_approval_gets_an_error_and_does_not_run() {
        let mut needs_approval = spec("lists.first");
        needs_approval.approval = Some(heem_core::approvals::ApprovalKind::Personal);
        let tool = Arc::new(FakeTool::new(
            needs_approval.clone(),
            Ok(json!({ "ok": 1 })),
        ));
        let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
        gateway.register(tool.clone() as Arc<dyn Tool>);
        let server = ToolServer::start(Arc::new(gateway)).await.unwrap();
        let access = server
            .open_conversation("conversation-1", caller(), vec![needs_approval])
            .unwrap();
        let call = json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "lists__first", "arguments": { "text": "milk" } } });
        let answer: Value = post_rpc(&access, &access.conversation_key, call)
            .await
            .json()
            .await
            .unwrap();
        assert_eq!(answer["result"]["isError"], json!(true));
        assert_eq!(
            answer["result"]["content"][0]["text"],
            json!(json!({ "error": NO_APPROVAL_YET }).to_string())
        );
        assert!(tool.calls().is_empty());
    }

    /// A tool whose result comes from outside the house, like an email.
    struct OutsideTool(FakeTool);

    #[async_trait::async_trait]
    impl Tool for OutsideTool {
        fn spec(&self) -> ToolSpec {
            self.0.spec()
        }

        async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
            self.0.call(ctx, args).await
        }

        fn result_comes_from_outside(&self) -> bool {
            true
        }
    }

    /// The outside reads stored: the conversation and the email.
    #[derive(Default)]
    struct StoredMarks(Mutex<Vec<(String, Option<String>)>>);

    impl OutsideReadMarks for StoredMarks {
        fn mark_read_outside(
            &self,
            conversation_id: &str,
            email_id: Option<&str>,
        ) -> Result<(), PortError> {
            self.0
                .lock()
                .unwrap()
                .push((conversation_id.to_string(), email_id.map(str::to_string)));
            Ok(())
        }
    }

    #[tokio::test]
    async fn a_call_after_an_outside_read_is_made_with_the_mark() {
        let read = spec("lists.read_email");
        let mut send = spec("lists.send");
        send.risk = Risk::Message;
        let reader = OutsideTool(FakeTool::new(
            read.clone(),
            Ok(json!({ "email_id": "email-1" })),
        ));
        let sender = Arc::new(FakeTool::new(send.clone(), Ok(json!({ "sent": true }))));
        let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
        gateway.register(Arc::new(reader));
        gateway.register(sender.clone() as Arc<dyn Tool>);
        let server = ToolServer::start(Arc::new(gateway)).await.unwrap();
        let marks = Arc::new(StoredMarks::default());
        server.set_outside_read_marks(marks.clone());
        let access = server
            .open_conversation("conversation-1", caller(), vec![read, send.clone()])
            .unwrap();
        let call = |name: &str| {
            json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/call",
                "params": { "name": name, "arguments": { "text": "hi" } } })
        };
        post_rpc(&access, &access.conversation_key, call("lists__read_email")).await;
        let answer: Value = post_rpc(&access, &access.conversation_key, call("lists__send"))
            .await
            .json()
            .await
            .unwrap();
        // The send is marked, so it needs an approval and does not run.
        assert_eq!(
            answer["result"]["content"][0]["text"],
            json!(json!({ "error": NO_APPROVAL_YET }).to_string())
        );
        assert!(sender.calls().is_empty());
        assert_eq!(
            *marks.0.lock().unwrap(),
            [("conversation-1".to_string(), Some("email-1".to_string()))]
        );
        // A later turn keeps the mark.
        server
            .update_conversation(&access.conversation_key, caller(), vec![send])
            .unwrap();
        post_rpc(&access, &access.conversation_key, call("lists__send")).await;
        assert!(sender.calls().is_empty());
    }

    /// A tool that says when it started and ends when it is told to.
    #[derive(Default)]
    struct SlowTool {
        started: tokio::sync::Notify,
        may_end: tokio::sync::Notify,
    }

    #[async_trait::async_trait]
    impl Tool for SlowTool {
        fn spec(&self) -> ToolSpec {
            spec("lists.slow")
        }

        async fn call(&self, _ctx: &ToolContext, _args: Value) -> Result<Value, PortError> {
            self.started.notify_one();
            self.may_end.notified().await;
            Ok(json!({ "ok": true }))
        }
    }

    /// Where the turn that runs now notes its tools.
    #[derive(Default)]
    struct TurnNotes(Mutex<Option<Arc<UsedTools>>>);

    impl OutsideReadMarks for TurnNotes {
        fn mark_read_outside(&self, _: &str, _: Option<&str>) -> Result<(), PortError> {
            Ok(())
        }

        fn used_tools(&self, _: &str) -> Option<Arc<UsedTools>> {
            self.0.lock().unwrap().clone()
        }
    }

    #[tokio::test]
    async fn a_call_that_ends_after_its_turn_is_noted_for_that_turn() {
        let slow = Arc::new(SlowTool::default());
        let mut gateway = Gateway::new(Arc::new(FakePermissionCheck::allow_all()));
        gateway.register(slow.clone() as Arc<dyn Tool>);
        let server = ToolServer::start(Arc::new(gateway)).await.unwrap();
        let notes = Arc::new(TurnNotes::default());
        server.set_outside_read_marks(notes.clone());
        let turns = [
            Arc::new(UsedTools::default()),
            Arc::new(UsedTools::default()),
        ];
        *notes.0.lock().unwrap() = Some(turns[0].clone());
        let access = server
            .open_conversation("conversation-1", caller(), vec![spec("lists.slow")])
            .unwrap();
        let call = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": { "name": "lists__slow", "arguments": { "text": "hi" } } });
        tokio::join!(post_rpc(&access, &access.conversation_key, call), async {
            slow.started.notified().await;
            // The next turn starts while the call still runs.
            *notes.0.lock().unwrap() = Some(turns[1].clone());
            server
                .update_conversation(&access.conversation_key, caller(), vec![spec("lists.slow")])
                .unwrap();
            slow.may_end.notify_one();
        });
        let noted = turns[0].message(None).expect("its own turn has it");
        assert_eq!(noted.tool_names, ["lists.slow"]);
        assert!(turns[1].message(None).is_none());
    }

    #[tokio::test]
    async fn a_call_past_the_turns_limit_is_refused_and_a_new_turn_starts_again() {
        let (server, tool) = server().await;
        let access = server
            .open_conversation("conversation-1", caller(), vec![spec("lists.first")])
            .unwrap();
        let call = json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "lists__first", "arguments": { "text": "milk" } } });
        for _ in 0..STEP_LIMIT {
            post_rpc(&access, &access.conversation_key, call.clone()).await;
        }
        let answer: Value = post_rpc(&access, &access.conversation_key, call.clone())
            .await
            .json()
            .await
            .unwrap();
        assert_eq!(answer["result"]["isError"], json!(true));
        assert_eq!(
            answer["result"]["content"][0]["text"],
            json!(json!({ "error": TOOL_CALL_LIMIT_REACHED }).to_string())
        );
        assert_eq!(tool.calls().len(), STEP_LIMIT);
        assert_eq!(server.admitted_calls(&access.conversation_key), STEP_LIMIT);

        // The next turn may call again.
        server
            .update_conversation(
                &access.conversation_key,
                caller(),
                vec![spec("lists.first")],
            )
            .unwrap();
        post_rpc(&access, &access.conversation_key, call).await;
        assert_eq!(tool.calls().len(), STEP_LIMIT + 1);
    }

    #[tokio::test]
    async fn two_tools_with_the_same_outgoing_name_are_refused() {
        let (server, _) = server().await;
        let refused = server
            .open_conversation("conversation-1", caller(), vec![spec("a.b"), spec("a__b")])
            .unwrap_err();
        assert!(
            refused.contains("a.b") && refused.contains("a__b"),
            "{refused}"
        );
    }

    #[tokio::test]
    async fn a_tool_whose_input_schema_is_not_an_object_is_refused() {
        let (server, _) = server().await;
        for not_an_object in [
            json!(true),
            json!({ "type": "string" }),
            json!({ "properties": {} }),
        ] {
            let mut bad = spec("lists.first");
            bad.parameters = not_an_object;
            let refused = server
                .open_conversation("conversation-1", caller(), vec![bad])
                .unwrap_err();
            assert!(refused.contains("lists.first"), "{refused}");
        }
    }

    #[tokio::test]
    async fn initialize_always_answers_the_one_version_and_foreign_origins_are_refused() {
        let (server, _) = server().await;
        let access = server
            .open_conversation("conversation-1", caller(), vec![spec("lists.first")])
            .unwrap();
        for (asked, expected) in [
            ("2025-03-26", "2025-06-18"),
            ("2024-11-05", "2025-06-18"),
            ("1999-01-01", "2025-06-18"),
        ] {
            let initialize = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
                "params": { "protocolVersion": asked } });
            let answer: Value = post_rpc(&access, &access.conversation_key, initialize)
                .await
                .json()
                .await
                .unwrap();
            assert_eq!(answer["result"]["protocolVersion"], json!(expected));
        }
        let ping = json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" });
        let foreign = reqwest::Client::new()
            .post(&access.url)
            .bearer_auth(&access.conversation_key)
            .header("Origin", "https://example.com")
            .json(&ping)
            .send()
            .await
            .unwrap();
        assert_eq!(foreign.status(), StatusCode::FORBIDDEN);
        let local = reqwest::Client::new()
            .post(&access.url)
            .bearer_auth(&access.conversation_key)
            .header("Origin", "http://localhost:3000")
            .json(&ping)
            .send()
            .await
            .unwrap();
        assert_eq!(local.status(), StatusCode::OK);
        let delete = reqwest::Client::new().delete(&access.url).send().await;
        assert_eq!(delete.unwrap().status(), StatusCode::METHOD_NOT_ALLOWED);
    }

    /// The proof with the real `claude`: run by hand, with
    /// `cargo nextest run -p heem-server --run-ignored only real_claude`.
    #[tokio::test]
    #[ignore = "needs the claude tool, signed in, and the network"]
    async fn real_claude_lists_and_calls_a_tool() {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;

        let (server, tool) = server().await;
        let access = server
            .open_conversation("conversation-1", caller(), vec![spec("lists.first")])
            .unwrap();
        let config = json!({ "mcpServers": { "heem": {
            "type": "http",
            "url": access.url,
            "headers": { "Authorization": format!("Bearer {}", access.conversation_key) },
        } } });
        // The key goes in a private file, not in the process arguments.
        let folder = tempfile::tempdir().unwrap();
        let config_path = folder.path().join("mcp.json");
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&config_path)
            .unwrap()
            .write_all(config.to_string().as_bytes())
            .unwrap();
        let output = tokio::process::Command::new("claude")
            .args([
                "-p",
                "Call the tool lists__first once with text \"milk\", then say done.",
                "--mcp-config",
                config_path.to_str().unwrap(),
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
