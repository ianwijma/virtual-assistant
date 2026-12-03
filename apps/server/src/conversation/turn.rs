//! One typed turn: the model loop, the tool calls and the saving.

use std::sync::Arc;

use std::panic::AssertUnwindSafe;

use futures::{FutureExt, StreamExt};
use heem_core::ports::PortError;
use heem_core::ports::ai::{AiEvent, AiRequest, ChatMessage, ChatRole, StopReason, ToolCall};
use heem_core::ports::permission::Role;
use heem_modules::{Caller, ToolOutcome};
use heem_protocol::voice::{DeviceState, Typed};
use tokio::task::JoinHandle;

use super::output::Output;
use super::store::NewEntry;
use super::{
    CONVERSATION_MEMORY, Conversations, FAILED_SENTENCE, GUESTS_REFUSED_SENTENCE,
    NOT_SHARED_SENTENCE, ReplySink, STEP_LIMIT, TurnOrigin,
};
use crate::assistants::Assistant;

// The instructions text is a stand-in until the harness package writes the real
// one (decisions 1017 and 1021). The fixed sentences are decisions 1015 and 1022.
/// The start of the system prompt. It is the same every turn, so the model's
/// provider can cache it. What differs comes after it.
fn system_prompt(assistant: &Assistant, from: &TurnOrigin) -> Result<String, PortError> {
    let capabilities = serde_json::to_string(&from.capabilities)
        .map_err(|error| PortError::other(format!("capabilities: {error}")))?;
    let personality = assistant
        .personality
        .as_ref()
        .map(|text| format!(" {text}"))
        .unwrap_or_default();
    Ok(format!(
        "You are {}, a home assistant. Answer briefly.{personality} Device capabilities: {capabilities}",
        assistant.name
    ))
}

fn chat(role: ChatRole, text: &str) -> ChatMessage {
    ChatMessage {
        role,
        text: text.to_string(),
        tool_calls: Vec::new(),
        tool_call_id: None,
    }
}

/// A tool call that runs while the model is still talking.
struct RunningCall {
    call: ToolCall,
    outcome: JoinHandle<ToolOutcome>,
}

impl Conversations {
    /// Run the turn. A failure is logged and the device is told with a fixed sentence.
    pub(super) async fn run_turn(
        &self,
        from: &TurnOrigin,
        typed: &Typed,
        sink: Arc<dyn ReplySink>,
    ) {
        let mut out = Output::new(sink);
        // Set once the typed entry is saved, so a failed turn can be saved whole.
        let mut conversation = None;
        // A panic must not leave the device thinking or speaking: it ends in idle.
        let outcome = AssertUnwindSafe(self.converse(from, typed, &mut out, &mut conversation))
            .catch_unwind()
            .await;
        let failed = match outcome {
            Ok(Ok(())) => false,
            Ok(Err(error)) => {
                tracing::warn!("a typed turn failed: {error}");
                true
            }
            Err(_) => {
                tracing::warn!("a typed turn panicked");
                true
            }
        };
        if failed {
            let shown = out.fail(FAILED_SENTENCE);
            if let Some(conversation) = conversation {
                self.save_said(from, &conversation, &shown);
            }
        }
        out.state(DeviceState::Idle);
    }

    /// Save a fixed sentence as the assistant's entry of the turn, so the next
    /// request alternates between the person and the assistant.
    fn save_said(&self, from: &TurnOrigin, conversation: &str, sentence: &str) {
        let saved = self.store.append(
            conversation,
            NewEntry {
                role: ChatRole::Assistant,
                text: sentence.to_string(),
                tool_calls: Vec::new(),
                tool_call_id: None,
                device: from.actor.device.clone(),
                was_typed: true,
            },
        );
        if let Err(error) = saved {
            tracing::warn!("the answer of a failed turn was not saved: {error}");
        }
    }

