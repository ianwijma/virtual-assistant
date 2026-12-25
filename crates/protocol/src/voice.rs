//! Talking to an assistant: typed text, the text of the conversation and the device state.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::email::AboutEmail;
use crate::envelope::Message;
use crate::ids::AssistantId;

/// Device to server: text the person typed to an assistant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Typed {
    /// The assistant that is spoken to.
    pub assistant: AssistantId,
    /// The text.
    pub text: String,
    /// The email the words are about: Reply and Ask a question on an email
    /// card. When it is gone, or not the person's, the reply is `email.email`
    /// without one, and no turn starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub about_email: Option<AboutEmail>,
}

impl Message for Typed {
    const TYPE: &'static str = "voice.typed";
}

/// Who a line of the conversation comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    /// Words the person said aloud.
    Heard,
    /// Words the person typed.
    Typed,
    /// Words of the assistant.
    Assistant,
}

/// Server to device: a line of the conversation, as it grows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct VoiceText {
    /// The line. The same number is sent again with more text.
    pub line: u32,
    /// Who the line comes from.
    pub from: Speaker,
    /// New text to add to the end of the line.
    pub append: String,
    /// The line is complete.
    pub done: bool,
    /// The assistant whose words these are, or that the person spoke or typed to. A device
    /// that shows another one leaves the line out. Absent only when the server knows none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assistant: Option<AssistantId>,
}

impl Message for VoiceText {
    const TYPE: &'static str = "voice.text";
}

/// What a device is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum DeviceState {
    /// Waiting.
    Idle,
    /// Listening to the person.
    Listening,
    /// Working on an answer.
    Thinking,
    /// Speaking the answer.
    Speaking,
    /// Waiting for a follow-up.
    FollowUp,
    /// Refusing a request.
    Refusing,
    /// Ringing for attention.
    Ringing,
}

/// Server to device: the new state of the device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct VoiceState {
    /// What the device is doing.
    pub state: DeviceState,
    /// The microphone is muted.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub muted: bool,
    /// The conversation is about to end.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub winding_down: bool,
    /// A notification has arrived.
    #[serde(default)]
    #[ts(as = "Option<bool>", optional)]
    pub notification_arrived: bool,
}

impl Message for VoiceState {
    const TYPE: &'static str = "voice.state";
}

/// Device to server: how far the device has played the speech.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Played {
    /// The samples played so far.
    #[ts(type = "number")]
    pub samples_played: u64,
    /// The delay of the output device, in milliseconds.
    pub output_delay_ms: u32,
    /// The device has stopped playing.
    pub playback_stopped: bool,
}

impl Message for Played {
    const TYPE: &'static str = "voice.played";
}

/// Server to device: the conversation has closed. The one that ends a call
/// answers (`re`) the `call.start` of that call. One without `re` ends no call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct Closed {}

impl Message for Closed {
    const TYPE: &'static str = "voice.closed";
}
