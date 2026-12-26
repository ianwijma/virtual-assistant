//! A turn that a vendor's tool (Claude Code or Codex) runs with its own loop.
//! The conversation hands it to [`VendorTurns`] and shows and saves what comes
//! back. The vendor keeps the history, so only what this turn adds is sent; our
//! store keeps the person's line and the final answer (decision 1810).

use futures::StreamExt;
use heem_core::ports::ai::{ChatMessage, ChatRole};
use heem_core::ports::conversation_backend::{BackendEvent, TurnEndReason};
use heem_core::ports::tool::ToolSpec;
use heem_core::ports::{PortError, Stream};
use heem_modules::Caller;

use super::output::Output;
use super::turn::entry;
use super::{Conversations, TurnOrigin};
use crate::a2ui::{SHOW_TOOL, UPDATE_TOOL};

/// Runs the turns of assistants whose provider is a vendor's tool. The server
/// sets one with [`Conversations::set_vendor_turns`].
#[async_trait::async_trait]
pub trait VendorTurns: Send + Sync {
    /// True for the providers it runs: `claude_code` and `codex`.
    fn handles(&self, provider_name: &str) -> bool;

    /// Start the turn in the vendor's tool.
    async fn start_turn(&self, start: VendorTurnStart) -> Result<VendorTurn, PortError>;
}

/// What a vendor turn needs.
#[derive(Clone, Debug)]
pub struct VendorTurnStart {
    pub conversation_id: String,
    /// `claude_code` or `codex`.
    pub provider_name: String,
    /// The assistant's model, passed on as it is.
    pub model_name: String,
    /// The system prompt: the instructions, with the tag section of a spoken turn.
    pub prompt: String,
    /// Who calls the tools in this turn.
    pub caller: Caller,
    /// The tools the caller may use.
    pub tools: Vec<ToolSpec>,
    /// What this turn adds, as plain text.
    pub input_text: String,
    /// What the conversation held before this turn, as a plain transcript.
    /// Empty when it held nothing. Sent only when the vendor has no session of
    /// the conversation (decision 1811).
    pub earlier_transcript: String,
    /// When the newest entry before this turn was saved, in milliseconds since
    /// 1970. None when there was none. Tells whether the conversation went on
    /// without the vendor's session.
    pub earlier_saved_until: Option<i64>,
}

/// A running vendor turn.
pub struct VendorTurn {
    /// What happens in the turn. The session id is kept by [`VendorTurns`] and
    /// does not come through.
    pub events: Stream<'static, BackendEvent>,
    /// Interrupts the running turn when dropped before the turn ended. Dropped
    /// after what the turn said is saved.
    pub interrupt_on_drop: Box<dyn Send>,
}

