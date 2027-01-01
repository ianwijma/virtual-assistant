use std::sync::Arc;

use futures::StreamExt;
use heem_protocol::health::{Ping, Pong};
use heem_protocol::ids::{ChangeId, Credential, DeviceId, LogId, PersonId, Seq, Version};
use heem_protocol::session::{Capabilities, CapabilitiesChanged, Hello, PROTOCOL_VERSION, Welcome};
use heem_protocol::signin::{
    AskToJoin, CodeSent, DeviceKind, Granted, Refused, RefusedReason, Register, SignInCode,
    SignInEmail, WaitingForApproval,
};
use heem_protocol::sync::{
    Accepted, Events, Follow, Followed, Push, PushResult, ReadTo, RefusedChange,
};
use heem_protocol::voice::{DeviceState, Speaker, Typed, VoiceState, VoiceText};
use heem_protocol::{Envelope, Message, MessageId, MessageIds};
use serde_json::json;

use super::{FakeClock, FakeLists, FakePermissionCheck, ListTool, MemoryEventLog, ServerEnd};
use crate::ports::PortError;
use crate::ports::ai::{
    AiEvent, AiProvider, AiRequest, ChatMessage, ChatRole, StopReason, ToolCall,
};
use crate::ports::event_log::{Appended, EventLog, NewEvent};
use crate::ports::network::Frame;
use crate::ports::permission::{Action, Actor, Decision, Owner, PermissionCheck, Role};
use crate::ports::tool::{Tool, ToolContext};

/// The code the fake server accepts.
const CODE: &str = "123456";

/// How many events are sent in one `sync.events` message.
const PAGE: u32 = 100;

fn other(error: impl std::fmt::Display) -> PortError {
    PortError::other(error.to_string())
}

fn body<M: Message>(envelope: &Envelope) -> Result<M, PortError> {
    serde_json::from_value(envelope.body.clone()).map_err(other)
}

/// A small scripted server for the reference conversation.
///
/// It answers the envelopes of one device. It uses [`MemoryEventLog`],
/// [`FakePermissionCheck`], [`ScriptedAiProvider`](super::ScriptedAiProvider),
/// [`FakeLists`] and the [`ListTool`]. It runs the tool loop itself: it asks the
/// model, checks the permission, runs the tool, feeds the result back and asks again.
///
/// It never waits and has no tasks. Call [`FakeServer::handle_pending`] to let it
/// answer everything the device has sent so far.
pub struct FakeServer {
    log: Arc<MemoryEventLog>,
    permission: Arc<FakePermissionCheck>,
    ai: Arc<super::ScriptedAiProvider>,
    lists: Arc<FakeLists>,
    list_tool: Arc<ListTool>,
    end: Option<ServerEnd>,
    ids: MessageIds,
    code_accepted: bool,
    session: Option<(DeviceId, PersonId)>,
    capabilities: Capabilities,
    /// The logs the device follows, and how far events were sent in each.
    followed: Vec<(LogId, Seq)>,
}

impl FakeServer {
    /// A server with the shopping list, whose creation is the first event of the household log.
    pub async fn new(clock: Arc<FakeClock>) -> Result<Self, PortError> {
        let log = Arc::new(MemoryEventLog::new(clock.clone()));
        let lists = Arc::new(FakeLists::new(log.clone(), clock));
        log.append(
            &LogId::Household,
            NewEvent {
                change: None,
                kind: "list.created".to_string(),
                record_key: Some("list:list-shopping".to_string()),
                based_on: None,
                creates_record: true,
                by: None,
                data: json!({ "list": "list-shopping", "name": "Shopping" }),
            },
        )
        .await?;
        let ai = Arc::new(super::ScriptedAiProvider::new(vec![
            vec![
                AiEvent::ToolCall(ToolCall {
                    id: "call-1".to_string(),
                    name: "lists.add_item".to_string(),
                    args: json!({ "list": "shopping", "text": "eggs" }),
                }),
                AiEvent::Done {
                    stop: StopReason::ToolCalls,
                },
            ],
            vec![
                AiEvent::Text("I've added".to_string()),
                AiEvent::Text(" eggs to".to_string()),
                AiEvent::Text(" Shopping.".to_string()),
                AiEvent::Done {
                    stop: StopReason::Finished,
                },
            ],
        ]));
        Ok(Self {
            list_tool: Arc::new(ListTool::new(lists.clone())),
            log,
            permission: Arc::new(FakePermissionCheck::by_role()),
            ai,
            lists,
            end: None,
            ids: MessageIds::new(),
            code_accepted: false,
            session: None,
            capabilities: Capabilities::default(),
            followed: Vec::new(),
        })
    }

