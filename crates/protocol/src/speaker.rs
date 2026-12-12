//! Who is speaking on a household device: the chip of the recognised person or the Guest chip, and the report that the match is wrong.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::PersonId;

/// The id of one speaker chip the server sent a device. A report names the chip it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct SpeakerChipId(#[ts(type = "number")] pub u64);

/// Server to device: for the current turn, the voice was recognised as this person.
/// The device shows the person's chip and takes their accent for as long as the
/// conversation lasts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct SpeakerRecognised {
    /// The id of this chip. A touch on it reports this id.
    pub chip: SpeakerChipId,
    /// The person who was recognised.
    pub person: PersonId,
    /// The person's name. Absent when nobody has set one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// The person has a photo. The device fetches it with `GET /people/{person_id}/photo`.
    pub has_photo: bool,
    /// The person's `accent` setting, as the settings carry it. Absent when the person
    /// has set none: the device keeps its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub accent: Option<serde_json::Value>,
}

impl Message for SpeakerRecognised {
    const TYPE: &'static str = "speaker.recognised";
}

/// Server to device: the voice of the current turn was not recognised and carries on
/// as a guest. The device shows the Guest chip and keeps its own accent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct SpeakerGuest {}

impl Message for SpeakerGuest {
    const TYPE: &'static str = "speaker.guest";
}

/// Device to server: a touch on the chip says the voice was taken for the wrong
/// person. It does not say who it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ReportWrongMatch {
    /// The chip that was touched.
    pub chip: SpeakerChipId,
}

impl Message for ReportWrongMatch {
    const TYPE: &'static str = "speaker.wrong_match";
}
