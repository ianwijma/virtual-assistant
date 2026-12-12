//! A call with an assistant: start it, mute the microphone and end it.
//!
//! The server answers with the messages of the conversation: `voice.state`,
//! `voice.text` and `voice.closed`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::AssistantId;

/// Device to server: start a call. The device listens at once, without a wake word.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct StartCall {
    /// The assistant that is called.
    pub assistant: AssistantId,
}

impl Message for StartCall {
    const TYPE: &'static str = "call.start";
}

/// Device to server: mute or unmute the microphone during a call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct MuteCall {
    /// The microphone is muted.
    pub muted: bool,
}

impl Message for MuteCall {
    const TYPE: &'static str = "call.mute";
}

/// Device to server: end the call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct EndCall {}

impl Message for EndCall {
    const TYPE: &'static str = "call.end";
}
