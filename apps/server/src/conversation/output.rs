//! What a turn sends to the device, in the order the reference conversation has.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use heem_core::character::{
    OfferedTag, ReplyTag, StrippedPiece, SystemTag, TagLogContext, TagOffer, TagStripper,
};
use heem_core::ports::ai::ToolCall;
use heem_modules::ToolOutcome;
use heem_protocol::character::{TagEvent, TagMoment};
use heem_protocol::conversations::ConversationEntered;
use heem_protocol::ids::{AssistantId, ConversationId};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::voice::{Closed, DeviceState, Speaker, ToolsUsed, VoiceState, VoiceText};
use heem_protocol::{Envelope, Message, MessageId};

use super::ReplySink;
use super::request_notes::TurnNotes;
use super::turn::not_started_after_cut;
use super::used_tools::{TimedOutTools, UsedTools};

/// The sending side of one turn. It numbers the assistant's line, holds one piece
/// of text back so that the last piece can say `done`, and tracks the state.
pub(super) struct Output {
    sink: Arc<dyn ReplySink>,
    /// The assistant the turn is with, told with every line of it.
    assistant: Option<AssistantId>,
    /// The line the assistant's words go on.
    assistant_line: u32,
    speaking: bool,
    /// The newest piece, not sent yet.
    held: Option<String>,
    /// All the words sent on the assistant's line so far.
    said: String,
    /// The words of the current step only. Earlier steps are saved already.
    step_said: String,
    /// The turn asked an approval or a question.
    pub(super) asked_approval: bool,
    /// The turn's last answer is not saved by the turn: the caller saves what was heard.
    pub(super) skip_final_answer: bool,
    /// The id of the voice request the turn answers, which its timeline gets.
    pub(super) request_id: Option<String>,
    /// The person did not speak, and the answer is read aloud once it is complete.
    pub(super) is_read_aloud: bool,
    /// The words of earlier steps, saved already with their tool calls.
    pub(super) saved_with_calls: String,
    /// The tools the turn used so far.
    pub(super) used_tools: Arc<UsedTools>,
    /// What the turn leaves for the request list, for a turn that is in it.
    notes: Option<Arc<TurnNotes>>,
    /// The calls with an effect that are not saved yet.
    pub(super) effects: Arc<RunningEffects>,
    /// The tools that ran out of time in this turn.
    pub(super) timed_out: Arc<TimedOutTools>,
    /// Cuts the reply tags out of the words, for a typed turn.
    tagging: Option<Tagging>,
}

/// The calls of a turn that have an effect, such as sending an email, from their start until
/// the history has them. The next request must know what was done, or it is done twice: a
/// turn that ends early, for whatever reason, writes down what is left here.
#[derive(Default)]
pub(super) struct RunningEffects {
    calls: Mutex<Vec<(ToolCall, Arc<EffectProgress>)>>,
    ended: tokio::sync::Notify,
    cut: AtomicBool,
}

/// How far a call with an effect has come.
#[derive(Default)]
struct EffectProgress {
    /// The checks are passed and the tool itself runs: from here on it can have happened.
    started: AtomicBool,
    outcome: OnceLock<ToolOutcome>,
}

impl EffectProgress {
    /// What to write down of it when the turn ends now.
    fn outcome_now(&self) -> ToolOutcome {
        match self.outcome.get() {
            Some(outcome) => outcome.clone(),
            None if self.started.load(Ordering::SeqCst) => ToolOutcome::Failed {
                reason: "cut off before it ended: it may have happened. \
                         Check before doing it again"
                    .to_string(),
            },
            None => not_started_after_cut(),
        }
    }
}

impl RunningEffects {
    /// The turn is cut: what runs may end, and nothing with an effect starts any more.
    pub(super) fn cut(&self) {
        self.cut.store(true, Ordering::SeqCst);
    }

    /// Whether the turn is cut.
    pub(super) fn is_cut(&self) -> bool {
        self.cut.load(Ordering::SeqCst)
    }

    /// A call with an effect is handed to its task, which says when the tool starts and how
    /// it ended.
    pub(super) fn begin(self: &Arc<Self>, call: &ToolCall) -> RunningEffect {
        let progress = Arc::new(EffectProgress::default());
        self.calls
            .lock()
            .unwrap()
            .push((call.clone(), progress.clone()));
        RunningEffect {
            effects: self.clone(),
            progress,
        }
    }

    /// Ready once every call has ended.
    pub(super) async fn none_running(&self) {
        loop {
            let running = {
                let calls = self.calls.lock().unwrap();
                calls.iter().any(|(_, it)| it.outcome.get().is_none())
            };
            if !running {
                return;
            }
            // The permit is kept when a call ends before this waits.
            self.ended.notified().await;
        }
    }

