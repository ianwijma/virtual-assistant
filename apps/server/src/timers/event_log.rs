//! The event log as the devices see it: device timer changes also land in the timers.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_protocol::ids::{DeviceId, LogId, Seq, Version};
use heem_protocol::sync::LogEvent;
use heem_protocol::timers::{
    TIMER_CANCELLED, TIMER_CHANGED, TIMER_EVENT_PREFIX, TIMER_EXTENDED, TIMER_PAUSED,
    TIMER_RANG_AFTER_SNOOZE, TIMER_RANG_ON_DEVICE, TIMER_RESTARTED, TIMER_RESUMED, TIMER_SET,
    TIMER_SNOOZED_ON_DEVICE, TIMER_STOPPED,
};

use super::service::TimerService;

/// An event log with the timer events a device pushes sent to the timer service.
///
/// A device may push `timer.set`, `timer.cancelled`, `timer.rang_on_device`,
/// `timer.stopped`, `timer.changed`, `timer.paused`, `timer.resumed`,
/// `timer.extended`, `timer.restarted`, `timer.snoozed_on_device` and
/// `timer.rang_after_snooze`. The service applies them to its timers and writes
/// them to the log in one transaction. `timer.rang` is the server's alone, and a
/// `timer:` record key belongs to timer events only. Everything else goes to the
/// inner log.
pub struct TimersEventLog {
    inner: Arc<dyn EventLog>,
    timers: Arc<TimerService>,
}

impl TimersEventLog {
    /// Wrap `inner`, with the timer events going to `timers`.
    pub fn new(inner: Arc<dyn EventLog>, timers: Arc<TimerService>) -> Self {
        Self { inner, timers }
    }
}

#[async_trait::async_trait]
impl EventLog for TimersEventLog {
    /// An event with no pushing device: timer events are the devices' and the
    /// server's own, so they are refused here.
    async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        if is_timer_event(&event) {
            return Ok(refused());
        }
        self.inner.append(log, event).await
    }

    async fn append_from(
        &self,
        device: &DeviceId,
        log: &LogId,
        event: NewEvent,
    ) -> Result<Appended, PortError> {
        match event.kind.as_str() {
            TIMER_SET
            | TIMER_CANCELLED
            | TIMER_RANG_ON_DEVICE
            | TIMER_STOPPED
            | TIMER_CHANGED
            | TIMER_PAUSED
            | TIMER_RESUMED
            | TIMER_EXTENDED
            | TIMER_RESTARTED
            | TIMER_SNOOZED_ON_DEVICE
            | TIMER_RANG_AFTER_SNOOZE => self.timers.device_change(device, log, event),
            _ if is_timer_event(&event) => Ok(refused()),
            _ => self.inner.append_from(device, log, event).await,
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

/// Whether the event is a `timer.*` event or sits on a `timer:` record key.
fn is_timer_event(event: &NewEvent) -> bool {
    event.kind.starts_with(TIMER_EVENT_PREFIX)
        || event
            .record_key
            .as_deref()
            .is_some_and(|key| key.starts_with("timer:"))
}

fn refused() -> Appended {
    Appended::Refused {
        current: None,
        version: Version(0),
    }
}
