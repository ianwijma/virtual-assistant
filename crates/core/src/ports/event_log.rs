//! The append-only logs of events. The server's database fills it in.

use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Version};
use heem_protocol::sync::LogEvent;

use super::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// An event that is about to be added to a log.
#[derive(Clone, Debug, PartialEq)]
pub struct NewEvent {
    /// The id the device gave the change. Lets a resend be recognised.
    pub change: Option<ChangeId>,
    /// The kind of event, for example `list.item_added`.
    pub kind: String,
    /// The key of the record the event is about.
    pub record_key: Option<String>,
    /// The version the change was based on.
    pub based_on: Option<Version>,
    /// The event makes the record: refused when the record is already there.
    pub creates_record: bool,
    /// The person who caused the event.
    pub by: Option<PersonId>,
    /// The event's own data.
    pub data: serde_json::Value,
}

/// What happened to an event that was added.
#[derive(Clone, Debug, PartialEq)]
pub enum Appended {
    /// The event was stored at this position.
    Stored(Seq),
    /// The record is newer than the change was based on, or the change makes a
    /// record that is already there.
    Refused {
        /// What the record is now.
        current: Option<serde_json::Value>,
        /// The version of the record now.
        version: Version,
    },
    /// The same change was stored before, at this position.
    Duplicate(Seq),
}

/// The event logs.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait EventLog: SendOutsideWasm + SyncOutsideWasm {
    /// Add an event to one log. Refused when `based_on` is older than the record's version,
    /// and when it `creates_record` for a record that has a version.
    async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError>;
    /// Add an event to one log: a change pushed by `device`.
    async fn append_from(
        &self,
        device: &DeviceId,
        log: &LogId,
        event: NewEvent,
    ) -> Result<Appended, PortError> {
        let _ = device;
        self.append(log, event).await
    }
    /// The events of one log that this device may read, after a position, at most `limit`.
    async fn read(
        &self,
        device: &DeviceId,
        log: &LogId,
        after: Seq,
        limit: u32,
    ) -> Result<Vec<LogEvent>, PortError>;
    /// The logs a device may follow.
    async fn logs_for(&self, device: &DeviceId) -> Result<Vec<LogId>, PortError>;
}
