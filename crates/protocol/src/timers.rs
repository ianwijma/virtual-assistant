//! Timers, alarms and reminders: the events that sync them, and the admin read.
//!
//! The record key of a timer is `timer:{timer_id}`. Times are milliseconds
//! since 1970 UTC.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{DeviceId, PersonId, TimerId, Timestamp, Version};

/// A timer was set.
pub const TIMER_SET: &str = "timer.set";
/// A timer was edited by hand.
pub const TIMER_CHANGED: &str = "timer.changed";
/// A timer was paused.
pub const TIMER_PAUSED: &str = "timer.paused";
/// A paused timer was resumed.
pub const TIMER_RESUMED: &str = "timer.resumed";
/// A timer got one more minute.
pub const TIMER_EXTENDED: &str = "timer.extended";
/// A timer was restarted.
pub const TIMER_RESTARTED: &str = "timer.restarted";
/// A timer rang.
pub const TIMER_RANG: &str = "timer.rang";
/// A ringing timer was stopped.
pub const TIMER_STOPPED: &str = "timer.stopped";
/// A timer was cancelled.
pub const TIMER_CANCELLED: &str = "timer.cancelled";

/// The prefix of every timer event kind.
pub const TIMER_EVENT_PREFIX: &str = "timer.";

/// What a timer record is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TimerKind {
    /// A countdown.
    Timer,
    /// A time of day.
    Alarm,
    /// A reminder.
    Reminder,
}

/// Where a timer is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TimerState {
    /// Counting down to `next_due_at`.
    Running,
    /// Stopped with `remaining_ms` left.
    Paused,
    /// Ringing now.
    Ringing,
    /// Finished.
    Done,
}

impl TimerKind {
    /// The name stored and shown.
    pub fn as_str(self) -> &'static str {
        match self {
            TimerKind::Timer => "timer",
            TimerKind::Alarm => "alarm",
            TimerKind::Reminder => "reminder",
        }
    }

    /// The kind with this name.
    pub fn parse(name: &str) -> Option<TimerKind> {
        match name {
            "timer" => Some(TimerKind::Timer),
            "alarm" => Some(TimerKind::Alarm),
            "reminder" => Some(TimerKind::Reminder),
            _ => None,
        }
    }
}

impl TimerState {
    /// The name stored and shown.
    pub fn as_str(self) -> &'static str {
        match self {
            TimerState::Running => "running",
            TimerState::Paused => "paused",
            TimerState::Ringing => "ringing",
            TimerState::Done => "done",
        }
    }

    /// The state with this name.
    pub fn parse(name: &str) -> Option<TimerState> {
        match name {
            "running" => Some(TimerState::Running),
            "paused" => Some(TimerState::Paused),
            "ringing" => Some(TimerState::Ringing),
            "done" => Some(TimerState::Done),
            _ => None,
        }
    }
}

/// Payload of `timer.set`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerSet {
    /// The new timer.
    pub timer_id: TimerId,
    /// The temporary id a device gave a timer it set while the server could not be reached. The server keeps it beside the real id, so the device can rename its copy (decision 1382).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub temporary_timer_id: Option<String>,
    /// What it is.
    pub timer_kind: TimerKind,
    /// Its label.
    pub label: String,
    /// Whose it is. None for the household.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub owner_person_id: Option<PersonId>,
    /// Who set it, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub set_by_person_id: Option<PersonId>,
    /// The device it was set on.
    pub set_on_device_id: DeviceId,
    /// The device that rings it. None means the device it was set on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ring_on_device_id: Option<DeviceId>,
    /// The length of a timer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
    /// The time of day of an alarm or reminder, in minutes from midnight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minute_of_day: Option<u16>,
    /// The weekdays it repeats on, 0 is Monday.
    pub repeat_weekdays: Vec<u8>,
    /// When it is next due.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
    /// When it was made.
    pub created_at: Timestamp,
}

/// Where a timer rings, in a hand edit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "ring_place_kind", rename_all = "snake_case")]
pub enum TimerRingPlace {
    /// On the device it was set on.
    SetOnDevice,
    /// On another device.
    Device {
        /// That device.
        device_id: DeviceId,
    },
}

/// Payload of `timer.changed`: a hand edit. The fields given replace.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerChanged {
    /// The timer.
    pub timer_id: TimerId,
    /// The new label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    /// The new length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
    /// The new time of day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minute_of_day: Option<u16>,
    /// The new weekdays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repeat_weekdays: Option<Vec<u8>>,
    /// Where it rings from now on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ring_place: Option<TimerRingPlace>,
    /// The new due time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
    /// The new time left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub remaining_ms: Option<u64>,
}

/// Payload of `timer.paused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerPaused {
    /// The timer.
    pub timer_id: TimerId,
    /// The time left.
    #[ts(type = "number")]
    pub remaining_ms: u64,
}

/// Payload of `timer.resumed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerResumed {
    /// The timer.
    pub timer_id: TimerId,
    /// When it is due now.
    pub next_due_at: Timestamp,
}

/// Payload of `timer.extended`: one more minute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerExtended {
    /// The timer.
    pub timer_id: TimerId,
    /// The time added.
    #[ts(type = "number")]
    pub added_ms: u64,
    /// The new due time, for a running or ringing timer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
    /// The new time left, for a paused timer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub remaining_ms: Option<u64>,
}

/// Payload of `timer.restarted`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerRestarted {
    /// The timer.
    pub timer_id: TimerId,
    /// When it is due now.
    pub next_due_at: Timestamp,
}

/// Payload of `timer.rang`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerRang {
    /// The timer.
    pub timer_id: TimerId,
    /// The due time it rang for.
    pub due_at: Timestamp,
    /// The device that rang it, when a device did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rang_on_device_id: Option<DeviceId>,
    /// When it rang.
    pub rang_at: Timestamp,
    /// When a repeating timer is due next. The server fills it in when it stores the
    /// ring: a device does not work out repeats, and takes this one from the event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
}

/// Payload of `timer.stopped`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerStopped {
    /// The timer.
    pub timer_id: TimerId,
    /// The next due time, when it repeats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
}

/// Payload of `timer.cancelled`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerCancelled {
    /// The timer.
    pub timer_id: TimerId,
}

/// Admin to server: list every timer, alarm and reminder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimersList {}

impl Message for TimersList {
    const TYPE: &'static str = "timers.list";
}

/// One timer in the admin read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerEntry {
    /// The timer.
    pub timer_id: TimerId,
    /// What it is.
    pub timer_kind: TimerKind,
    /// Its label.
    pub label: String,
    /// Whose it is. None for the household.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub owner_person_id: Option<PersonId>,
    /// Who set it, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub set_by_person_id: Option<PersonId>,
    /// The device it was set on.
    pub set_on_device_id: DeviceId,
    /// The device that rings it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ring_on_device_id: Option<DeviceId>,
    /// The length of a timer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
    /// The time of day of an alarm or reminder, in minutes from midnight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minute_of_day: Option<u16>,
    /// The weekdays it repeats on, 0 is Monday.
    pub repeat_weekdays: Vec<u8>,
    /// When it is next due.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
    /// When it was made.
    pub created_at: Timestamp,
    /// Where it is in its life.
    pub timer_state: TimerState,
    /// The time left, while paused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub remaining_ms: Option<u64>,
    /// The sequence number of the last event of the record.
    pub timer_version: Version,
}

/// Server to admin: every timer. Answers `timers.list`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimersListed {
    /// The timers, alarms and reminders.
    pub timers: Vec<TimerEntry>,
}

impl Message for TimersListed {
    const TYPE: &'static str = "timers.listed";
}
