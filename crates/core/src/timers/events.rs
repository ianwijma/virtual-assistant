//! The events of timers, alarms and reminders: their record keys, the log they belong
//! to, the payloads built from a change of the book, and the rules that apply an event.

use heem_protocol::ids::{LogId, PersonId, TimerId as WireTimerId, Timestamp, Version};
pub use heem_protocol::timers::TIMER_EVENT_PREFIX;
use heem_protocol::timers::{
    TIMER_CANCELLED, TIMER_CHANGED, TIMER_EXTENDED, TIMER_PAUSED, TIMER_RANG, TIMER_RESTARTED,
    TIMER_RESUMED, TIMER_SET, TIMER_STOPPED, TimerCancelled, TimerChanged, TimerEntry,
    TimerExtended, TimerPaused, TimerRang, TimerRestarted, TimerResumed, TimerSet, TimerStopped,
};
use heem_protocol::timers::{TimerKind as WireKind, TimerState as WireState};

use crate::lists::valid_id;
use crate::notifications::schedule::{LocalCalendar, Weekday};

use super::book::{
    TimerError, edit_timer, extend_timer, pause_timer, rang_timer, restart_timer, resume_timer,
    stop_timer,
};
use super::model::{NewTimer, Timer, TimerEdit, TimerId, TimerKind, TimerState};
use super::schedule::first_due;

const WEEKDAYS: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

/// The weekday of a number, 0 is Monday.
pub fn weekday_from_number(number: u8) -> Option<Weekday> {
    WEEKDAYS.get(usize::from(number)).copied()
}

/// The number of a weekday, 0 is Monday.
pub fn weekday_number(day: Weekday) -> u8 {
    WEEKDAYS.iter().position(|d| *d == day).unwrap_or(0) as u8
}

/// The record key of a timer.
pub fn timer_key(id: &str) -> String {
    format!("timer:{id}")
}

/// The timer id a record key names. None when the key is not a timer key.
pub fn key_timer_id(record_key: &str) -> Option<&str> {
    record_key.strip_prefix("timer:").filter(|id| valid_id(id))
}

/// Whose a timer is: the person who set a reminder. A timer, an alarm and a reminder
/// nobody set belong to the household.
pub fn owner_of(timer: &Timer) -> Option<PersonId> {
    match timer.kind {
        TimerKind::Reminder => timer.set_by.clone(),
        _ => None,
    }
}

/// The log a timer lives in: the household's, or its owner's.
pub fn log_of(timer: &Timer) -> LogId {
    match owner_of(timer) {
        Some(person) => LogId::Person(person),
        None => LogId::Household,
    }
}

fn wire_kind(kind: TimerKind) -> WireKind {
    match kind {
        TimerKind::Timer => WireKind::Timer,
        TimerKind::Alarm => WireKind::Alarm,
        TimerKind::Reminder => WireKind::Reminder,
    }
}

fn kind_from_wire(kind: WireKind) -> TimerKind {
    match kind {
        WireKind::Timer => TimerKind::Timer,
        WireKind::Alarm => TimerKind::Alarm,
        WireKind::Reminder => TimerKind::Reminder,
    }
}

fn wire_state(state: TimerState) -> WireState {
    match state {
        TimerState::Running => WireState::Running,
        TimerState::Paused => WireState::Paused,
        TimerState::Ringing => WireState::Ringing,
        TimerState::Done => WireState::Done,
    }
}

