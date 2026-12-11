//! What a turn sends to the device, in the order the reference conversation has.

use std::sync::Arc;

use heem_protocol::voice::{DeviceState, Speaker, VoiceState, VoiceText};
use heem_protocol::{Envelope, Message, MessageId};

use super::ReplySink;

/// The sending side of one turn. It numbers the assistant's line, holds one piece
/// of text back so that the last piece can say `done`, and tracks the state.
pub(super) struct Output {
    sink: Arc<dyn ReplySink>,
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
    /// The words of earlier steps, saved already with their tool calls.
    pub(super) saved_with_calls: String,
}

impl Output {
    /// Output to a sink. The assistant's line is set by [`Output::typed_line`].
    pub(super) fn new(sink: Arc<dyn ReplySink>) -> Self {
        Self {
            sink,
            assistant_line: 2,
            speaking: false,
            held: None,
            said: String::new(),
            step_said: String::new(),
            asked_approval: false,
            skip_final_answer: false,
            saved_with_calls: String::new(),
        }
    }

    fn send<M: Message>(&self, message: &M) {
        // The connection numbers the envelope when it writes it out.
        if let Ok(envelope) = Envelope::new(MessageId(0), message) {
            self.sink.send(envelope);
        }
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
            winding_down: false,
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
        });
    }

    /// A piece of the assistant's answer. The first one starts the speaking state.
    pub(super) fn piece(&mut self, piece: String) {
        if !self.speaking {
            self.speaking = true;
            self.state(DeviceState::Speaking);
        }
        self.said.push_str(&piece);
        self.step_said.push_str(&piece);
        if let Some(before) = self.held.replace(piece) {
            self.assistant_text(before, false);
        }
    }

    /// The answer is complete: send the held piece as the last one.
    pub(super) fn finish(&mut self) {
        if let Some(last) = self.held.take() {
            self.assistant_text(last, true);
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

    /// Something went wrong. When words were already shown, the sentence is added
    /// to the end of that line; otherwise it is the assistant's line. Returns what
    /// the device was shown in the current step, to be saved: the words of earlier
    /// steps are saved with their tool calls already.
    pub(super) fn fail(&mut self, sentence: &str) -> String {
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
        self.piece(piece);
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
        });
    }

    /// Refuse: the refusing state and one short line.
    pub(super) fn refuse(&mut self, sentence: &str) {
        self.state(DeviceState::Refusing);
        self.assistant_text(sentence.to_string(), true);
    }
}