    /// The history has all of them.
    pub(super) fn saved(&self) {
        self.calls.lock().unwrap().clear();
    }

    /// The calls the history does not have, with how they ended. One that was still running
    /// may have done its work. One that waits for an approval did nothing.
    pub(super) fn take_unsaved(&self) -> Vec<(ToolCall, ToolOutcome)> {
        let calls = std::mem::take(&mut *self.calls.lock().unwrap());
        calls
            .into_iter()
            .map(|(call, progress)| (call, progress.outcome_now()))
            .filter(|(_, outcome)| !matches!(outcome, ToolOutcome::NeedsApproval { .. }))
            .collect()
    }
}

/// A running call with an effect. Dropped without an outcome, it was cut off.
pub(super) struct RunningEffect {
    effects: Arc<RunningEffects>,
    progress: Arc<EffectProgress>,
}

impl RunningEffect {
    /// The tool itself runs now.
    pub(super) fn started(&self) {
        self.progress.started.store(true, Ordering::SeqCst);
    }

    /// The call ended like this.
    pub(super) fn ended(self, outcome: &ToolOutcome) {
        let _ = self.progress.outcome.set(outcome.clone());
    }
}

impl Drop for RunningEffect {
    fn drop(&mut self) {
        let _ = self.progress.outcome.set(self.progress.outcome_now());
        self.effects.ended.notify_one();
    }
}

/// The reply tags of a typed turn: cut out of the text, sent when the message is complete.
struct Tagging {
    offer: TagOffer,
    /// Who answers, for the log.
    context: TagLogContext,
    stripper: TagStripper,
    /// The good tags, held until the answer is complete.
    kept: Vec<KeptTag>,
    /// The reply text so far, tags removed: where a tag stood is counted in it.
    text: String,
    /// A good `[[end]]` was in the reply.
    ended: bool,
}

/// A good tag, and where it stood in the tag-stripped reply text.
struct KeptTag {
    tag: ReplyTag,
    /// `[[listen]]` and `[[end]]` take effect after the answer, wherever they stood.
    after_answer: bool,
    /// Byte offset in the stripped text.
    offset: usize,
    /// Already sent in its place, while the words streamed.
    sent: bool,
}

impl KeptTag {
    /// An in-text tag not sent yet.
    fn waits(&self) -> bool {
        !self.after_answer && !self.sent
    }
}

impl Tagging {
    /// Whether an in-text tag still waits for words after it.
    fn has_waiting(&self) -> bool {
        self.kept.iter().any(KeptTag::waits)
    }

    /// When the tag fires: at its place in the text, or after the answer.
    fn moment_of(&self, kept: &KeptTag) -> TagMoment {
        if kept.after_answer || kept.offset >= self.text.trim_end().len() {
            return TagMoment::AfterAnswer;
        }
        let chars = self.text[..kept.offset].chars().count();
        TagMoment::AtTextOffset {
            text_offset_chars: u32::try_from(chars).unwrap_or(u32::MAX),
        }
    }

    /// Check the tags of a step and keep the good ones. Gives the text to show.
    fn take(&mut self, step: StrippedPiece) -> String {
        self.text.push_str(&step.text);
        for placed in step.tags {
            match self.offer.check(&placed.tag) {
                Ok(offered) => {
                    if offered == OfferedTag::System(SystemTag::End) {
                        self.ended = true;
                    }
                    self.kept.push(KeptTag {
                        after_answer: matches!(
                            offered,
                            OfferedTag::System(
                                SystemTag::Listen | SystemTag::End | SystemTag::Converse
                            )
                        ),
                        offset: placed.offset,
                        sent: false,
                        tag: placed.tag,
                    });
                }
                Err(refusal) => tracing::warn!(
                    tag = %placed.tag.name,
                    reason = ?refusal,
                    assistant = %self.context.assistant,
                    figure = ?self.context.figure,
                    model = %self.context.model,
                    "a tag in the reply was removed"
                ),
            }
        }
        step.text
    }
}

impl Output {
    /// Output to a sink. The assistant's line is set by [`Output::typed_line`].
    pub(super) fn new(sink: Arc<dyn ReplySink>) -> Self {
        Self {
            sink,
            assistant: None,
            assistant_line: 2,
            speaking: false,
            held: None,
            said: String::new(),
            step_said: String::new(),
            asked_approval: false,
            skip_final_answer: false,
            request_id: None,
            is_read_aloud: false,
            saved_with_calls: String::new(),
            used_tools: Arc::default(),
            notes: None,
            effects: Arc::default(),
            timed_out: Arc::default(),
            tagging: None,
        }
    }