fn weekday_numbers(days: &[Weekday]) -> Vec<u8> {
    let mut numbers: Vec<u8> = days.iter().map(|day| weekday_number(*day)).collect();
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

fn weekdays_from_numbers(numbers: &[u8]) -> Result<Vec<Weekday>, TimerError> {
    numbers
        .iter()
        .map(|number| {
            weekday_from_number(*number)
                .ok_or_else(|| TimerError::Invalid("a weekday is 0 to 6".into()))
        })
        .collect()
}

/// The `timer.set` payload of a timer. `temporary_timer_id` is the id a device gave it.
pub fn set_payload(timer: &Timer, temporary_timer_id: Option<String>) -> TimerSet {
    TimerSet {
        timer_id: WireTimerId(timer.id.0.clone()),
        temporary_timer_id,
        timer_kind: wire_kind(timer.kind),
        label: timer.label.clone(),
        owner_person_id: owner_of(timer),
        set_by_person_id: timer.set_by.clone(),
        set_on_device_id: timer.set_on.clone(),
        ring_on_device_id: timer.ring_on.clone(),
        duration_ms: timer.duration_ms,
        minute_of_day: timer.minute_of_day,
        repeat_weekdays: weekday_numbers(&timer.repeat_days),
        next_due_at: timer.next_due_at,
        created_at: timer.created_at,
    }
}

/// A timer as the admin read and a refusal show it. `version` is the sequence number of
/// its last event.
pub fn entry(timer: &Timer, version: Version) -> TimerEntry {
    TimerEntry {
        timer_id: WireTimerId(timer.id.0.clone()),
        timer_kind: wire_kind(timer.kind),
        label: timer.label.clone(),
        owner_person_id: owner_of(timer),
        set_by_person_id: timer.set_by.clone(),
        set_on_device_id: timer.set_on.clone(),
        ring_on_device_id: timer.ring_on.clone(),
        duration_ms: timer.duration_ms,
        minute_of_day: timer.minute_of_day,
        repeat_weekdays: weekday_numbers(&timer.repeat_days),
        next_due_at: timer.next_due_at,
        created_at: timer.created_at,
        timer_state: wire_state(timer.state),
        remaining_ms: timer.remaining_ms,
        timer_version: version,
    }
}

/// A timer event, parsed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimerEvent {
    /// `timer.set`.
    Set(TimerSet),
    /// `timer.changed`.
    Changed(TimerChanged),
    /// `timer.paused`.
    Paused(TimerPaused),
    /// `timer.resumed`.
    Resumed(TimerResumed),
    /// `timer.extended`.
    Extended(TimerExtended),
    /// `timer.restarted`.
    Restarted(TimerRestarted),
    /// `timer.rang`.
    Rang(TimerRang),
    /// `timer.stopped`.
    Stopped(TimerStopped),
    /// `timer.cancelled`.
    Cancelled(TimerCancelled),
}

impl TimerEvent {
    /// Parse the data of an event of this kind. None when the kind is not a timer kind
    /// or the data does not fit it.
    pub fn parse(kind: &str, data: &serde_json::Value) -> Option<TimerEvent> {
        fn from<T: serde::de::DeserializeOwned>(data: &serde_json::Value) -> Option<T> {
            serde_json::from_value(data.clone()).ok()
        }
        Some(match kind {
            TIMER_SET => TimerEvent::Set(from(data)?),
            TIMER_CHANGED => TimerEvent::Changed(from(data)?),
            TIMER_PAUSED => TimerEvent::Paused(from(data)?),
            TIMER_RESUMED => TimerEvent::Resumed(from(data)?),
            TIMER_EXTENDED => TimerEvent::Extended(from(data)?),
            TIMER_RESTARTED => TimerEvent::Restarted(from(data)?),
            TIMER_RANG => TimerEvent::Rang(from(data)?),
            TIMER_STOPPED => TimerEvent::Stopped(from(data)?),
            TIMER_CANCELLED => TimerEvent::Cancelled(from(data)?),
            _ => return None,
        })
    }

    /// The kind word of the event.
    pub fn kind(&self) -> &'static str {
        match self {
            TimerEvent::Set(_) => TIMER_SET,
            TimerEvent::Changed(_) => TIMER_CHANGED,
            TimerEvent::Paused(_) => TIMER_PAUSED,
            TimerEvent::Resumed(_) => TIMER_RESUMED,
            TimerEvent::Extended(_) => TIMER_EXTENDED,
            TimerEvent::Restarted(_) => TIMER_RESTARTED,
            TimerEvent::Rang(_) => TIMER_RANG,
            TimerEvent::Stopped(_) => TIMER_STOPPED,
            TimerEvent::Cancelled(_) => TIMER_CANCELLED,
        }
    }

    /// The timer the event is about.
    pub fn timer_id(&self) -> &str {
        match self {
            TimerEvent::Set(data) => &data.timer_id.0,
            TimerEvent::Changed(data) => &data.timer_id.0,
            TimerEvent::Paused(data) => &data.timer_id.0,
            TimerEvent::Resumed(data) => &data.timer_id.0,
            TimerEvent::Extended(data) => &data.timer_id.0,
            TimerEvent::Restarted(data) => &data.timer_id.0,
            TimerEvent::Rang(data) => &data.timer_id.0,
            TimerEvent::Stopped(data) => &data.timer_id.0,
            TimerEvent::Cancelled(data) => &data.timer_id.0,
        }
    }

    /// Name another timer: the same event about `id`.
    pub fn with_timer_id(mut self, id: &str) -> TimerEvent {
        let id = WireTimerId(id.to_owned());
        match &mut self {
            TimerEvent::Set(data) => data.timer_id = id,
            TimerEvent::Changed(data) => data.timer_id = id,
            TimerEvent::Paused(data) => data.timer_id = id,
            TimerEvent::Resumed(data) => data.timer_id = id,
            TimerEvent::Extended(data) => data.timer_id = id,
            TimerEvent::Restarted(data) => data.timer_id = id,
            TimerEvent::Rang(data) => data.timer_id = id,
            TimerEvent::Stopped(data) => data.timer_id = id,
            TimerEvent::Cancelled(data) => data.timer_id = id,
        }
        self
    }

    /// The data of the event, as it goes into the log.
    pub fn data(&self) -> serde_json::Value {
        let value = match self {
            TimerEvent::Set(data) => serde_json::to_value(data),
            TimerEvent::Changed(data) => serde_json::to_value(data),
            TimerEvent::Paused(data) => serde_json::to_value(data),
            TimerEvent::Resumed(data) => serde_json::to_value(data),
            TimerEvent::Extended(data) => serde_json::to_value(data),
            TimerEvent::Restarted(data) => serde_json::to_value(data),
            TimerEvent::Rang(data) => serde_json::to_value(data),
            TimerEvent::Stopped(data) => serde_json::to_value(data),
            TimerEvent::Cancelled(data) => serde_json::to_value(data),
        };
        value.unwrap_or(serde_json::Value::Null)
    }
}

