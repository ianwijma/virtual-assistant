//! The history of a record from before it was shared, and which device has it.

use heem_protocol::ids::{DeviceId, LogId, Seq};
use heem_protocol::sync::LogEvent;

use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// One share. Sharing a record again after an end is a new share.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShareId(pub i64);

/// The histories a device still has to get. The server's database fills it in.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait SharedHistory: SendOutsideWasm + SyncOutsideWasm {
    /// The shares of records in this log with the device's person, whose
    /// history the device has not stored yet.
    async fn undelivered(&self, device: &DeviceId, log: &LogId) -> Result<Vec<ShareId>, PortError>;
    /// The events of the shared record after one position, up to and with
    /// another, at most `limit`. None when the share has ended.
    async fn history(
        &self,
        share: ShareId,
        after: Seq,
        up_to: Seq,
        limit: u32,
    ) -> Result<Vec<LogEvent>, PortError>;
    /// Whether the device's person may change this record of another person's log, or
    /// something in it. Only looking gives false, and so does no share.
    async fn may_change(
        &self,
        device: &DeviceId,
        log: &LogId,
        record_key: &str,
    ) -> Result<bool, PortError>;
    /// Remember that the device stored the history. Ignored for an ended share.
    async fn set_delivered(&self, device: &DeviceId, share: ShareId) -> Result<(), PortError>;
}
