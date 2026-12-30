//! What the server stores of the timers.

use super::model::{DeviceRingRecord, DeviceSnoozeRecord, RingRecord, Timer};

/// Everything the [`TimerBook`](super::TimerBook) keeps, for the server to save and load.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimerRecords {
    /// Every timer, alarm and reminder.
    pub timers: Vec<Timer>,
    /// The rings that were sent.
    pub rings: Vec<RingRecord>,
    /// The occurrences that devices rang from their own copy.
    pub device_rings: Vec<DeviceRingRecord>,
    /// The snoozes that web apps keep, until each is over.
    pub device_snoozes: Vec<DeviceSnoozeRecord>,
}
