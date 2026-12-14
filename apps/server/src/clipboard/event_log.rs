//! The event log as the devices see it: clipboard events also land in the clipboard tables.

use std::sync::Arc;

use heem_core::clipboard::is_clipboard_record_key as is_clipboard_key;
use heem_core::ports::PortError;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::sync::positions::Positions;
use heem_protocol::clipboard::CLIPBOARD_EVENT_PREFIX;
use heem_protocol::ids::{DeviceId, LogId, Seq, Version};
use heem_protocol::sync::LogEvent;

use super::store::SqliteClipboardStore;
use crate::db::event_log::SqliteEventLog;

/// An event log (the [`SqliteEventLog`] by default, or another log around it) with
/// the clipboard events sent to the clipboard store.
///
/// A `clipboard.*` event pushed by a device is written to the tables and the log
/// together. Everything else goes straight to the inner log.
pub struct ClipboardEventLog<L = SqliteEventLog> {
    inner: Arc<L>,
    store: Arc<SqliteClipboardStore>,
}

impl<L> ClipboardEventLog<L> {
    /// Wrap `inner`, with the clipboard events going to `store`.
    pub fn new(inner: Arc<L>, store: Arc<SqliteClipboardStore>) -> Self {
        Self { inner, store }
    }
}

fn is_own(event: &NewEvent) -> bool {
    event.kind.starts_with(CLIPBOARD_EVENT_PREFIX)
        || event.record_key.as_deref().is_some_and(is_clipboard_key)
}

#[async_trait::async_trait]
impl<L: EventLog> EventLog for ClipboardEventLog<L> {
    async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        if event.kind.starts_with(CLIPBOARD_EVENT_PREFIX) {
            self.store.record(log, event)
        } else if event.record_key.as_deref().is_some_and(is_clipboard_key) {
            // A clipboard record key belongs to clipboard events only.
            Ok(Appended::Refused {
                current: None,
                version: Version(0),
            })
        } else {
            self.inner.append(log, event).await
        }
    }

    async fn append_from(
        &self,
        device: &DeviceId,
        log: &LogId,
        event: NewEvent,
    ) -> Result<Appended, PortError> {
        if event.kind.starts_with(CLIPBOARD_EVENT_PREFIX) {
            self.store.record_from(Some(device), log, event)
        } else if is_own(&event) {
            self.append(log, event).await
        } else {
            self.inner.append_from(device, log, event).await
        }
    }

    async fn read(
        &self,
        device: &DeviceId,
        log: &LogId,
        after: Seq,
        limit: u32,
    ) -> Result<Vec<LogEvent>, PortError> {
        self.inner.read(device, log, after, limit).await
    }

    async fn logs_for(&self, device: &DeviceId) -> Result<Vec<LogId>, PortError> {
        self.inner.logs_for(device).await
    }
}

#[async_trait::async_trait]
impl<L: Positions> Positions for ClipboardEventLog<L> {
    async fn read_to(&self, device: &DeviceId, log: &LogId) -> Result<Seq, PortError> {
        self.inner.read_to(device, log).await
    }

    async fn set_read_to(&self, device: &DeviceId, log: &LogId, seq: Seq) -> Result<(), PortError> {
        self.inner.set_read_to(device, log, seq).await
    }
}
