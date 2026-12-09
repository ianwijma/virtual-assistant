//! What the server stores of the timers.

use super::model::{RingRecord, Timer};

/// Everything the [`TimerBook`](super::TimerBook) keeps, for the server to save and load.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimerRecords {
    /// Every timer, alarm and reminder.
    pub timers: Vec<Timer>,
    /// The rings that were sent.
    pub rings: Vec<RingRecord>,
}
