//! Timers worked out from events in memory, before anything is written.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
use heem_core::timers::{DeviceTimers, TimerId};
use heem_protocol::ids::{DeviceId, Timestamp};
use heem_protocol::sync::LogEvent;

use crate::system_calendar::system_calendar;

/// The timer these events tell of, worked out from nothing, as a device that has
/// just signed in does. None: they hold no such timer.
pub(crate) fn replayed(
    device: &DeviceId,
    events: &[LogEvent],
    timer_id: &str,
    now: Timestamp,
) -> Result<Option<DeviceTimer>, PortError> {
    let batch = Arc::new(BatchTimers::new(&[]));
    let timers = DeviceTimers::new(batch.clone(), device.clone());
    for event in events {
        timers.apply(event, now, &system_calendar())?;
    }
    Ok(batch.rows().remove(timer_id))
}

/// The timer rows of one batch of events, worked out in memory before they are
/// written in one transaction.
pub struct BatchTimers {
    timers: Mutex<BTreeMap<String, DeviceTimer>>,
}

impl BatchTimers {
    /// A batch that starts from these rows.
    pub fn new(rows: &[DeviceTimer]) -> Self {
        let timers = rows
            .iter()
            .map(|timer| (timer.timer_id.0.clone(), timer.clone()))
            .collect();
        Self {
            timers: Mutex::new(timers),
        }
    }

    /// The rows as they are now, by timer id.
    pub fn rows(&self) -> BTreeMap<String, DeviceTimer> {
        self.timers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl DeviceTimerStore for BatchTimers {
    fn load_timers(&self) -> Result<Vec<DeviceTimer>, PortError> {
        Ok(self.rows().into_values().collect())
    }

    fn save_timer(&self, timer: &DeviceTimer) -> Result<(), PortError> {
        // The store holds a number up to i64::MAX. An event with a larger one is
        // skipped, so one bad event cannot hold back the events after it.
        let storable = |value: Option<u64>| value.is_none_or(|value| i64::try_from(value).is_ok());
        if !storable(timer.duration_ms) || !storable(timer.remaining_ms) {
            eprintln!(
                "heem: timer {} skipped: a length the store cannot hold",
                timer.timer_id.0
            );
            return Ok(());
        }
        self.timers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(timer.timer_id.0.clone(), timer.clone());
        Ok(())
    }

    fn remove_timer(&self, timer_id: &TimerId) -> Result<(), PortError> {
        self.timers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&timer_id.0);
        Ok(())
    }
}
