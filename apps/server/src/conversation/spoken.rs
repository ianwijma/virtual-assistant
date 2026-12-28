//! The spoken turn: the voice loop sends the words it heard, and the answer comes
//! back as a stream of text pieces. The rules are those of the typed turn.

use std::panic::AssertUnwindSafe;
use std::sync::Arc;

use futures::FutureExt;
use heem_core::ports::ai::ChatRole;
use heem_core::ports::permission::Actor;
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Envelope;
use heem_protocol::ids::AssistantId;
use heem_protocol::voice::{Speaker, ToolsUsed, VoiceText};
use heem_voice::stream::AnswerOutcome;
use tokio::sync::{mpsc, oneshot};

use super::output::Output;
use super::request_notes::{SettleAtEnd, TurnNotes};
use super::store::NewEntry;
use super::turn::entry;
use super::{Conversations, PersonsWords, ReplySink, TurnOrigin, UsedTools};
use crate::identity::secrets::new_id;

/// How long a cut turn waits for a tool with an effect that is running. Shorter than the ten
/// seconds of sound the voice session keeps, as the voice loop waits with it.
const EFFECT_WAIT: std::time::Duration = std::time::Duration::from_secs(8);

/// A spoken turn that is running. Read the pieces, then call `ending.finish`.
pub struct SpokenTurn {
    /// The request's own id: what the turn shows is noted under it, and the
    /// request's timeline takes it by the same id.
    pub request_id: String,
    /// The answer's text pieces, as they come. The stream ends when the answer is
    /// complete. Dropping it cancels the turn.
    pub pieces: Stream<'static, String>,
    /// How to tell the conversation what was heard.
    pub ending: SpokenEnding,
}

/// Ends a spoken turn: saves what was heard.
pub struct SpokenEnding {
    outcome: oneshot::Sender<AnswerOutcome>,
    saved: oneshot::Receiver<()>,
    conversations: Arc<Conversations>,
    actor: Actor,
    assistant: AssistantId,
    used_tools: Arc<UsedTools>,
}

impl SpokenEnding {
    /// What the device is to be told of the tools, when something of the answer
    /// was heard and the person may be told. Ask before the conversation closes:
    /// a household device then no longer knows whose voice it was.
    pub fn tools_used(&self, outcome: &AnswerOutcome) -> Option<ToolsUsed> {
        // An answer nobody heard has no line to name the tools under.
        let was_heard = match outcome {
            AnswerOutcome::Completed { answer_text } => !answer_text.is_empty(),
            AnswerOutcome::Interrupted { heard_text } => !heard_text.is_empty(),
            AnswerOutcome::NotSpoken => false,
        };
        self.used_tools
            .message(Some(&self.assistant))
            .filter(|_| was_heard && self.conversations.may_be_told_tools(&self.actor))
    }

    /// The answer is over. The conversation keeps only what was heard, and the
    /// next turn of the same person and assistant may start when this returns.
    pub async fn finish(self, outcome: AnswerOutcome) {
        if self.outcome.send(outcome).is_ok() {
            let _ = self.saved.await;
        }
    }
}

/// Passes the assistant's words on as pieces. The rest of what a turn sends to a
/// device is not needed here.
struct PiecesSink(mpsc::UnboundedSender<String>);

impl ReplySink for PiecesSink {
    fn send(&self, envelope: Envelope) {
        if let Some(Ok(text)) = envelope.decode::<VoiceText>()
            && text.from == Speaker::Assistant
        {
            let _ = self.0.send(text.append);
        }
    }
}

