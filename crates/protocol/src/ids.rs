//! The small id and counter types the messages share.
//!
//! Each is a newtype, which is plain JSON on the wire: a string or a number.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A person's stable id. An opaque string made by the server.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct PersonId(pub String);

/// A device's stable id, given by the server at sign-in. An opaque string.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct DeviceId(pub String);

/// An assistant's id. An opaque string.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct AssistantId(pub String);

/// A conversation's id. An opaque string made by the server.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct ConversationId(pub String);

/// A list's id. An opaque string.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct ListId(pub String);

/// A wallpaper gallery's id. An opaque string made by the server.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct GalleryId(pub String);

/// A wallpaper picture's id. An opaque string made by the server.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct PictureId(pub String);

/// A timer's id. An opaque string: a UUID the device makes, or an id the server makes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct TimerId(pub String);

/// A random id the device makes (a UUID), unique across all devices.
/// The server uses it to recognise a resend.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct ChangeId(pub String);

/// The id of one device command, made by the server. A device names it in its
/// reply. An opaque string.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct CommandKey(pub String);

/// A composed card's id, made by the server: 128 random bits. An opaque string.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct CardId(pub String);

/// A secret a device keeps after sign-in. The server stores only its hash.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Credential(pub String);

impl std::fmt::Debug for Credential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Credential(..)")
    }
}

/// Which log an event belongs to: one person's, or the household's.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum LogId {
    /// The household's log.
    Household,
    /// One person's log.
    Person(PersonId),
}

/// A position in one log. Counts up from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct Seq(#[ts(type = "number")] pub u64);

/// The version of one changeable record. It is the `Seq` of the event that last changed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct Version(#[ts(type = "number")] pub u64);

/// Milliseconds since the Unix epoch, in UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct Timestamp(#[ts(type = "number")] pub i64);
