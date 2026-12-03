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
}

impl Output {
    /// Output to a sink. The assistant's line is set by [`Output::typed_line`].
    pub(super) fn new(sink: Arc<dyn ReplySink>) -> Self {
        Self {
            sink,
            assistant_line: 2,
            speaking: false,
            held: None,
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

    /// Something went wrong. Finish the open line, or when no line is open say the
    /// sentence as the assistant's line.
    pub(super) fn fail(&mut self, sentence: &str) {
        if self.held.is_some() {
            self.finish();
        } else {
            self.piece(sentence.to_string());
            self.finish();
        }
    }

    /// Refuse: the refusing state and one short line.
    pub(super) fn refuse(&mut self, sentence: &str) {
        self.state(DeviceState::Refusing);
        self.assistant_text(sentence.to_string(), true);
    }
}