    /// Take over a new connection. Message ids and follow positions start again.
    pub fn attach(&mut self, end: ServerEnd) {
        self.end = Some(end);
        self.ids = MessageIds::new();
        self.session = None;
        self.code_accepted = false;
        self.followed.clear();
    }

    /// The event logs.
    pub fn log(&self) -> &Arc<MemoryEventLog> {
        &self.log
    }

    /// The permission check, with the checks it made.
    pub fn permission(&self) -> &Arc<FakePermissionCheck> {
        &self.permission
    }

    /// The scripted model, with the requests it got.
    pub fn ai(&self) -> &Arc<super::ScriptedAiProvider> {
        &self.ai
    }

    /// The lists.
    pub fn lists(&self) -> &Arc<FakeLists> {
        &self.lists
    }

    /// The list tool, with the calls it got.
    pub fn list_tool(&self) -> &Arc<ListTool> {
        &self.list_tool
    }

    /// Answer every message the device has sent so far.
    pub async fn handle_pending(&mut self) -> Result<(), PortError> {
        while let Some(frame) = self.end.as_mut().and_then(|end| end.try_recv()) {
            let Frame::Text(text) = frame else { continue };
            let envelope = Envelope::from_json(&text).map_err(other)?;
            self.handle(envelope).await?;
        }
        Ok(())
    }

    fn send<M: Message>(&mut self, message: &M, re: Option<MessageId>) -> Result<(), PortError> {
        let id = self.ids.next();
        let envelope = match re {
            Some(re) => Envelope::reply(id, re, message),
            None => Envelope::new(id, message),
        }
        .map_err(other)?;
        let text = envelope.to_json().map_err(other)?;
        let end = self
            .end
            .as_ref()
            .ok_or_else(|| PortError::unavailable("no connection"))?;
        end.send(Frame::Text(text))
    }

    async fn handle(&mut self, envelope: Envelope) -> Result<(), PortError> {
        let id = envelope.id;
        match envelope.kind.as_str() {
            Hello::TYPE => self.on_hello(id, body(&envelope)?),
            SignInEmail::TYPE => self.send(&CodeSent {}, Some(id)),
            SignInCode::TYPE => {
                let code: SignInCode = body(&envelope)?;
                self.code_accepted = code.code == CODE;
                if self.code_accepted {
                    Ok(())
                } else {
                    self.send(
                        &Refused {
                            reason: RefusedReason::Wrong,
                        },
                        Some(id),
                    )
                }
            }
            AskToJoin::TYPE => self.send(
                &WaitingForApproval {
                    waiting_token: "token".into(),
                    match_number: 42,
                },
                Some(id),
            ),
            Register::TYPE => self.on_register(id, body(&envelope)?),
            CapabilitiesChanged::TYPE => {
                let changed: CapabilitiesChanged = body(&envelope)?;
                self.capabilities = changed.capabilities;
                Ok(())
            }
            Follow::TYPE => self.on_follow(id, body(&envelope)?).await,
            ReadTo::TYPE => Ok(()),
            Push::TYPE => self.on_push(id, body(&envelope)?).await,
            Typed::TYPE => self.on_typed(body(&envelope)?).await,
            Ping::TYPE => self.send(&Pong {}, Some(id)),
            _ => Ok(()),
        }
    }

    fn identify(&mut self) {
        let device = DeviceId("device-1".to_string());
        let person = PersonId("person-1".to_string());
        self.log.register_device(device.clone(), person.clone());
        self.session = Some((device, person));
    }