/// The `timer.rang` event for the due time a timer rang for.
pub fn rang_event(timer: &Timer, due_at: Timestamp, rang_at: Timestamp) -> TimerEvent {
    TimerEvent::Rang(TimerRang {
        timer_id: WireTimerId(timer.id.0.clone()),
        due_at,
        rang_on_device_id: None,
        rang_at,
    })
}

/// The `timer.stopped` event of a timer, with its next due time when it repeats.
pub fn stopped_event(id: &TimerId, next_due_at: Option<Timestamp>) -> TimerEvent {
    TimerEvent::Stopped(TimerStopped {
        timer_id: WireTimerId(id.0.clone()),
        next_due_at,
    })
}

/// The `timer.cancelled` event of a timer.
pub fn cancelled_event(id: &TimerId) -> TimerEvent {
    TimerEvent::Cancelled(TimerCancelled {
        timer_id: WireTimerId(id.0.clone()),
    })
}

/// What an event is applied in: the log it is in, and the server's time and calendar for
/// what the device did not work out.
pub struct ApplyContext<'a> {
    /// The log the event is in.
    pub log: &'a LogId,
    /// Now.
    pub now: Timestamp,
    /// The household's calendar.
    pub calendar: &'a dyn LocalCalendar,
}

/// The timer a `timer.set` event makes.
fn timer_from_set(set: &TimerSet, context: &ApplyContext<'_>) -> Result<Timer, TimerError> {
    let kind = kind_from_wire(set.timer_kind);
    let repeat_days = if kind == TimerKind::Timer {
        Vec::new()
    } else {
        weekdays_from_numbers(&set.repeat_weekdays)?
    };
    let new = NewTimer {
        kind,
        label: String::new(),
        duration_ms: set.duration_ms,
        minute_of_day: set.minute_of_day,
        repeat_days: repeat_days.clone(),
        ring_on: None,
    };
    match kind {
        TimerKind::Timer => {
            if set.duration_ms.is_none_or(|ms| ms == 0) {
                return Err(TimerError::Invalid("a timer needs a duration".into()));
            }
        }
        TimerKind::Alarm | TimerKind::Reminder => {
            if set.minute_of_day.is_none_or(|minute| minute >= 1440) {
                return Err(TimerError::Invalid(
                    "an alarm or reminder needs a time of day".into(),
                ));
            }
        }
    }
    let next_due_at = match set.next_due_at {
        Some(due) => due,
        None => first_due(&new, context.now, context.calendar)?,
    };
    let set_by = set.set_by_person_id.clone().or_else(|| {
        // A private reminder is its owner's.
        (kind == TimerKind::Reminder)
            .then(|| set.owner_person_id.clone())
            .flatten()
    });
    let timer = Timer {
        id: TimerId(set.timer_id.0.clone()),
        kind,
        label: set.label.clone(),
        set_by,
        set_on: set.set_on_device_id.clone(),
        ring_on: if kind == TimerKind::Reminder {
            None
        } else {
            set.ring_on_device_id.clone()
        },
        duration_ms: set.duration_ms.filter(|_| kind == TimerKind::Timer),
        minute_of_day: set.minute_of_day.filter(|_| kind != TimerKind::Timer),
        repeat_days,
        state: TimerState::Running,
        next_due_at: Some(next_due_at),
        remaining_ms: None,
        created_at: set.created_at,
    };
    // A reminder is in its owner's log, anything else in the household's.
    if &log_of(&timer) != context.log {
        return Err(TimerError::Invalid(
            "a private reminder is in its owner's log, everything else in the household's".into(),
        ));
    }
    Ok(timer)
}

