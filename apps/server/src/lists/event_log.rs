//! The event log as the devices see it: list events also land in the lists tables.

use std::sync::Arc;

use heem_core::lists::{LIST_DELETED, LIST_EVENT_PREFIX, LIST_MOVED_OUT};
use heem_core::ports::PortError;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::sync::positions::Positions;
use heem_protocol::ids::{DeviceId, LogId, Seq, Version};
use heem_protocol::sync::LogEvent;

use super::service::ListService;
use crate::db::event_log::SqliteEventLog;

/// The [`SqliteEventLog`] with the list events sent to the lists store.
///
/// A `list.*` event pushed by a device is written to the tables and the log together.
/// Everything else goes straight to the inner log.
pub struct ListsEventLog {
    inner: Arc<SqliteEventLog>,
    lists: Arc<ListService>,
}

impl ListsEventLog {
    /// Wrap `inner`, with the list events going to the store of `lists`.
    pub fn new(inner: Arc<SqliteEventLog>, lists: Arc<ListService>) -> Self {
        Self { inner, lists }
    }
}

#[async_trait::async_trait]
impl EventLog for ListsEventLog {
    async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        if event.kind.starts_with(LIST_EVENT_PREFIX) {
            // Both end the shares of the list.
            let leaves = [LIST_DELETED, LIST_MOVED_OUT].contains(&event.kind.as_str());
            let appended = self.lists.store.record(log, event)?;
            if leaves && matches!(appended, Appended::Stored(_)) {
                self.lists.take_back_notices();
            }
            Ok(appended)
        } else if event
            .record_key
            .as_deref()
            .is_some_and(|key| key.starts_with("list:"))
        {
            // A list record key belongs to list events only.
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
        let own = event.kind.starts_with(LIST_EVENT_PREFIX)
            || event
                .record_key
                .as_deref()
                .is_some_and(|key| key.starts_with("list:"));
        if own {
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
impl Positions for ListsEventLog {
    async fn read_to(&self, device: &DeviceId, log: &LogId) -> Result<Seq, PortError> {
        self.inner.read_to(device, log).await
    }

    async fn set_read_to(&self, device: &DeviceId, log: &LogId, seq: Seq) -> Result<(), PortError> {
        self.inner.set_read_to(device, log, seq).await
    }
}
