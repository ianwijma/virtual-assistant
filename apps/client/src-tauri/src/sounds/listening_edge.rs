//! When an assistant starts to listen: the one change of the server's
//! `voice.state` that gets a tone.

use heem_protocol::voice::DeviceState;

pub struct ListeningEdge {
    last: DeviceState,
}

impl Default for ListeningEdge {
    fn default() -> Self {
        Self {
            last: DeviceState::Idle,
        }
    }
}

impl ListeningEdge {
    /// A `voice.state` came. True only for `Idle` to `Listening` of a
    /// microphone that is not muted. The server repeats `Listening` for a
    /// mute or a wind-down, and returns to it after every answer of a
    /// conversation: neither is a start.
    pub fn on_state(&mut self, state: DeviceState, muted: bool) -> bool {
        let starts = self.last == DeviceState::Idle && state == DeviceState::Listening && !muted;
        self.last = state;
        starts
    }

    /// The connection's session ended: the next `Listening` is a start.
    pub fn on_session_ended(&mut self) {
        self.last = DeviceState::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_idle_to_listening_is_a_start() {
        let mut edge = ListeningEdge::default();
        assert!(edge.on_state(DeviceState::Listening, false));
        // Repeated for a mute or a wind-down.
        assert!(!edge.on_state(DeviceState::Listening, false));
        assert!(!edge.on_state(DeviceState::Listening, true));
        // Back to listening after an answer: the conversation goes on.
        assert!(!edge.on_state(DeviceState::Thinking, false));
        assert!(!edge.on_state(DeviceState::Speaking, false));
        assert!(!edge.on_state(DeviceState::Listening, false));
        assert!(!edge.on_state(DeviceState::FollowUp, false));
        // A new conversation.
        assert!(!edge.on_state(DeviceState::Idle, false));
        assert!(edge.on_state(DeviceState::Listening, false));
    }

    #[test]
    fn a_muted_start_is_no_tone_and_not_a_start_later() {
        let mut edge = ListeningEdge::default();
        assert!(!edge.on_state(DeviceState::Listening, true));
        assert!(!edge.on_state(DeviceState::Listening, false));
    }

    #[test]
    fn the_end_of_a_session_starts_afresh() {
        let mut edge = ListeningEdge::default();
        assert!(edge.on_state(DeviceState::Listening, false));
        edge.on_session_ended();
        assert!(edge.on_state(DeviceState::Listening, false));
    }
}
