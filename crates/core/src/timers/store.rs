//! The device's own copy of the timers, alarms and reminders.
//!
//! The platform backs [`DeviceTimerStore`] with a table of its own (SQLite on
//! Tauri). The rows follow the synced `timer.*` events, plus the changes the
//! device made itself that the server has not answered yet.

use std::collections::BTreeMap;
use std::sync::Mutex;

use heem_protocol::ids::{DeviceId, PersonId, TimerId, Timestamp, Version};
use heem_protocol::timers::{TimerKind, TimerState};

use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// A timer, alarm or reminder as the device keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceTimer {
    /// The timer's id: the real one, or the temporary one until the server answers.
    pub timer_id: TimerId,
    /// A countdown, an alarm or a reminder.
    pub timer_kind: TimerKind,
    /// What the timer is called. Empty when it has no name.
    pub label: String,
    /// The person it belongs to. `None`: the household.
    pub owner_person_id: Option<PersonId>,
    /// The person who set it.
    pub set_by_person_id: Option<PersonId>,
    /// The device it was set on.
    pub set_on_device_id: DeviceId,
    /// The device that rings. `None`: the device it was set on.
    pub ring_on_device_id: Option<DeviceId>,
    /// The length of a countdown, in milliseconds.
    pub duration_ms: Option<u64>,
    /// The time of day of an alarm or reminder, in minutes after midnight.
    pub minute_of_day: Option<u16>,
    /// The weekdays it repeats on, 0 to 6, in order. Empty: it does not repeat.
    pub repeat_weekdays: Vec<u8>,
    /// Where the timer is in its life.
    pub timer_state: TimerState,
    /// When it rings next. `None` while paused.
    pub next_due_at: Option<Timestamp>,
    /// The time left while it is paused.
    pub remaining_ms: Option<u64>,
    /// The due this device already rang itself, so the ring is not repeated.
    pub rang_here_for_due_at: Option<Timestamp>,
    /// The position in the log of the last event about the timer. 0 while not yet sent.
    pub timer_version: Version,
    /// When it was set.
    pub created_at: Timestamp,
}

/// The timers on the device.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait DeviceTimerStore: SendOutsideWasm + SyncOutsideWasm {
    /// Save a timer with its repeat days, or replace the one with the same id.
    async fn put(&self, timer: DeviceTimer) -> Result<(), PortError>;
    /// One timer; `None` when the device holds none with this id.
    async fn get(&self, timer_id: &TimerId) -> Result<Option<DeviceTimer>, PortError>;
    /// Every timer, in the order of their ids.
    async fn all(&self) -> Result<Vec<DeviceTimer>, PortError>;
    /// Take a timer out. An id the device does not hold is ignored.
    async fn remove(&self, timer_id: &TimerId) -> Result<(), PortError>;
    /// Give a timer another id, its repeat days with it. Fails when `from` is
    /// not held or `to` already is.
    async fn rename(&self, from: &TimerId, to: &TimerId) -> Result<(), PortError>;
}

/// [`DeviceTimerStore`] kept in memory, for tests and fakes.
#[derive(Default)]
pub struct MemoryDeviceTimerStore {
    timers: Mutex<BTreeMap<String, DeviceTimer>>,
}

impl MemoryDeviceTimerStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl DeviceTimerStore for MemoryDeviceTimerStore {
    async fn put(&self, mut timer: DeviceTimer) -> Result<(), PortError> {
        timer.repeat_weekdays.sort_unstable();
        timer.repeat_weekdays.dedup();
        self.timers
            .lock()
            .unwrap()
            .insert(timer.timer_id.0.clone(), timer);
        Ok(())
    }

    async fn get(&self, timer_id: &TimerId) -> Result<Option<DeviceTimer>, PortError> {
        Ok(self.timers.lock().unwrap().get(&timer_id.0).cloned())
    }

    async fn all(&self) -> Result<Vec<DeviceTimer>, PortError> {
        Ok(self.timers.lock().unwrap().values().cloned().collect())
    }

    async fn remove(&self, timer_id: &TimerId) -> Result<(), PortError> {
        self.timers.lock().unwrap().remove(&timer_id.0);
        Ok(())
    }

    async fn rename(&self, from: &TimerId, to: &TimerId) -> Result<(), PortError> {
        if from == to {
            return Ok(());
        }
        let mut timers = self.timers.lock().unwrap();
        if timers.contains_key(&to.0) {
            return Err(PortError::refused("device timers: the new id is taken"));
        }
        let mut timer = timers
            .remove(&from.0)
            .ok_or_else(|| PortError::not_found("device timers: no timer with that id"))?;
        timer.timer_id = to.clone();
        timers.insert(to.0.clone(), timer);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::*;

    fn timer(id: &str, days: Vec<u8>) -> DeviceTimer {
        DeviceTimer {
            timer_id: TimerId(id.to_string()),
            timer_kind: TimerKind::Alarm,
            label: "wake".to_string(),
            owner_person_id: None,
            set_by_person_id: None,
            set_on_device_id: DeviceId("d1".to_string()),
            ring_on_device_id: None,
            duration_ms: None,
            minute_of_day: Some(420),
            repeat_weekdays: days,
            timer_state: TimerState::Running,
            next_due_at: Some(Timestamp(10)),
            remaining_ms: None,
            rang_here_for_due_at: None,
            timer_version: Version(0),
            created_at: Timestamp(1),
        }
    }

    #[test]
    fn rename_keeps_the_repeat_days_and_remove_forgets() {
        block_on(async {
            let store = MemoryDeviceTimerStore::new();
            store.put(timer("temp-1", vec![4, 1])).await.unwrap();
            let (from, to) = (TimerId("temp-1".to_string()), TimerId("real-1".to_string()));
            store.rename(&from, &to).await.unwrap();
            assert_eq!(store.get(&from).await.unwrap(), None);
            let renamed = store.get(&to).await.unwrap().unwrap();
            assert_eq!(renamed.repeat_weekdays, vec![1, 4]);
            store.rename(&to, &to).await.unwrap();
            assert!(store.get(&to).await.unwrap().is_some());
            store.remove(&to).await.unwrap();
            assert!(store.all().await.unwrap().is_empty());
        });
    }
}
