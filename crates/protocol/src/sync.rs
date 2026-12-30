//! Keeping a device and the server in step: the outbox and the logs.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{ChangeId, LogId, PersonId, Seq, Timestamp, Version};

/// The kind prefix of the events about shares. Only the server writes them.
pub const SHARE_EVENT_PREFIX: &str = "share.";

/// The kind of the event that starts a share, or changes what the person may do.
/// It is in the log of the owner and in that of the person the share is with, and
/// its data is [`ShareStarted`].
pub const SHARE_STARTED: &str = "share.started";

/// The kind of the event that ends a share. It is in the same two logs, and its
/// data is [`ShareEnded`].
pub const SHARE_ENDED: &str = "share.ended";

/// The data of `share.started`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareStarted {
    /// The person whose log holds the record.
    pub owner: PersonId,
    /// The key of the shared record.
    pub record_key: String,
    /// The person the record is shared with.
    pub shared_with: PersonId,
    /// They may also change what is in the record, and not only look.
    pub may_change: bool,
}

/// The data of `share.ended`: a device of the person it was shared with drops its
/// copy of this record's events. The event's `by` is who ended it, absent when
/// nobody did (its owner was removed from the household).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareEnded {
    /// The person whose log holds the record.
    pub owner: PersonId,
    /// The key of the record that is no longer shared.
    pub record_key: String,
    /// The person the record was shared with.
    pub shared_with: PersonId,
    /// The record belongs to the household now: the person keeps it, from the household's
    /// log.
    #[serde(default)]
    pub moved_to_household: bool,
}

/// One change from a device's outbox.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Change {
    /// The id the device gave this change.
    pub change: ChangeId,
    /// The log the change goes to.
    pub log: LogId,
    /// The key of the record the change is about. Absent for plain additions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub record_key: Option<String>,
    /// The version the change was based on. Absent for plain additions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on: Option<Version>,
    /// The change makes the record. It is refused, with the value that stands,
    /// when the record is already there. Absent means false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub creates_record: bool,
    /// The kind of event, for example `list.item_added`.
    pub kind: String,
    /// The event's own data.
    #[ts(type = "unknown")]
    pub data: serde_json::Value,
}

/// Device to server: changes from the outbox.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Push {
    /// The changes, in order.
    pub changes: Vec<Change>,
}

impl Message for Push {
    const TYPE: &'static str = "sync.push";
}

/// A change the server stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Accepted {
    /// The change.
    pub change: ChangeId,
    /// The position it got in its log.
    pub seq: Seq,
}

/// The reason of a change its sender may not make. Such an answer never holds the
/// value that stands.
pub const NOT_ALLOWED: &str = "you may not change this";

/// A change the server refused because the record is newer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RefusedChange {
    /// The change.
    pub change: ChangeId,
    /// What the record is now.
    #[ts(type = "unknown")]
    pub current: serde_json::Value,
    /// The version of the record now.
    pub version: Version,
    /// Why it was refused, when it was not stale: unknown setting, wrong type, not allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
}

/// Server to device: what happened to each change of one push.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PushResult {
    /// The changes that were stored.
    pub accepted: Vec<Accepted>,
    /// The changes that were refused.
    pub refused: Vec<RefusedChange>,
}

impl Message for PushResult {
    const TYPE: &'static str = "sync.push_result";
}

/// How far a device has read in one log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct LogPosition {
    /// The log.
    pub log: LogId,
    /// The device has read up to this position.
    pub after: Seq,
}

/// Device to server: where to start reading, for each log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Follow {
    /// The positions.
    pub from: Vec<LogPosition>,
}

impl Message for Follow {
    const TYPE: &'static str = "sync.follow";
}

/// One event in a log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct LogEvent {
    /// The position in the log.
    pub seq: Seq,
    /// The kind of event, for example `list.item_added`.
    pub kind: String,
    /// The key of the record the event is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub record_key: Option<String>,
    /// The person who caused the event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub by: Option<PersonId>,
    /// When the event was stored.
    pub at: Timestamp,
    /// The event's own data.
    #[ts(type = "unknown")]
    pub data: serde_json::Value,
}

/// Server to device: new events of one log, in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Events {
    /// The log.
    pub log: LogId,
    /// The events.
    pub events: Vec<LogEvent>,
}

impl Message for Events {
    const TYPE: &'static str = "sync.events";
}

/// Server to device, in reply to `sync.follow`: every event there was then has
/// been sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Followed {}

impl Message for Followed {
    const TYPE: &'static str = "sync.followed";
}

/// Device to server: the device has stored the events of a log up to here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ReadTo {
    /// The log.
    pub log: LogId,
    /// The last position the device stored.
    pub seq: Seq,
}

impl Message for ReadTo {
    const TYPE: &'static str = "sync.read_to";
}