    fn on_hello(&mut self, id: MessageId, hello: Hello) -> Result<(), PortError> {
        self.capabilities = hello.capabilities;
        let known = hello.credential == Some(Credential("credential-1".to_string()));
        if known {
            self.identify();
        }
        let (device, person) = match &self.session {
            Some((device, person)) => (Some(device.clone()), Some(person.clone())),
            None => (None, None),
        };
        self.send(
            &Welcome {
                version: PROTOCOL_VERSION,
                server_version: "0.1.0".to_string(),
                household_name: "Home".to_string(),
                device,
                role: person.as_ref().map(|_| heem_protocol::people::Role::Member),
                person,
            },
            Some(id),
        )
    }

    fn on_register(&mut self, id: MessageId, register: Register) -> Result<(), PortError> {
        self.capabilities = register.capabilities;
        if register.kind == DeviceKind::Personal && self.code_accepted {
            self.code_accepted = false;
            self.identify();
            self.send(
                &Granted {
                    credential: Credential("credential-1".to_string()),
                    device: DeviceId("device-1".to_string()),
                    person: Some(PersonId("person-1".to_string())),
                    role: Some(heem_protocol::people::Role::Member),
                },
                Some(id),
            )
        } else {
            // Nobody approves a request here, so no household device gets in.
            let reason = match register.kind {
                DeviceKind::Personal => RefusedReason::Wrong,
                DeviceKind::Household => RefusedReason::NotApproved,
            };
            self.send(&Refused { reason }, Some(id))
        }
    }

    /// Send the events the device has not got yet, log by log.
    async fn flush_events(&mut self) -> Result<(), PortError> {
        let Some((device, _)) = self.session.clone() else {
            return Ok(());
        };
        for index in 0..self.followed.len() {
            // Send the backlog in pages, until a page is not full.
            loop {
                let (log, after) = self.followed[index].clone();
                let events = self.log.read(&device, &log, after, PAGE).await?;
                let Some(last) = events.last() else { break };
                self.followed[index].1 = last.seq;
                let full = events.len() == PAGE as usize;
                self.send(&Events { log, events }, None)?;
                if !full {
                    break;
                }
            }
        }
        Ok(())
    }

    async fn on_follow(&mut self, id: MessageId, follow: Follow) -> Result<(), PortError> {
        let Some((device, _)) = self.session.clone() else {
            return Ok(());
        };
        let allowed = self.log.logs_for(&device).await?;
        // The server decides which logs are followed. A log with no position starts at 0.
        self.followed = allowed
            .into_iter()
            .map(|log| {
                let after = follow
                    .from
                    .iter()
                    .find(|position| position.log == log)
                    .map_or(Seq(0), |position| position.after);
                (log, after)
            })
            .collect();
        self.flush_events().await?;
        self.send(&Followed {}, Some(id))
    }

    async fn on_push(&mut self, id: MessageId, push: Push) -> Result<(), PortError> {
        let Some((device, person)) = self.session.clone() else {
            return Ok(());
        };
        let by = Some(person);
        let allowed = self.log.logs_for(&device).await?;
        let mut result = PushResult {
            accepted: Vec::new(),
            refused: Vec::new(),
        };
        for change in push.changes {
            if !allowed.contains(&change.log) {
                result.refused.push(RefusedChange {
                    change: change.change,
                    current: serde_json::Value::Null,
                    version: Version(0),
                    reason: None,
                });
                continue;
            }
            let appended = self
                .log
                .append(
                    &change.log,
                    NewEvent {
                        change: Some(change.change.clone()),
                        kind: change.kind,
                        record_key: change.record_key,
                        based_on: change.based_on,
                        creates_record: change.creates_record,
                        by: by.clone(),
                        data: change.data,
                    },
                )
                .await?;
            accept_or_refuse(&mut result, change.change, appended);
        }
        self.send(&result, Some(id))?;
        self.flush_events().await
    }

    async fn on_typed(&mut self, typed: Typed) -> Result<(), PortError> {
        let Some((device, person)) = self.session.clone() else {
            return Ok(());
        };
        let ctx = ToolContext {
            actor: Actor {
                device,
                person: Some(person),
                role: Some(Role::Member),
            },
            assistant: typed.assistant.clone(),
            capabilities: self.capabilities.clone(),
        };
        self.send(
            &VoiceText {
                line: 1,
                from: Speaker::Typed,
                append: typed.text.clone(),
                done: true,
                assistant: None,
            },
            None,
        )?;
        self.send_state(DeviceState::Thinking)?;
        self.converse(&ctx, typed.text).await?;
        self.send_state(DeviceState::Idle)
    }

