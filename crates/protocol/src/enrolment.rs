//! Enrolling a person's voice: `enrolment.submit`, `enrolment.done`, `enrolment.refused`, `enrolment.delete`
//! and `enrolment.state`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::audio::AudioFrame;
use crate::envelope::Message;
use crate::ids::{AssistantId, Timestamp};

/// What a recording holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum RecordingKind {
    /// The person saying the wake word.
    WakeWord {
        /// The phrase that was said.
        phrase: String,
    },
    /// The person reading one of the enrolment sentences.
    Sentence {
        /// The place of the sentence in the list of sentences.
        index: u32,
    },
}

/// One recording of the person's voice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct EnrolmentRecording {
    /// What the recording holds.
    pub kind: RecordingKind,
    /// The sound, in order.
    pub frames: Vec<AudioFrame>,
}

/// Device to server: the recordings of the person's voice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Submit {
    /// The recordings.
    pub recordings: Vec<EnrolmentRecording>,
}

impl Message for Submit {
    const TYPE: &'static str = "enrolment.submit";
}

/// Server to device: the enrolment is stored, or deleted. Answers `enrolment.submit` and `enrolment.delete`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct Done {}

impl Message for Done {
    const TYPE: &'static str = "enrolment.done";
}

/// Server to device: the request is refused. Answers `enrolment.submit` (the recordings are not accepted) and
/// `enrolment.delete` (the enrolment cannot be deleted).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct EnrolmentRefused {
    /// Why the request is refused.
    pub reason: String,
}

impl Message for EnrolmentRefused {
    const TYPE: &'static str = "enrolment.refused";
}

/// Device to server: delete the person's enrolment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct Delete {}

impl Message for Delete {
    const TYPE: &'static str = "enrolment.delete";
}

/// One part of a voice: a sentence, or one wake word phrase of one assistant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum VoicePart {
    /// One of the enrolment sentences.
    Sentence {
        /// The stable number of the sentence.
        index: u32,
        /// The sentence to read.
        text: String,
    },
    /// One wake word phrase of one assistant.
    WakeWord {
        /// The phrase to say.
        phrase: String,
        /// The assistant the phrase belongs to.
        assistant: AssistantId,
        /// The name of that assistant.
        assistant_name: String,
    },
}

/// What is kept of one part, and whether it is still to record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct VoicePartState {
    /// The part.
    pub part: VoicePart,
    /// How many recordings of it are kept.
    pub recordings_kept: u32,
    /// How many recordings of it are needed.
    pub recordings_needed: u32,
    /// Whether the part is still to record.
    pub to_record: bool,
}

/// Server to device: the state of the person's voice. Sent to the person's own apps when one connects,
/// and after a submit, a delete and a change of the assistants or their wake words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EnrolmentState {
    /// Since when the voice is recorded. Absent while no voice is recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recorded_since: Option<Timestamp>,
    /// Every part, in order: the sentences, then per assistant its wake word phrases.
    pub parts: Vec<VoicePartState>,
}

impl Message for EnrolmentState {
    const TYPE: &'static str = "enrolment.state";
}
