//! Timers, alarms and reminders: the event kinds and payloads, and the admin read.
//!
//! The event payloads travel inside `sync.events` as JSON. They are not messages
//! of their own. Only the admin read is a message.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::calendar_date::CalendarDate;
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
/// A device snoozed a ringing timer or alarm from its own copy.
pub const TIMER_SNOOZED_ON_DEVICE: &str = "timer.snoozed_on_device";
/// A device rang a timer or alarm again from its own copy, after its snooze.
pub const TIMER_RANG_AFTER_SNOOZE: &str = "timer.rang_after_snooze";

/// A timer, alarm or reminder was edited by hand.
pub const TIMER_CHANGED: &str = "timer.changed";
/// A running timer was paused.
pub const TIMER_PAUSED: &str = "timer.paused";
/// A paused timer was resumed.
pub const TIMER_RESUMED: &str = "timer.resumed";
/// A timer got more time ("+1 minute").
pub const TIMER_EXTENDED: &str = "timer.extended";
/// A timer was restarted at its full length.
pub const TIMER_RESTARTED: &str = "timer.restarted";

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
    /// A timer that was paused. It keeps the time left and has no next due time.
    Paused,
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
    /// The day an alarm or reminder that rings once is due. For one that
    /// repeats, the first day it may ring, when a person chose one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub due_date: Option<CalendarDate>,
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
    /// The web app that should have rung it from its own copy, but was not
    /// connected or stayed silent, at the first ring or after a snooze. A snooze
    /// it keeps of this occurrence, which has ended by `rang_at`, does not ring
    /// there any more. Absent when the timer does not ring on a web app that
    /// holds its own copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub in_place_of: Option<DeviceId>,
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
    /// True when a person stopped the occurrence, from any device or client.
    /// False for the server's own stop that follows a device's ring report. A
    /// device that holds its own copy ends its ring and snooze of the
    /// occurrence only on a person's stop.
    #[serde(default)]
    pub stopped_by_person: bool,
    /// When the person pressed Stop. The stop may arrive much later, and leaves
    /// a snooze that was made after this moment. Absent on the server's own stop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stopped_at: Option<Timestamp>,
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

/// Payload of `timer.snoozed_on_device`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerSnoozedOnDevice {
    /// The timer that was snoozed.
    pub timer_id: TimerId,
    /// The occurrence that was snoozed: the time it was due.
    pub due_at: Timestamp,
    /// The device that snoozed it.
    pub device: DeviceId,
    /// When it rings again.
    pub snoozed_until: Timestamp,
}

/// Payload of `timer.rang_after_snooze`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerRangAfterSnooze {
    /// The timer that rang again.
    pub timer_id: TimerId,
    /// The occurrence that rang again: the time it was due.
    pub due_at: Timestamp,
    /// The device that rang it.
    pub device: DeviceId,
    /// When it rang again.
    pub rang_at: Timestamp,
}

/// Where an edited timer rings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum TimerRingPlace {
    /// On the device it was set on.
    SetOnDevice,
    /// On another device.
    Device {
        /// The device it rings on.
        device_id: DeviceId,
    },
}

/// Payload of `timer.changed`: a timer edited by hand. Only the fields that
/// changed are present.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerChanged {
    /// The timer that is edited.
    pub timer_id: TimerId,
    /// The new label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    /// The new length of a timer, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub duration_ms: Option<u64>,
    /// The new local time of an alarm or reminder, in minutes since midnight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub minute_of_day: Option<u16>,
    /// The day of an alarm or reminder after the edit, whether or not the edit
    /// changed it. Absent when it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub due_date: Option<CalendarDate>,
    /// The new weekdays it repeats on. Empty: it does not repeat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repeat_days: Option<Vec<Weekday>>,
    /// Where it rings now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ring_on: Option<TimerRingPlace>,
    /// When it rings next after the edit. Absent when it will not ring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
    /// The time left of a paused timer after the edit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub remaining_ms: Option<u64>,
    /// Whether an alarm is switched on. An alarm that is off rings nowhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub switched_on: Option<bool>,
    /// The device that made the change, and when, on its own clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub made_on: Option<TimerMadeOn>,
}

/// The device that made a hand change to a timer, and when it made it, by that
/// device's own clock. A device compares it only with its own clock: a change
/// of its own that is older than a ring or snooze it holds does not end them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerMadeOn {
    /// The device that made the change.
    pub device: DeviceId,
    /// When it made the change, on its own clock.
    pub at: Timestamp,
}