    fn send_state(&mut self, state: DeviceState) -> Result<(), PortError> {
        self.send(
            &VoiceState {
                state,
                muted: false,
                notification_arrived: false,
            },
            None,
        )
    }

    /// The tool loop: ask the model, run its tool calls, feed the results back, ask again.
    async fn converse(&mut self, ctx: &ToolContext, text: String) -> Result<(), PortError> {
        let tools = [self.list_tool.clone() as Arc<dyn Tool>];
        let specs = tools.iter().map(|tool| tool.spec()).collect::<Vec<_>>();
        let system = format!(
            "You are a test assistant. Device capabilities: {}",
            serde_json::to_string(&self.capabilities).map_err(other)?
        );
        let mut messages = vec![chat(ChatRole::System, &system), chat(ChatRole::User, &text)];
        let mut speaking = false;
        // One piece is held back, so the last piece can say `done`.
        let mut held: Option<String> = None;
        for _ in 0..5 {
            let mut stream = self
                .ai
                .stream(AiRequest {
                    model: "fake-model".to_string(),
                    messages: messages.clone(),
                    tools: specs.clone(),
                })
                .await?;
            let mut reply = String::new();
            let mut calls = Vec::new();
            while let Some(event) = stream.next().await {
                match event {
                    AiEvent::Text(piece) => {
                        if !speaking {
                            speaking = true;
                            self.send_state(DeviceState::Speaking)?;
                        }
                        reply.push_str(&piece);
                        if let Some(before) = held.replace(piece) {
                            self.send_piece(before, false)?;
                        }
                    }
                    AiEvent::ToolCall(call) => calls.push(call),
                    AiEvent::ToolCallPiece { .. } => {}
                    AiEvent::Done { .. } => break,
                }
            }
            if calls.is_empty() {
                break;
            }
            messages.push(ChatMessage {
                role: ChatRole::Assistant,
                text: reply,
                tool_calls: calls.clone(),
                tool_call_id: None,
            });
            for call in calls {
                let result = self.run_tool(&tools, ctx, &call).await;
                self.flush_events().await?;
                messages.push(ChatMessage {
                    role: ChatRole::Tool,
                    text: result.to_string(),
                    tool_calls: Vec::new(),
                    tool_call_id: Some(call.id),
                });
            }
        }
        if let Some(last) = held.take() {
            self.send_piece(last, true)?;
        }
        Ok(())
    }

    fn send_piece(&mut self, append: String, done: bool) -> Result<(), PortError> {
        self.send(
            &VoiceText {
                line: 2,
                from: Speaker::Assistant,
                append,
                done,
                assistant: None,
            },
            None,
        )
    }

    /// Check the permission, then run the tool. Failures become a result the model can read.
    async fn run_tool(
        &self,
        tools: &[Arc<dyn Tool>],
        ctx: &ToolContext,
        call: &ToolCall,
    ) -> serde_json::Value {
        let Some(tool) = tools.iter().find(|tool| tool.spec().name == call.name) else {
            return json!({ "error": format!("there is no tool {}", call.name) });
        };
        let spec = tool.spec();
        let action = Action {
            area: spec.module,
            verb: spec.risk,
            owner: Owner::Household,
        };
        match self.permission.check(&ctx.actor, &action).await {
            Decision::Deny { reason } => json!({ "error": reason }),
            Decision::Allow => match tool.call(ctx, call.args.clone()).await {
                Ok(value) => value,
                Err(error) => json!({ "error": error.message }),
            },
        }
    }
}

fn chat(role: ChatRole, text: &str) -> ChatMessage {
    ChatMessage {
        role,
        text: text.to_string(),
        tool_calls: Vec::new(),
        tool_call_id: None,
    }
}

fn accept_or_refuse(result: &mut PushResult, change: ChangeId, appended: Appended) {
    match appended {
        Appended::Stored(seq) | Appended::Duplicate(seq) => {
            result.accepted.push(Accepted { change, seq });
        }
        Appended::Refused { current, version } => result.refused.push(RefusedChange {
            change,
            current: current.unwrap_or(serde_json::Value::Null),
            version,
            reason: None,
        }),
    }
}
