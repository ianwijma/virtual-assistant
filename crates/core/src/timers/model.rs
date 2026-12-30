//! What a timer, an alarm and a reminder are.

use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::NotificationId;

use crate::notifications::schedule::Weekday;

/// A timer's id. An opaque string made by the server.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TimerId(pub String);

/// What kind of thing is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerKind {
    /// Counts down, then rings on a device until stopped.
    Timer,
    /// Rings on a device at a set time until stopped.
    Alarm,
    /// A notification at a set time, routed by the person's rules.
    Reminder,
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

/// Where a timer is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerState {
    /// Waiting for its time.
    Running,
    /// A timer that was paused. It keeps the time left and has no next due time.
    Paused,
    /// Rang, and nobody has stopped it yet.
    Ringing,
    /// Finished.
    Done,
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
    /// The day an alarm or reminder that rings once is due. For one that
    /// repeats, the first day it may ring, when a person chose one.
    pub due_date: Option<CalendarDate>,
    /// The weekdays an alarm or reminder repeats on. Empty: it does not repeat.
    pub repeat_days: Vec<Weekday>,
    /// Where it is in its life.
    pub state: TimerState,
    /// When it rings next. None when it will not ring again.
    pub next_due_at: Option<Timestamp>,
    /// The time left of a paused timer, in milliseconds. None unless paused.
    pub remaining_ms: Option<u64>,
    /// True when it is Done because a device rang it from its own copy and
    /// nobody stopped it. Only then does a finished timer take "+1 minute" or
    /// "Restart" (a reading, see the timers design).
    pub finished_by_device_ring: bool,
    /// False for an alarm that is switched off: it has no next due time and
    /// rings nowhere. True for everything else.
    pub switched_on: bool,
    /// When it was set.
    pub created_at: Timestamp,
    /// When it finished. None while it is not Done. The server keeps it, to
    /// delete a finished timer after a while.
    pub finished_at: Option<Timestamp>,
    /// The local day of the last occurrence that rang with the time and days it has
    /// now. None before that, and after an edit of its time, day or switch. The server
    /// keeps it, so a new time zone does not ring that day again.
    pub last_rang_date: Option<CalendarDate>,
}

impl Timer {
    /// The device a timer or alarm rings on.
    pub fn rings_on(&self) -> &DeviceId {
        self.ring_on.as_ref().unwrap_or(&self.set_on)
    }
}

/// A hand edit of a timer, alarm or reminder. What is given replaces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimerEdit {
    /// The new label.
    pub label: Option<String>,
    /// The new place it rings. Some(None): on the device it was set on.
    pub ring_on: Option<Option<DeviceId>>,
    /// The new length of a timer, in milliseconds.
    pub duration_ms: Option<u64>,
    /// The new time of day of an alarm or reminder, in minutes since midnight.
    pub minute_of_day: Option<u16>,
    /// The day of an alarm or reminder after the edit. The day it already has
    /// changes nothing.
    pub due_date: Option<CalendarDate>,
    /// The new weekdays of an alarm or reminder. Some(empty): it does not repeat.
    pub repeat_days: Option<Vec<Weekday>>,
    /// Switch an alarm on or off.
    pub switched_on: Option<bool>,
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
    /// The day it is due, or the first day a repeating one may ring. None: the
    /// next time of day.
    pub due_date: Option<CalendarDate>,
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
    /// The occurrence it rang for: the time the timer was due.
    pub due_at: Timestamp,
    /// When it rang.
    pub rang_at: Timestamp,
    /// When its notification was settled: acknowledged, or settled by a
    /// device's report or a stop. None while it is open. The record stays
    /// after settling, so the occurrence stays known.
    pub settled_at: Option<Timestamp>,
}

/// One occurrence of a timer that a device rang from its own copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceRingRecord {
    /// The timer that rang.
    pub timer_id: TimerId,
    /// The occurrence it rang for: the time the timer was due.
    pub due_at: Timestamp,
    /// The device that rang it.
    pub device: DeviceId,
    /// When the device rang it.
    pub rang_at: Timestamp,
}

/// A snooze that a device keeps itself, and that the server watches: the
/// occurrence rings elsewhere when that device stays silent at the end of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceSnoozeRecord {
    /// The timer that is snoozed.
    pub timer_id: TimerId,
    /// The occurrence that is snoozed: the time the timer was due.
    pub due_at: Timestamp,
    /// The device that keeps the snooze.
    pub device: DeviceId,
    /// When it rings again.
    pub snoozed_until: Timestamp,
    /// When the server heard of the snooze, which may be after its end.
    pub heard_at: Timestamp,
}
