//! The character: tag events.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// Server to device: a tag from the reply, and when to fire it. A `pause` is
/// not sent: it is silence in the sound itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TagEvent {
    /// The tag's name, such as `smile` or `listen`.
    pub tag: String,
    /// The value after the colon, such as `500`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub value: Option<String>,
    /// When the device fires the tag.
    pub moment: TagMoment,
}

impl Message for TagEvent {
    const TYPE: &'static str = "character.tag";
}

/// When the device fires a tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum TagMoment {
    /// Within a clause of the answer being spoken.
    InClause {
        /// The clause's number in this answer.
        clause: u32,
        /// Where the clause's audio starts, in samples from the start of the answer.
        #[ts(type = "number")]
        clause_start_sample: u64,
        /// Time from the clause's start, in milliseconds.
        at_ms: u32,
    },
    /// When the page has shown this many characters of the reply text, for a typed reply.
    AtTextOffset {
        /// Characters of the reply text as sent, counted in Unicode scalar values, with the tags removed.
        text_offset_chars: u32,
    },
    /// When the whole answer has finished playing, or, for a typed reply, when the message is complete.
    AfterAnswer,
}