impl Conversations {
    /// Run one spoken turn: `request_text` is what the person said.
    ///
    /// The same rules as [`Self::typed`]: one turn at a time for a person and
    /// assistant, the same history and tools. A failed turn yields the fixed
    /// sentence as its answer, so it is spoken. The turn keeps the conversation
    /// until [`SpokenEnding::finish`] is called or the turn is dropped.
    /// `tag_section` is the offer's text from `TagOffer::prompt_section()`, added
    /// to the instructions of this turn; empty adds nothing (decision 1430).
    pub async fn spoken(
        self: &Arc<Self>,
        from: TurnOrigin,
        assistant: AssistantId,
        request_text: String,
        tag_section: String,
    ) -> Result<SpokenTurn, PortError> {
        let (piece_sender, piece_receiver) = mpsc::unbounded_channel::<String>();
        let (outcome_sender, outcome_receiver) = oneshot::channel::<AnswerOutcome>();
        let (saved_sender, saved_receiver) = oneshot::channel::<()>();
        let request_id = new_id();
        let notes = TurnNotes::new(self.clock.clone(), from.actor.person.clone());
        self.waiting_notes.add(&request_id, notes.clone());
        let mut out = Output::new(Arc::new(PiecesSink(piece_sender.clone())));
        out.skip_final_answer = true;
        out.request_id = Some(request_id.clone());
        out.note_for_request_list(notes.clone());
        let used_tools = out.used_tools.clone();
        let ending = SpokenEnding {
            outcome: outcome_sender,
            saved: saved_receiver,
            conversations: self.clone(),
            actor: from.actor.clone(),
            assistant: assistant.clone(),
            used_tools,
        };
        let conversations = self.clone();
        tokio::spawn(async move {
            let running = SettleAtEnd(notes);
            let key = (assistant.clone(), from.actor.person.clone());
            let lock = conversations
                .locks
                .lock()
                .unwrap()
                .entry(key)
                .or_default()
                .clone();
            // The turn before it can take long. One that is cut while it waits never starts:
            // `finish` hears of that by the dropped ends.
            let _one_at_a_time = tokio::select! {
                biased;
                _ = piece_sender.closed() => return,
                guard = lock.lock_owned() => guard,
            };
            if piece_sender.is_closed() {
                return;
            }
            let words = PersonsWords {
                told_text: request_text.clone(),
                shown_text: Some(request_text),
                opened_email: None,
                conversation: None,
            };
            let effects = out.effects.clone();
            let mut conversation = None;
            let outcome = {
                let mut turn = std::pin::pin!(
                    AssertUnwindSafe(conversations.converse(
                        &from,
                        &assistant,
                        &words,
                        &tag_section,
                        &mut out,
                        &mut conversation,
                    ))
                    .catch_unwind()
                );
                tokio::select! {
                    biased;
                    outcome = &mut turn => Some(outcome),
                    // The pieces were dropped: the model turn is cancelled, but
                    // what was heard is still saved below. A tool that is sending or
                    // changing something first ends and is saved, so the next request
                    // knows of it and does not do it again.
                    _ = piece_sender.closed() => {
                        effects.cut();
                        tokio::select! {
                            biased;
                            () = effects.none_running() => None,
                            outcome = &mut turn => Some(outcome),
                            () = tokio::time::sleep(EFFECT_WAIT) => {
                                tracing::warn!("a cut turn left a tool that did not end in time");
                                None
                            }
                        }
                    }
                }
            };
            // Its timeline waits for this, and not for what was heard.
            drop(running);
            // The words of earlier steps are saved with their tool calls already.
            let saved_with_calls = out.saved_with_calls.clone();
            let (failed, reminder) = match outcome {
                Some(outcome) => {
                    let failed = !matches!(outcome, Ok(Ok(())));
                    let reminder = conversations.end_turn(
                        &from,
                        out,
                        conversation.clone(),
                        outcome,
                        "a spoken turn",
                    );
                    (failed, reminder)
                }
                None => {
                    // Nobody hears the rest, but the turn still counts for the
                    // approval reminder. Nothing is sent to the dropped pieces.
                    let _ = conversations.end_turn(
                        &from,
                        out,
                        conversation.clone(),
                        Ok(Ok(())),
                        "a dropped spoken turn",
                    );
                    (false, None)
                }
            };
            // The reminder is its own sentence, spoken after the answer.
            if let Some(sentence) = reminder {
                let _ = piece_sender.send(format!(" {sentence}"));
            }
            // The pieces end here.
            drop(piece_sender);
            // A failed turn saved its sentence already.
            let Some(conversation) = conversation.filter(|_| !failed) else {
                return;
            };
            let Ok(heard) = outcome_receiver.await else {
                return;
            };
            let heard_text = match heard {
                AnswerOutcome::Completed { answer_text } => answer_text,
                AnswerOutcome::Interrupted { heard_text } => heard_text,
                AnswerOutcome::NotSpoken => String::new(),
            };
            // The reminder is saved once, after the answer, and only when it was heard.
            let (answer_heard, reminder_heard) = match reminder {
                Some(sentence) if heard_text.ends_with(sentence) => (
                    heard_text[..heard_text.len() - sentence.len()]
                        .trim_end()
                        .to_string(),
                    Some(sentence),
                ),
                _ => (heard_text, None),
            };
            // Only the heard part that is not saved with a tool call yet.
            let answer_heard = match answer_heard.strip_prefix(saved_with_calls.as_str()) {
                Some(rest) => rest.to_string(),
                None if saved_with_calls.starts_with(answer_heard.as_str()) => String::new(),
                None => answer_heard,
            };
            if !answer_heard.is_empty() {
                let saved = conversations.store.append(
                    &conversation,
                    NewEntry {
                        was_typed: false,
                        ..entry(&from, ChatRole::Assistant, answer_heard)
                    },
                );
                if let Err(error) = saved {
                    tracing::warn!("what was heard of a spoken answer was not saved: {error}");
                }
            }
            if let Some(sentence) = reminder_heard {
                conversations.save_reminder(&conversation, &from.actor.device, sentence);
            }
            let _ = saved_sender.send(());
        });
        let pieces = boxed(futures::stream::unfold(
            piece_receiver,
            |mut receiver| async move { receiver.recv().await.map(|piece| (piece, receiver)) },
        ));
        Ok(SpokenTurn {
            request_id,
            pieces,
            ending,
        })
    }
}
