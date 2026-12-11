//! Timers, alarms and reminders: the event kinds and payloads, and the admin read.
//!
//! The event payloads travel inside `sync.events` as JSON. They are not messages
//! of their own. Only the admin read is a message.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{DeviceId, PersonId, TimerId, Timestamp};
use crate::notifications::NotificationId;

/// A timer, alarm or reminder was set.
pub const TIMER_SET: &str = "timer.set";
/// A timer, alarm or reminder was cancelled.
pub const TIMER_CANCELLED: &str = "timer.cancelled";
/// A timer, alarm or reminder rang.
pub const TIMER_RANG: &str = "timer.rang";
/// A ringing timer or alarm was stopped.
pub const TIMER_STOPPED: &str = "timer.stopped";
/// A device rang a timer or alarm from its own copy.
pub const TIMER_RANG_ON_DEVICE: &str = "timer.rang_on_device";

/// The prefix of every timer event kind.
pub const TIMER_EVENT_PREFIX: &str = "timer.";

/// What kind of timer is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TimerKind {
    /// Counts down, then rings on a device until stopped.
    Timer,
    /// Rings on a device at a set time until stopped.
    Alarm,
    /// A notification at a set time, routed by the person's rules.
    Reminder,
}

/// Where a timer is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum TimerState {
    /// Waiting for its time.
    Running,
    /// Rang, and nobody has stopped it yet.
    Ringing,
    /// Finished.
    Done,
}

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
    /// Sunday.
    Sunday,
}

/// Payload of `timer.set`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerSet {
    /// The new timer.
    pub timer_id: TimerId,
    /// What kind it is.
    pub kind: TimerKind,
    /// What it is called. May be empty.
    pub label: String,
    /// The person who set it, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub set_by: Option<PersonId>,
    /// The device it was set on.
    pub set_on: DeviceId,
    /// The device it rings on. Absent for a reminder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ring_on: Option<DeviceId>,
    /// How long a timer counts down, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
    /// The local time of an alarm or reminder, in minutes since midnight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minute_of_day: Option<u16>,
    /// The weekdays it repeats on. Empty: it does not repeat.
    #[serde(default)]
    pub repeat_days: Vec<Weekday>,
    /// When a device started the countdown. Set for a duration timer a device made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub started_at: Option<Timestamp>,
    /// When it rings next. Absent when it will not ring again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
}

/// Payload of `timer.cancelled`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerCancelled {
    /// The timer that is cancelled.
    pub timer_id: TimerId,
}

/// Payload of `timer.rang`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerRang {
    /// The timer that rang.
    pub timer_id: TimerId,
    /// The occurrence that rang: the time it was due.
    pub due_at: Timestamp,
    /// The notification the ring made.
    pub notification_id: NotificationId,
    /// When it rang.
    pub rang_at: Timestamp,
    /// The timer's next occurrence after this one, as the server reckons it with
    /// the household's calendar. Absent when it will not ring again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
}

/// Payload of `timer.stopped`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerStopped {
    /// The timer that is stopped.
    pub timer_id: TimerId,
    /// The occurrence that is stopped: the time it was due.
    pub due_at: Timestamp,
    /// The timer's next occurrence after this one, as the server reckons it with
    /// the household's calendar. Absent when it will not ring again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
}

/// Payload of `timer.rang_on_device`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerRangOnDevice {
    /// The timer that rang.
    pub timer_id: TimerId,
    /// The occurrence that rang: the time it was due.
    pub due_at: Timestamp,
    /// The device that rang it.
    pub device: DeviceId,
    /// When it rang.
    pub rang_at: Timestamp,
}

/// Admin to server: read every timer, alarm and reminder of the household and of
/// every person. Private reminders are included.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct HouseholdTimersRead {}

impl Message for HouseholdTimersRead {
    const TYPE: &'static str = "timers.household_read";
}

/// One timer with where it is in its life, as the admin panel shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdTimer {
    /// What was set.
    pub timer: TimerSet,
    /// Where it is in its life.
    pub state: TimerState,
}

/// Server to admin: every timer. Answers `timers.household_read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdTimers {
    /// The timers, alarms and reminders.
    pub timers: Vec<HouseholdTimer>,
}

impl Message for HouseholdTimers {
    const TYPE: &'static str = "timers.household";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn household_timers_round_trip() {
        let reply = HouseholdTimers {
            timers: vec![HouseholdTimer {
                timer: TimerSet {
                    timer_id: TimerId("t1".into()),
                    kind: TimerKind::Alarm,
                    label: "wake".into(),
                    set_by: Some(PersonId("p1".into())),
                    set_on: DeviceId("d1".into()),
                    ring_on: Some(DeviceId("d1".into())),
                    duration_ms: None,
                    minute_of_day: Some(420),
                    repeat_days: vec![Weekday::Monday, Weekday::Friday],
                    started_at: None,
                    next_due_at: Some(Timestamp(9)),
                },
                state: TimerState::Running,
            }],
        };
        let json = serde_json::to_string(&reply).unwrap();
        assert_eq!(
            serde_json::from_str::<HouseholdTimers>(&json).unwrap(),
            reply
        );
        assert!(json.contains(r#""repeat_days":["monday","friday"]"#));
    }
}
