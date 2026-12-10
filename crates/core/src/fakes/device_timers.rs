use std::sync::Mutex;

use crate::ports::PortError;
use crate::timers::device::{DeviceTimer, DeviceTimerStore};
use crate::timers::model::TimerId;

/// A [`DeviceTimerStore`] in memory. For tests only, never the store of a running device.
#[derive(Default)]
pub struct MemoryDeviceTimerStore {
    timers: Mutex<Vec<DeviceTimer>>,
}

impl MemoryDeviceTimerStore {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }
}

impl DeviceTimerStore for MemoryDeviceTimerStore {
    fn load_timers(&self) -> Result<Vec<DeviceTimer>, PortError> {
        Ok(self.timers.lock().unwrap().clone())
    }

    fn save_timer(&self, timer: &DeviceTimer) -> Result<(), PortError> {
        let mut timers = self.timers.lock().unwrap();
        match timers.iter_mut().find(|row| row.timer_id == timer.timer_id) {
            Some(row) => *row = timer.clone(),
            None => timers.push(timer.clone()),
        }
        Ok(())
    }

    fn remove_timer(&self, timer_id: &TimerId) -> Result<(), PortError> {
        self.timers
            .lock()
            .unwrap()
            .retain(|row| &row.timer_id != timer_id);
        Ok(())
    }
}