/// Payload of `timer.paused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerPaused {
    /// The timer that is paused.
    pub timer_id: TimerId,
    /// The time left when it was paused, in milliseconds.
    #[ts(type = "number")]
    pub remaining_ms: u64,
    /// The device that made the change, and when, on its own clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub made_on: Option<TimerMadeOn>,
}

/// Payload of `timer.resumed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerResumed {
    /// The timer that is resumed.
    pub timer_id: TimerId,
    /// When it rings now.
    pub next_due_at: Timestamp,
    /// The device that made the change, and when, on its own clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub made_on: Option<TimerMadeOn>,
}

/// Payload of `timer.extended`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerExtended {
    /// The timer that got more time.
    pub timer_id: TimerId,
    /// The time added, in milliseconds.
    #[ts(type = "number")]
    pub added_ms: u64,
    /// When it rings now. Set when the timer is running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub next_due_at: Option<Timestamp>,
    /// The time left. Set when the timer is paused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub remaining_ms: Option<u64>,
    /// The device that made the change, and when, on its own clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub made_on: Option<TimerMadeOn>,
}

/// Payload of `timer.restarted`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimerRestarted {
    /// The timer that is restarted.
    pub timer_id: TimerId,
    /// When it rings now: its full length from the restart.
    pub next_due_at: Timestamp,
    /// The device that made the change, and when, on its own clock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub made_on: Option<TimerMadeOn>,
}

/// Admin to server: read what is set in the household, in names and counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct HouseholdTimersRead {}

impl Message for HouseholdTimersRead {
    const TYPE: &'static str = "timers.household_read";
}

/// One timer with where it is in its life, as a device's own copy gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdTimer {
    /// What was set.
    pub timer: TimerSet,
    /// Where it is in its life.
    pub state: TimerState,
    /// The time left of a paused timer, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub remaining_ms: Option<u64>,
    /// The occurrence that rings on this device now, by the time it was due.
    /// Only the device's own copy fills it: Stop and Snooze name it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rang_due_at: Option<Timestamp>,
    /// When a snoozed occurrence rings again. Only the device's own copy
    /// fills it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub snoozed_until: Option<Timestamp>,
    /// Whether an alarm is switched on. False: it rings nowhere and shows as
    /// "Off". Every other timer is on.
    #[serde(default = "switched_on_by_default")]
    pub switched_on: bool,
}

fn switched_on_by_default() -> bool {
    true
}

/// A timer, an alarm or a household reminder by name, for the admin panel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdTimerName {
    /// Its id.
    pub timer_id: TimerId,
    /// What kind it is.
    pub kind: TimerKind,
    /// What it is called. May be empty.
    pub label: String,
    /// The person who set it, when known. Never present for a reminder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub set_by: Option<PersonId>,
    /// False for an alarm that is off: switched off, or it rang once.
    pub switched_on: bool,
}

/// How many reminders a person has. What they say is not told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PersonReminderCount {
    /// The person who set them.
    pub person: PersonId,
    /// How many are still to come, or wait for an answer.
    pub reminder_count: u32,
}

/// Server to admin: what is set, in names and counts. Answers
/// `timers.household_read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdTimers {
    /// Every timer and alarm, and the reminders set when nobody was
    /// recognised. A finished timer or reminder is left out.
    pub timers: Vec<HouseholdTimerName>,
    /// The reminders of each person who has any.
    pub reminder_counts: Vec<PersonReminderCount>,
}

impl Message for HouseholdTimers {
    const TYPE: &'static str = "timers.household";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn household_timer_round_trip() {
        let held = HouseholdTimer {
            timer: TimerSet {
                timer_id: TimerId("t1".into()),
                kind: TimerKind::Alarm,
                label: "wake".into(),
                set_by: Some(PersonId("p1".into())),
                set_on: DeviceId("d1".into()),
                ring_on: Some(DeviceId("d1".into())),
                duration_ms: None,
                minute_of_day: Some(420),
                due_date: "2027-01-15".parse().ok(),
                repeat_days: vec![Weekday::Monday, Weekday::Friday],
                started_at: None,
                next_due_at: Some(Timestamp(9)),
            },
            state: TimerState::Running,
            remaining_ms: None,
            rang_due_at: None,
            switched_on: true,
            snoozed_until: None,
        };
        let json = serde_json::to_string(&held).unwrap();
        assert_eq!(serde_json::from_str::<HouseholdTimer>(&json).unwrap(), held);
        assert!(json.contains(r#""due_date":"2027-01-15","repeat_days":["monday","friday"]"#));
    }
}
