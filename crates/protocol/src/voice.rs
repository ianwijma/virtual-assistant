//! Talking to an assistant: typed text, the text of the conversation and the device state.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::conversations::ChosenConversation;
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
    /// The conversation the words go into. Absent: the one that goes on, or a new one when
    /// none does. A chosen one is named in a `conversations.entered`; one that is not the
    /// person's own is answered with `permission.denied`, and no turn starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub conversation: Option<ChosenConversation>,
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

/// Server to device: what the answer that just ended was made with, for the advanced line
/// under it. It follows the answer's last `voice.text`, and belongs to the newest line of
/// that assistant. Sent only to the device of a person who has the advanced mode of the
/// chat's history on, and only when there is something to name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ToolsUsed {
    /// The assistant that answered, as in `voice.text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assistant: Option<AssistantId>,
    /// The assistant composed a card and it was shown.
    pub screen_composed: bool,
    /// The other tools that did their work, such as `timers.set_timer`, each once, in the
    /// order of their first use.
    pub tool_names: Vec<String>,
}

impl Message for ToolsUsed {
    const TYPE: &'static str = "voice.tools_used";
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

/// Core to page: how loud the speech is from about where it is heard now to a little
/// further on, for the figure's mouth. Sent just before each `voice.played` that is not a
/// stop, and it replaces the one before it. Only the loudness, never the sound. It stays on
/// the device: the server does not get it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SpeechLoudness {
    /// Where the first value starts, in samples of the answer, as `voice.played` counts them.
    #[ts(type = "number")]
    pub from_sample: u64,
    /// The loudness (RMS, 0 to 1) of each 20 ms of speech from there on, as far as it came.
    pub loudness: Vec<f32>,
}

impl Message for SpeechLoudness {
    const TYPE: &'static str = "voice.speech_loudness";
}

/// Server to device: the words of one clause of the answer being spoken, with the place of
/// their sound, for the captions of a call. It comes before the first sound of the clause.
/// `voice.text` runs ahead of the sound, so it cannot say what is heard now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SpeechClause {
    /// The words, as they are spoken. Empty for speech that has no captions, such as an
    /// announcement: those of the answer before go away.
    pub clause_text: String,
    /// Where the clause's audio starts, in samples of the answer, as `voice.played` counts
    /// them. 0 starts a new answer.
    #[ts(type = "number")]
    pub clause_start_sample: u64,
}

impl Message for SpeechClause {
    const TYPE: &'static str = "voice.speech_clause";
}

/// Server to device: the conversation has closed, for whatever reason: after a long
/// silence, by a goodbye, or with End. The one that ends a call answers (`re`) the
/// `call.start` of that call. One without `re` ends no call.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct Closed {}

impl Message for Closed {
    const TYPE: &'static str = "voice.closed";
}