    /// The turn itself. `saved_in` is set to the conversation once the typed entry is saved.
    async fn converse(
        &self,
        from: &TurnOrigin,
        typed: &Typed,
        out: &mut Output,
        saved_in: &mut Option<String>,
    ) -> Result<(), PortError> {
        let Some(assistant) = self.assistants.get(&typed.assistant)? else {
            out.typed_line(1, &typed.text);
            return Err(PortError::not_found("the assistant does not exist"));
        };
        if !assistant.devices.contains(&from.actor.device) {
            out.typed_line(1, &typed.text);
            return Err(PortError::refused("the assistant is not on this device"));
        }
        // A guest is served by a household assistant that serves guests, or by a
        // person's own assistant only when it serves guests and its owner is an
        // admin right now (decision 1023).
        let guest_refused = from.actor.person.is_none()
            && (!assistant.serves_guests
                || match &assistant.owner {
                    Some(owner) => self.person_roles.role_of(owner)? != Some(Role::Admin),
                    None => false,
                });
        if guest_refused {
            out.typed_line(1, &typed.text);
            out.refuse(GUESTS_REFUSED_SENTENCE);
            return Ok(());
        }
        // A person's own assistant answers only its person, unless it is shared.
        if let (Some(owner), Some(person)) = (&assistant.owner, &from.actor.person)
            && owner != person
            && !assistant.shared_with_household
        {
            out.typed_line(1, &typed.text);
            out.refuse(NOT_SHARED_SENTENCE);
            return Ok(());
        }

        // The conversation to continue, and the line numbers that follow from it.
        let conversation = self.store.continue_or_start(
            &assistant.id,
            from.actor.person.as_ref(),
            CONVERSATION_MEMORY,
        )?;
        let line = self.store.turns(&conversation)? * 2 + 1;
        out.typed_line(line, &typed.text);
        out.state(DeviceState::Thinking);

        let remembered = self.store.messages(&conversation)?;
        let entry = |role, text: String| NewEntry {
            role,
            text,
            tool_calls: Vec::new(),
            tool_call_id: None,
            device: from.actor.device.clone(),
            was_typed: true,
        };
        self.store
            .append(&conversation, entry(ChatRole::User, typed.text.clone()))?;
        *saved_in = Some(conversation.clone());

        let provider = self
            .providers
            .get(&assistant.provider_name)
            .ok_or_else(|| {
                PortError::unavailable(format!(
                    "no AI provider is set up for {}",
                    assistant.provider_name
                ))
            })?;
        let caller = Caller {
            actor: from.actor.clone(),
            assistant: assistant.id.clone(),
            assistant_modules: assistant.modules.clone(),
            guest_assistant: assistant.serves_guests,
            capabilities: from.capabilities.clone(),
        };
        let tools = self.gateway.tools_for(&caller).await;
        let mut messages = vec![chat(ChatRole::System, &system_prompt(&assistant, from)?)];
        messages.extend(remembered);
        messages.push(chat(ChatRole::User, &typed.text));

        for step in 1..=STEP_LIMIT {
            // The last request gets no tools, so the model must answer in words.
            let last = step == STEP_LIMIT;
            out.begin_step();
            let mut stream = provider
                .stream(AiRequest {
                    model: assistant.model_name.clone(),
                    messages: messages.clone(),
                    tools: if last { Vec::new() } else { tools.clone() },
                })
                .await?;
            let mut reply = String::new();
            let mut running: Vec<RunningCall> = Vec::new();
            let mut stop = None;
            while let Some(event) = stream.next().await {
                match event {
                    AiEvent::Text(piece) => {
                        reply.push_str(&piece);
                        out.piece(piece);
                    }
                    // A tool starts as soon as its call arrives.
                    AiEvent::ToolCall(call) if !last => {
                        let gateway = self.gateway.clone();
                        let caller = caller.clone();
                        let to_run = call.clone();
                        running.push(RunningCall {
                            call,
                            outcome: tokio::spawn(
                                async move { gateway.call(&caller, &to_run).await },
                            ),
                        });
                    }
                    AiEvent::ToolCall(_) => {}
                    AiEvent::Done { stop: reason } => {
                        stop = Some(reason);
                        break;
                    }
                }
            }
            match stop {
                None => {
                    wait_for(running, out).await;
                    return Err(PortError::other("the model stream ended without a Done"));
                }
                Some(StopReason::Error(message)) => {
                    wait_for(running, out).await;
                    return Err(PortError::other(format!("the model failed: {message}")));
                }
                Some(_) => {}
            }

            if running.is_empty() {
                // A turn that ends without any words has failed.
                if !out.has_said() {
                    return Err(PortError::other("the model ended without any words"));
                }
                if !reply.is_empty() {
                    self.store
                        .append(&conversation, entry(ChatRole::Assistant, reply))?;
                }
                out.finish();
                return Ok(());
            }

            // Every call gets exactly one result.
            let calls: Vec<ToolCall> = running.iter().map(|r| r.call.clone()).collect();
            messages.push(ChatMessage {
                role: ChatRole::Assistant,
                text: reply.clone(),
                tool_calls: calls.clone(),
                tool_call_id: None,
            });
            // Saved together once every result is in, so a failure in between
            // never leaves calls without results.
            let mut entries = vec![NewEntry {
                tool_calls: calls,
                ..entry(ChatRole::Assistant, reply)
            }];
            for running_call in running {
                let outcome =
                    running_call
                        .outcome
                        .await
                        .unwrap_or_else(|error| ToolOutcome::Failed {
                            reason: format!("the tool did not finish: {error}"),
                        });
                let result = outcome.for_model().to_string();
                messages.push(ChatMessage {
                    role: ChatRole::Tool,
                    text: result.clone(),
                    tool_calls: Vec::new(),
                    tool_call_id: Some(running_call.call.id.clone()),
                });
                entries.push(NewEntry {
                    tool_call_id: Some(running_call.call.id),
                    ..entry(ChatRole::Tool, result)
                });
            }
            self.store.append_all(&conversation, entries)?;
            // A tool may have stored events, such as a new list item.
            out.events_changed();
        }
        // Not reached: the last request has no tools, so it ends the turn above.
        out.finish();
        Ok(())
    }
}

/// Let the started tool calls end, so none is left running in the background.
/// When any ran, devices are told that stored events may have changed.
async fn wait_for(running: Vec<RunningCall>, out: &Output) {
    let any = !running.is_empty();
    for call in running {
        let _ = call.outcome.await;
    }
    if any {
        out.events_changed();
    }
}