    /// Name the assistant of the turn on every line.
    pub(super) fn with_assistant(mut self, assistant: &AssistantId) -> Self {
        self.assistant = Some(assistant.clone());
        self
    }

    /// Put the turn in the request list: its words, its tools and its first text.
    pub(super) fn note_for_request_list(&mut self, notes: Arc<TurnNotes>) {
        self.used_tools = UsedTools::timed(notes.clone());
        self.notes = Some(notes);
    }

    /// The person's words are saved as this entry. Only words they said or typed
    /// themselves: the request list shows them.
    pub(super) fn words_saved(&self, conversation: &str, entry_number: i64) {
        if let Some(notes) = &self.notes {
            notes.words_saved(conversation, entry_number);
        }
    }

    /// Cut the reply tags out of the words and send them as `character.tag` when the
    /// answer is complete. A tag that is removed is logged with `context`.
    pub(super) fn with_tags(&mut self, offer: TagOffer, context: TagLogContext) {
        self.tagging = Some(Tagging {
            offer,
            context,
            stripper: TagStripper::new(),
            kept: Vec::new(),
            text: String::new(),
            ended: false,
        });
    }

    /// The reply ended the conversation with `[[end]]`.
    pub(super) fn conversation_ended(&self) -> bool {
        self.tagging.as_ref().is_some_and(|tagging| tagging.ended)
    }

    fn send<M: Message>(&self, message: &M) {
        // The connection numbers the envelope when it writes it out.
        if let Ok(envelope) = Envelope::new(MessageId(0), message) {
            self.sink.send(envelope);
        }
    }

    /// The assistant the turn is with.
    pub(super) fn assistant(&self) -> Option<&AssistantId> {
        self.assistant.as_ref()
    }

    /// Name the tools of the answer that was just sent.
    pub(super) fn tools_used(&self, used: &ToolsUsed) {
        self.send(used);
    }

    /// Tell the device that stored events changed.
    pub(super) fn events_changed(&self) {
        self.sink.events_changed();
    }

    /// Send the state of the turn.
    pub(super) fn state(&self, state: DeviceState) {
        self.send(&VoiceState {
            state,
            muted: false,
            notification_arrived: false,
        });
    }

    /// Echo what the person typed, as a complete line. The assistant answers on the next line.
    pub(super) fn typed_line(&mut self, line: u32, text: &str) {
        self.assistant_line = line + 1;
        self.send(&VoiceText {
            line,
            from: Speaker::Typed,
            append: text.to_string(),
            done: true,
            assistant: self.assistant.clone(),
        });
    }

    /// Put the assistant's words on this line, for a turn with no typed line.
    pub(super) fn assistant_on_line(&mut self, line: u32) {
        self.assistant_line = line;
    }

    /// A reminder by itself, after silence: speaking, one complete new assistant
    /// line, then idle.
    pub(super) fn reminder_line(&self, line: u32, text: &str) {
        self.state(DeviceState::Speaking);
        self.reminder_text(line, text);
        self.state(DeviceState::Idle);
    }

    fn assistant_text(&self, append: String, done: bool) {
        self.send(&VoiceText {
            line: self.assistant_line,
            from: Speaker::Assistant,
            append,
            done,
            assistant: self.assistant.clone(),
        });
    }

    /// A piece of the assistant's answer. The first one starts the speaking state.
    pub(super) fn piece(&mut self, piece: String) {
        let piece = match &mut self.tagging {
            Some(tagging) => {
                let step = tagging.stripper.push(&piece);
                tagging.take(step)
            }
            None => piece,
        };
        if piece.is_empty() {
            return;
        }
        self.plain_piece(piece);
    }

    fn plain_piece(&mut self, piece: String) {
        if !self.speaking {
            self.speaking = true;
            if let Some(notes) = &self.notes {
                notes.text_came();
            }
            self.state(DeviceState::Speaking);
        }
        self.said.push_str(&piece);
        self.step_said.push_str(&piece);
        let waiting = self.tagging.as_ref().is_some_and(Tagging::has_waiting);
        if !waiting {
            if let Some(before) = self.held.replace(piece) {
                self.assistant_text(before, false);
            }
            return;
        }
        // A tag is waiting for words after it. The text from the held piece on
        // is not sent yet, so a tag that stood in it can be sent in its place.
        let mut unsent = self.held.take().unwrap_or_default();
        unsent.push_str(&piece);
        let sent_len = self.said.len() - unsent.len();
        let mut at = 0;
        if let Some(tagging) = &mut self.tagging {
            let mut fired = Vec::new();
            for kept in tagging.kept.iter_mut().filter(|kept| kept.waits()) {
                let cut = kept.offset.saturating_sub(sent_len).min(unsent.len());
                if unsent[cut..].trim().is_empty() {
                    break;
                }
                kept.sent = true;
                let chars = tagging.text[..kept.offset].chars().count();
                fired.push((cut, kept.tag.clone(), chars));
            }
            for (cut, tag, chars) in fired {
                let cut = cut.max(at);
                if cut > at {
                    self.assistant_text(unsent[at..cut].to_string(), false);
                    at = cut;
                }
                self.send(&TagEvent {
                    tag: tag.name,
                    value: tag.value,
                    moment: TagMoment::AtTextOffset {
                        text_offset_chars: u32::try_from(chars).unwrap_or(u32::MAX),
                    },
                });
            }
        }
        if at < unsent.len() {
            self.held = Some(unsent.split_off(at));
        }
    }