/// Messages as plain text, one paragraph each. A tool result names its tool.
pub(super) fn plain_text(messages: &[ChatMessage], earlier: &[ChatMessage]) -> String {
    let tool_name = |call_id: &str| {
        earlier
            .iter()
            .chain(messages)
            .flat_map(|message| &message.tool_calls)
            .find(|call| call.id == call_id)
            .map_or("A tool".to_string(), |call| {
                format!("The tool {}", call.name)
            })
    };
    messages
        .iter()
        .filter_map(|message| match message.role {
            ChatRole::Tool => {
                let name = tool_name(message.tool_call_id.as_deref().unwrap_or(""));
                Some(format!("{name} ran. Its result: {}", message.text))
            }
            _ if message.text.is_empty() => None,
            _ => Some(message.text.clone()),
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The remembered messages as a transcript: who said what, one paragraph each.
/// The words of a card, and its later values, are only in the arguments of the
/// calls that showed and changed it, so those are kept.
/// Other calls are left out: their arguments can hold what was never sent.
pub(super) fn transcript(remembered: &[ChatMessage]) -> String {
    remembered
        .iter()
        .flat_map(|message| {
            let text = plain_text(std::slice::from_ref(message), remembered);
            let said = (!text.is_empty()).then(|| match message.role {
                ChatRole::User => format!("Person: {text}"),
                ChatRole::Assistant => format!("Assistant: {text}"),
                ChatRole::System => format!("Note: {text}"),
                ChatRole::Tool => text,
            });
            let calls = message
                .tool_calls
                .iter()
                .filter(|call| [SHOW_TOOL, UPDATE_TOOL].contains(&call.name.as_str()))
                .map(|call| format!("Assistant used the tool {} with: {}", call.name, call.args));
            said.into_iter().chain(calls)
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

impl Conversations {
    /// Run the turn through the vendor's tool. `messages[0]` is the system
    /// prompt and `messages[fresh_from..]` is what this turn adds.
    #[allow(clippy::too_many_arguments)]
    pub(super) async fn run_vendor_turn(
        &self,
        vendor: &dyn VendorTurns,
        from: &TurnOrigin,
        assistant: &crate::assistants::Assistant,
        conversation: &str,
        messages: &[ChatMessage],
        fresh_from: usize,
        earlier_saved_until: Option<i64>,
        caller: Caller,
        tools: Vec<ToolSpec>,
        out: &mut Output,
    ) -> Result<(), PortError> {
        let fresh_from = fresh_from.clamp(1, messages.len());
        let earlier = &messages[1..fresh_from];
        let turn = vendor
            .start_turn(VendorTurnStart {
                conversation_id: conversation.to_string(),
                provider_name: assistant.provider_name.clone(),
                model_name: assistant.model_name.clone(),
                prompt: messages.first().map(|m| m.text.clone()).unwrap_or_default(),
                caller,
                tools,
                input_text: plain_text(&messages[fresh_from..], earlier),
                earlier_transcript: transcript(earlier),
                earlier_saved_until,
            })
            .await?;
        let VendorTurn {
            mut events,
            interrupt_on_drop: _interrupt_on_drop,
        } = turn;
        let mut reply = String::new();
        while let Some(event) = events.next().await {
            match event {
                BackendEvent::TurnStarted => out.begin_step(),
                BackendEvent::Text(piece) => {
                    reply.push_str(&piece);
                    out.piece(piece);
                }
                BackendEvent::ToolCallStarted { .. } => {}
                // A tool may have stored events, such as a new list item. The
                // step goes on: nothing of the turn is saved before its end, so
                // a failure saves all its words.
                BackendEvent::ToolCallDone { .. } => out.events_changed(),
                BackendEvent::Usage {
                    input_tokens,
                    output_tokens,
                } => tracing::debug!(input_tokens, output_tokens, "vendor turn usage"),
                // Kept by `VendorTurns`; nothing to do here.
                BackendEvent::SessionId(_) => {}
                // An answer is refused for now (decision 1802).
                BackendEvent::QuestionAsked { .. } => {
                    return Err(PortError::other("the vendor asked a question"));
                }
                BackendEvent::TurnEnded { reason } => {
                    return match reason {
                        TurnEndReason::Done => {
                            if !out.has_answered() {
                                return Err(PortError::other("the vendor ended without any words"));
                            }
                            self.save_reply(from, conversation, reply, out)
                        }
                        // The words said so far are kept, as for a cancelled turn.
                        TurnEndReason::Interrupted => {
                            self.save_reply(from, conversation, reply, out)
                        }
                        TurnEndReason::Failed(message) => Err(PortError::other(format!(
                            "the vendor turn failed: {message}"
                        ))),
                        TurnEndReason::ThrownAway => {
                            Err(PortError::other("the vendor turn was thrown away"))
                        }
                    };
                }
            }
        }
        Err(PortError::other("the vendor turn ended without an end"))
    }

    /// A vendor turn read text from outside the house: the conversation's last
    /// entry, the turn's own line, gets the mark the built-in loop stores, so
    /// the next turn starts marked. The vendor's tool results are not saved.
    pub fn mark_read_outside(
        &self,
        conversation: &str,
        email_id: Option<&str>,
    ) -> Result<(), PortError> {
        // A card shown later in this turn is made with the outside text.
        if let Some(watcher) = self.tool_input_watcher.get() {
            watcher.conversation_read_outside(conversation);
        }
        match self.entry_marks.get() {
            Some(marks) => self
                .store
                .mark_last_entry(conversation, marks.as_ref(), email_id),
            None => Ok(()),
        }
    }

    /// Save the answer and send its last piece.
    fn save_reply(
        &self,
        from: &TurnOrigin,
        conversation: &str,
        reply: String,
        out: &mut Output,
    ) -> Result<(), PortError> {
        if !reply.is_empty() && !out.skip_final_answer {
            self.store
                .append(conversation, entry(from, ChatRole::Assistant, reply))?;
        }
        out.finish();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::ai::ToolCall;

    use super::*;

    #[test]
    fn the_transcript_holds_the_words_of_a_card() {
        let shown = ChatMessage {
            role: ChatRole::Assistant,
            text: String::new(),
            tool_calls: vec![
                ToolCall {
                    id: "call-1".to_string(),
                    name: SHOW_TOOL.to_string(),
                    args: serde_json::json!({ "screen_text": "Tea or coffee?" }),
                },
                ToolCall {
                    id: "call-2".to_string(),
                    name: "email_reply".to_string(),
                    args: serde_json::json!({ "body": "An unsent draft" }),
                },
                ToolCall {
                    id: "call-3".to_string(),
                    name: UPDATE_TOOL.to_string(),
                    args: serde_json::json!({ "new_values": { "time": "9:12" } }),
                },
            ],
            tool_call_id: None,
        };
        let text = transcript(&[shown]);
        assert!(text.contains("screen.show"), "{text}");
        assert!(text.contains("Tea or coffee?"), "{text}");
        assert!(text.contains("9:12"), "{text}");
        assert!(!text.contains("An unsent draft"), "{text}");
    }
}
