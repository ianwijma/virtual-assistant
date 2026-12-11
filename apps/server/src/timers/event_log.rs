//! The event log as the devices see it: timer events also land in the timers tables.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::sync::positions::Positions;
use heem_core::timers::events::TIMER_EVENT_PREFIX;
use heem_protocol::ids::{DeviceId, LogId, Seq, Version};
use heem_protocol::sync::LogEvent;

use super::service::TimerService;
use crate::db::event_log::PositionedEventLog;

/// An event log with the timer events sent to the timers.
///
/// A `timer.*` event pushed by a device is written to the tables and the log together.
/// A timer record key belongs to timer events only. Everything else goes straight to
/// the inner log.
pub struct TimersEventLog {
    inner: Arc<dyn PositionedEventLog>,
    timers: Arc<TimerService>,
}

impl TimersEventLog {
    /// Wrap `inner`, with the timer events going to `timers`.
    pub fn new(inner: Arc<dyn PositionedEventLog>, timers: Arc<TimerService>) -> Self {
        Self { inner, timers }
    }
}

#[async_trait::async_trait]
impl EventLog for TimersEventLog {
    async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        if event.kind.starts_with(TIMER_EVENT_PREFIX) {
            self.timers.accept(log, event).await
        } else if event
            .record_key
            .as_deref()
            .is_some_and(|key| key.starts_with("timer:"))
        {
            Ok(Appended::Refused {
                current: None,
                version: Version(0),
            })
        } else {
            self.inner.append(log, event).await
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
impl Positions for TimersEventLog {
    async fn read_to(&self, device: &DeviceId, log: &LogId) -> Result<Seq, PortError> {
        self.inner.read_to(device, log).await
    }

    async fn set_read_to(&self, device: &DeviceId, log: &LogId, seq: Seq) -> Result<(), PortError> {
        self.inner.set_read_to(device, log, seq).await
    }
}