    /// The answer is complete: send the held piece as the last one.
    pub(super) fn finish(&mut self) {
        let mut tags = Vec::new();
        if let Some(tagging) = &mut self.tagging {
            let rest = tagging.stripper.finish();
            let rest = tagging.take(rest);
            if !rest.is_empty() {
                self.plain_piece(rest);
            }
            if let Some(tagging) = &mut self.tagging {
                let kept = std::mem::take(&mut tagging.kept);
                tags = kept
                    .into_iter()
                    .filter(|kept| !kept.sent)
                    .map(|kept| (tagging.moment_of(&kept), kept.tag))
                    .collect();
            }
        }
        if let Some(last) = self.held.take() {
            self.assistant_text(last, true);
        }
        for (moment, tag) in tags {
            self.send(&TagEvent {
                tag: tag.name,
                value: tag.value,
                moment,
            });
        }
    }

    /// A new step starts: its words are tracked apart from the line so far.
    pub(super) fn begin_step(&mut self) {
        self.step_said.clear();
    }

    /// Whether the assistant has said any words this turn.
    pub(super) fn has_said(&self) -> bool {
        !self.said.is_empty()
    }

    /// Whether the reply is a complete answer: it has words, or it is a checked `[[end]]`.
    pub(super) fn has_answered(&mut self) -> bool {
        if let Some(tagging) = &mut self.tagging {
            let rest = tagging.stripper.finish();
            let rest = tagging.take(rest);
            if !rest.is_empty() {
                self.plain_piece(rest);
            }
        }
        self.has_said() || self.conversation_ended()
    }

    /// Tell the device the conversation has closed, so its next line starts a new one.
    pub(super) fn closed(&self) {
        self.send(&Closed {});
    }

    /// Tell the device which conversation the words it chose one for went into.
    pub(super) fn entered(&self, conversation: &str, assistant: &AssistantId) {
        self.send(&ConversationEntered {
            conversation_id: ConversationId(conversation.to_string()),
            assistant: assistant.clone(),
        });
    }

    /// Tell the device that the words are not taken: it gives them back to the person.
    pub(super) fn denied(&self, reason: &str) {
        self.send(&PermissionDenied {
            reason: reason.to_string(),
        });
    }

    /// Something went wrong. When words were already shown, the sentence is added
    /// to the end of that line; otherwise it is the assistant's line. Returns what
    /// the device was shown in the current step, to be saved: the words of earlier
    /// steps are saved with their tool calls already.
    pub(super) fn fail(&mut self, sentence: &str) -> String {
        // Text the tag parser still holds, such as an unclosed `[[smi`, is settled
        // first, so the sentence is not swallowed by it.
        if let Some(tagging) = &mut self.tagging {
            let rest = tagging.stripper.finish();
            let rest = tagging.take(rest);
            if !rest.is_empty() {
                self.plain_piece(rest);
            }
        }
        let shown = if !self.step_said.is_empty() {
            format!("{} {sentence}", self.step_said)
        } else {
            sentence.to_string()
        };
        let piece = if self.has_said() {
            format!(" {sentence}")
        } else {
            sentence.to_string()
        };
        self.plain_piece(piece);
        self.finish();
        shown
    }

    /// A reminder as a new assistant line, complete, at the end of a turn. The
    /// device is speaking already; the turn's last state follows.
    pub(super) fn reminder_text(&self, line: u32, text: &str) {
        self.send(&VoiceText {
            line,
            from: Speaker::Assistant,
            append: text.to_string(),
            done: true,
            assistant: self.assistant.clone(),
        });
    }

    /// Refuse: the refusing state and one short line.
    pub(super) fn refuse(&mut self, sentence: &str) {
        self.state(DeviceState::Refusing);
        self.assistant_text(sentence.to_string(), true);
    }
}