fn missing() -> TimerError {
    TimerError::NotFound
}

/// Apply an event to a timer: `current` is the timer as it stands, None when there is
/// none. Returns the timer after it, or None when the event removed it. What the event
/// carries (a due time, the time left) is taken as it is; what it leaves out is worked
/// out from the server's time. An event the state does not allow is an error.
pub fn apply(
    current: Option<Timer>,
    event: &TimerEvent,
    context: &ApplyContext<'_>,
) -> Result<Option<Timer>, TimerError> {
    if let TimerEvent::Set(set) = event {
        if current.is_some() {
            return Err(TimerError::Invalid("there is a timer with this id".into()));
        }
        return Ok(Some(timer_from_set(set, context)?));
    }
    let mut timer = current.ok_or_else(missing)?;
    let now = context.now;
    match event {
        TimerEvent::Set(_) => unreachable!("handled above"),
        TimerEvent::Changed(changed) => {
            let edit = TimerEdit {
                label: changed.label.clone(),
                ring_on: changed.ring_on_device_id.clone(),
                duration_ms: changed.duration_ms,
                minute_of_day: changed.minute_of_day,
                repeat_days: changed
                    .repeat_weekdays
                    .as_deref()
                    .map(weekdays_from_numbers)
                    .transpose()?,
            };
            edit_timer(
                &mut timer,
                &edit,
                changed.next_due_at,
                changed.remaining_ms,
                now,
                context.calendar,
            )?;
        }
        TimerEvent::Paused(paused) => pause_timer(&mut timer, Some(paused.remaining_ms), now)?,
        TimerEvent::Resumed(resumed) => resume_timer(&mut timer, Some(resumed.next_due_at), now)?,
        TimerEvent::Extended(extended) => {
            extend_timer(&mut timer, extended.next_due_at, extended.remaining_ms, now)?
        }
        TimerEvent::Restarted(restarted) => {
            restart_timer(&mut timer, Some(restarted.next_due_at), now)?
        }
        TimerEvent::Rang(rang) => rang_timer(&mut timer, rang.due_at)?,
        TimerEvent::Stopped(stopped) => stop_timer(&mut timer, stopped.next_due_at)?,
        TimerEvent::Cancelled(_) => return Ok(None),
    }
    Ok(Some(timer))
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::{DeviceId, PersonId};

    use super::*;
    use crate::notifications::schedule::FixedOffsetCalendar;

    fn timer() -> Timer {
        Timer {
            id: TimerId("t1".into()),
            kind: TimerKind::Timer,
            label: "Eggs".into(),
            set_by: Some(PersonId("ann".into())),
            set_on: DeviceId("kitchen".into()),
            ring_on: Some(DeviceId("kitchen".into())),
            duration_ms: Some(60_000),
            minute_of_day: None,
            repeat_days: Vec::new(),
            state: TimerState::Running,
            next_due_at: Some(Timestamp(60_000)),
            remaining_ms: None,
            created_at: Timestamp(0),
        }
    }

    #[test]
    fn a_set_event_makes_back_the_timer_and_the_key_names_it() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let made = timer();
        let event = TimerEvent::Set(set_payload(&made, None));
        let parsed = TimerEvent::parse(event.kind(), &event.data()).unwrap();
        assert_eq!(parsed, event);
        let context = ApplyContext {
            log: &LogId::Household,
            now: Timestamp(0),
            calendar: &cal,
        };
        assert_eq!(apply(None, &parsed, &context).unwrap(), Some(made));
        assert_eq!(key_timer_id(&timer_key("t1")), Some("t1"));
        assert_eq!(key_timer_id("list:t1"), None);
    }

    #[test]
    fn a_reminder_with_a_setter_is_in_that_persons_log() {
        let mut reminder = timer();
        reminder.kind = TimerKind::Reminder;
        assert_eq!(log_of(&reminder), LogId::Person(PersonId("ann".into())));
        reminder.set_by = None;
        assert_eq!(log_of(&reminder), LogId::Household);
        assert_eq!(log_of(&timer()), LogId::Household);
    }
}
