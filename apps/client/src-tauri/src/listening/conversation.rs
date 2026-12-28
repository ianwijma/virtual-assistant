//! The microphone while the server listens on after an answer. The server says
//! what this computer does with each `voice.state`; the microphone follows it,
//! so it is open whenever the server waits for the person to say more.

use heem_protocol::voice::{DeviceState, VoiceState};
use heem_protocol::{Envelope, Message};

use super::ListeningControl;

/// A text message from the server. Only a `voice.state` is used.
pub fn on_server_text(control: &ListeningControl, text: &str) {
    if !text.contains(VoiceState::TYPE) {
        return;
    }
    if let Ok(envelope) = Envelope::from_json(text)
        && let Some(Ok(VoiceState { state, muted, .. })) = envelope.decode::<VoiceState>()
    {
        control.on_server_state(state, muted);
    }
}

/// The connection is gone, and the conversation with it.
pub fn session_ended(control: &ListeningControl) {
    control.on_server_state(DeviceState::Idle, false);
}
