//! What a timer, an alarm and a reminder are.

use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::NotificationId;

use crate::notifications::schedule::Weekday;

// A timer's id, its kind and its state are the protocol's: one type for the wire and the core.
pub use heem_protocol::ids::TimerId;
pub use heem_protocol::timers::{TimerKind, TimerState};

/// A timer, alarm or reminder.
#[derive(Clone, Debug, PartialEq)]
pub struct Timer {
    /// Its id.
    pub id: TimerId,
    /// What kind it is.
    pub kind: TimerKind,
    /// What it is called. May be empty.
    pub label: String,
    /// The person who set it, when known.
    pub set_by: Option<PersonId>,
    /// The device it was set on.
    pub set_on: DeviceId,
    /// The device it rings on. None for a reminder.
    pub ring_on: Option<DeviceId>,
    /// How long a timer counts down, in milliseconds.
    pub duration_ms: Option<u64>,
    /// The local time of an alarm or reminder, in minutes since midnight.
    pub minute_of_day: Option<u16>,
    /// The weekdays an alarm or reminder repeats on. Empty: it does not repeat.
    pub repeat_days: Vec<Weekday>,
    /// Where it is in its life.
    pub state: TimerState,
    /// When it rings next. None when it will not ring again.
    pub next_due_at: Option<Timestamp>,
    /// The time left of a paused timer, in milliseconds. None otherwise.
    pub remaining_ms: Option<u64>,
    /// When it was set.
    pub created_at: Timestamp,
}

/// A hand edit of a timer, alarm or reminder. What is given replaces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimerEdit {
    /// The new label.
    pub label: Option<String>,
    /// The new place it rings. Some(None): on the device it was set on.
    pub ring_on: Option<Option<DeviceId>>,
    /// The new length of a timer.
    pub duration_ms: Option<u64>,
    /// The new time of day of an alarm or reminder.
    pub minute_of_day: Option<u16>,
    /// The new weekdays of an alarm or reminder. Some(empty): it does not repeat.
    pub repeat_days: Option<Vec<Weekday>>,
}

/// What a tool asks for, parsed.
#[derive(Clone, Debug, PartialEq)]
pub struct NewTimer {
    /// What kind to set.
    pub kind: TimerKind,
    /// What it is called.
    pub label: String,
    /// How long a timer counts down, in milliseconds.
    pub duration_ms: Option<u64>,
    /// The local time of an alarm or reminder, in minutes since midnight.
    pub minute_of_day: Option<u16>,
    /// The weekdays it repeats on. Empty: it does not repeat.
    pub repeat_days: Vec<Weekday>,
    /// The device to ring on, as a name or an id. None: where it was set.
    pub ring_on: Option<DeviceId>,
}

/// One ring of a timer: the notification that was sent.
#[derive(Clone, Debug, PartialEq)]
pub struct RingRecord {
    /// The timer that rang.
    pub timer_id: TimerId,
    /// The notification that carried the ring.
    pub notification_id: NotificationId,
    /// The device it was sent to. None when it went to a person.
    pub device: Option<DeviceId>,
    /// When it rang.
    pub rang_at: Timestamp,
    /// The due time this ring was for.
    pub due_at: Timestamp,
}
