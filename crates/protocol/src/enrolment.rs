//! Enrolling a person's voice: `enrolment.submit`, `enrolment.done`, `enrolment.refused` and `enrolment.delete`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::audio::AudioFrame;
use crate::envelope::Message;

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
