//! Client to server commands on a timer.
//!
//! The server works out the times with its own clock. It answers only through
//! the sync, with the matching `timer.*` event. A refused command writes nothing.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::TimerId;

/// Pause a running timer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerPause {
    /// The timer to pause.
    pub timer_id: TimerId,
}

impl Message for TimerPause {
    const TYPE: &'static str = "timers.pause";
}

/// Resume a paused timer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerResume {
    /// The timer to resume.
    pub timer_id: TimerId,
}

impl Message for TimerResume {
    const TYPE: &'static str = "timers.resume";
}

/// Add time to a timer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerExtend {
    /// The timer that gets more time.
    pub timer_id: TimerId,
    /// The time to add, in milliseconds.
    #[ts(type = "number")]
    pub added_ms: u64,
}

impl Message for TimerExtend {
    const TYPE: &'static str = "timers.extend";
}

/// Cancel a timer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerCancel {
    /// The timer to cancel.
    pub timer_id: TimerId,
}

impl Message for TimerCancel {
    const TYPE: &'static str = "timers.cancel";
}

/// Restart a timer at its full length.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerRestart {
    /// The timer to restart.
    pub timer_id: TimerId,
}

impl Message for TimerRestart {
    const TYPE: &'static str = "timers.restart";
}
