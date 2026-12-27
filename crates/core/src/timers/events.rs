//! The timers as log events: record keys, payloads and the timer a payload makes.

use heem_protocol::ids::{LogId, Timestamp};
use heem_protocol::timers as wire;

use crate::lists::valid_id;
use crate::notifications::schedule::{LocalCalendar, Weekday};

use super::book::TimerError;
use super::model::{NewTimer, Timer, TimerEdit, TimerId, TimerKind, TimerState};
use super::schedule::{first_due, kept_date};

/// The record key of a timer in the event logs.
pub fn timer_key(id: &TimerId) -> String {
    format!("timer:{}", id.0)
}

impl Timer {
    /// The log this timer's events belong to. Timers and alarms are the
    /// household's. A reminder is its setter's, or the household's when nobody
    /// was recognised.
    pub fn log(&self) -> LogId {
        match (self.kind, &self.set_by) {
            (TimerKind::Reminder, Some(person)) => LogId::Person(person.clone()),
            _ => LogId::Household,
        }
    }
}

fn wire_kind(kind: TimerKind) -> wire::TimerKind {
    match kind {
        TimerKind::Timer => wire::TimerKind::Timer,
        TimerKind::Alarm => wire::TimerKind::Alarm,
        TimerKind::Reminder => wire::TimerKind::Reminder,
    }
}

fn core_kind(kind: wire::TimerKind) -> TimerKind {
    match kind {
        wire::TimerKind::Timer => TimerKind::Timer,
        wire::TimerKind::Alarm => TimerKind::Alarm,
        wire::TimerKind::Reminder => TimerKind::Reminder,
    }
}

fn wire_weekday(day: Weekday) -> wire::Weekday {
    match day {
        Weekday::Monday => wire::Weekday::Monday,
        Weekday::Tuesday => wire::Weekday::Tuesday,
        Weekday::Wednesday => wire::Weekday::Wednesday,
        Weekday::Thursday => wire::Weekday::Thursday,
        Weekday::Friday => wire::Weekday::Friday,
        Weekday::Saturday => wire::Weekday::Saturday,
        Weekday::Sunday => wire::Weekday::Sunday,
    }
}

pub(super) fn core_weekday(day: wire::Weekday) -> Weekday {
    match day {
        wire::Weekday::Monday => Weekday::Monday,
        wire::Weekday::Tuesday => Weekday::Tuesday,
        wire::Weekday::Wednesday => Weekday::Wednesday,
        wire::Weekday::Thursday => Weekday::Thursday,
        wire::Weekday::Friday => Weekday::Friday,
        wire::Weekday::Saturday => Weekday::Saturday,
        wire::Weekday::Sunday => Weekday::Sunday,
    }
}

/// The `timer.set` payload that describes a timer as it stands.
pub fn timer_set_payload(timer: &Timer) -> wire::TimerSet {
    wire::TimerSet {
        timer_id: heem_protocol::ids::TimerId(timer.id.0.clone()),
        kind: wire_kind(timer.kind),
        label: timer.label.clone(),
        set_by: timer.set_by.clone(),
        set_on: timer.set_on.clone(),
        ring_on: timer.ring_on.clone(),
        duration_ms: timer.duration_ms,
        minute_of_day: timer.minute_of_day,
        due_date: timer.due_date,
        repeat_days: timer.repeat_days.iter().map(|d| wire_weekday(*d)).collect(),
        // A duration timer counts from when it was set, so a device that reads
        // the event later still gets the same due time.
        started_at: (timer.kind == TimerKind::Timer).then_some(timer.created_at),
        next_due_at: timer.next_due_at,
    }
}

/// The timer a device made by hand, from its `timer.set` payload.
///
/// The due time of a duration timer is when the device started it plus the
/// duration. An alarm or reminder is due when the payload says, also when that
/// has passed: the device may have been offline. Else it is due on its day, or at
/// its next time of day.
pub fn timer_from_set(
    set: &wire::TimerSet,
    now: Timestamp,
    cal: &dyn LocalCalendar,
) -> Result<Timer, TimerError> {
    if !valid_id(&set.timer_id.0) {
        return Err(TimerError::Invalid("a timer id cannot be used".into()));
    }
    let kind = core_kind(set.kind);
    let repeat_days: Vec<Weekday> = set.repeat_days.iter().map(|d| core_weekday(*d)).collect();
    let new = NewTimer {
        kind,
        label: set.label.clone(),
        duration_ms: None,
        minute_of_day: set.minute_of_day,
        due_date: set.due_date,
        repeat_days: repeat_days.clone(),
        ring_on: None,
    };
    let next_due_at = match kind {
        TimerKind::Timer => {
            let duration = set
                .duration_ms
                .filter(|ms| *ms > 0)
                .ok_or_else(|| TimerError::Invalid("a timer needs a duration".into()))?;
            let started = set.started_at.unwrap_or(now);
            i64::try_from(duration)
                .ok()
                .and_then(|ms| started.0.checked_add(ms))
                .map(Timestamp)
                .ok_or_else(|| TimerError::Invalid("that duration is too long".into()))?
        }
        TimerKind::Alarm | TimerKind::Reminder => {
            if set.minute_of_day.is_none_or(|minute| minute >= 1440) {
                return Err(TimerError::Invalid(
                    "an alarm or reminder needs a time".into(),
                ));
            }
            match set.next_due_at {
                Some(at) => at,
                None => first_due(&new, now, cal)?,
            }
        }
    };
    let due_date = kept_date(&new, next_due_at, cal);
    let ring_on = match kind {
        TimerKind::Reminder => None,
        _ => Some(set.ring_on.clone().unwrap_or_else(|| set.set_on.clone())),
    };
    Ok(Timer {
        id: TimerId(set.timer_id.0.clone()),
        kind,
        label: set.label.clone(),
        set_by: set.set_by.clone(),
        set_on: set.set_on.clone(),
        ring_on,
        duration_ms: set.duration_ms.filter(|_| kind == TimerKind::Timer),
        minute_of_day: set.minute_of_day.filter(|_| kind != TimerKind::Timer),
        due_date,
        repeat_days: if kind == TimerKind::Timer {
            Vec::new()
        } else {
            repeat_days
        },
        state: TimerState::Running,
        next_due_at: Some(next_due_at),
        remaining_ms: None,
        finished_by_device_ring: false,
        switched_on: true,
        created_at: now,
        finished_at: None,
        last_rang_date: None,
    })
}

fn wire_id(id: &TimerId) -> heem_protocol::ids::TimerId {
    heem_protocol::ids::TimerId(id.0.clone())
}

/// The edit a `timer.changed` payload asks for.
pub fn timer_edit_from_changed(changed: &wire::TimerChanged) -> TimerEdit {
    TimerEdit {
        label: changed.label.clone(),
        ring_on: changed.ring_on.as_ref().map(|place| match place {
            wire::TimerRingPlace::SetOnDevice => None,
            wire::TimerRingPlace::Device { device_id } => Some(device_id.clone()),
        }),
        duration_ms: changed.duration_ms,
        minute_of_day: changed.minute_of_day,
        due_date: changed.due_date,
        repeat_days: changed
            .repeat_days
            .as_ref()
            .map(|days| days.iter().map(|day| core_weekday(*day)).collect()),
        switched_on: changed.switched_on,
    }
}

/// The `timer.changed` payload for `edit`, with the timer as it stands after it.
pub fn timer_changed_payload(timer: &Timer, edit: &TimerEdit) -> wire::TimerChanged {
    wire::TimerChanged {
        timer_id: wire_id(&timer.id),
        label: edit.label.clone(),
        duration_ms: edit.duration_ms,
        minute_of_day: edit.minute_of_day,
        due_date: timer.due_date,
        repeat_days: edit
            .repeat_days
            .as_ref()
            .map(|days| days.iter().map(|day| wire_weekday(*day)).collect()),
        ring_on: edit.ring_on.as_ref().map(|place| match place {
            None => wire::TimerRingPlace::SetOnDevice,
            Some(device) => wire::TimerRingPlace::Device {
                device_id: device.clone(),
            },
        }),
        next_due_at: timer.next_due_at,
        remaining_ms: timer.remaining_ms,
        switched_on: edit.switched_on,
        made_on: None,
    }
}

/// The `timer.paused` payload of a timer that is paused.
pub fn timer_paused_payload(timer: &Timer) -> Option<wire::TimerPaused> {
    Some(wire::TimerPaused {
        timer_id: wire_id(&timer.id),
        remaining_ms: timer
            .remaining_ms
            .filter(|_| timer.state == TimerState::Paused)?,
        made_on: None,
    })
}

/// The `timer.resumed` payload of a timer that is running again.
pub fn timer_resumed_payload(timer: &Timer) -> Option<wire::TimerResumed> {
    Some(wire::TimerResumed {
        timer_id: wire_id(&timer.id),
        next_due_at: timer.next_due_at?,
        made_on: None,
    })
}

/// The `timer.extended` payload of a timer that got `added_ms` more time.
pub fn timer_extended_payload(timer: &Timer, added_ms: u64) -> wire::TimerExtended {
    wire::TimerExtended {
        timer_id: wire_id(&timer.id),
        added_ms,
        next_due_at: timer.next_due_at,
        remaining_ms: timer.remaining_ms,
        made_on: None,
    }
}

/// The `timer.restarted` payload of a timer that was started again.
pub fn timer_restarted_payload(timer: &Timer) -> Option<wire::TimerRestarted> {
    Some(wire::TimerRestarted {
        timer_id: wire_id(&timer.id),
        next_due_at: timer.next_due_at?,
        made_on: None,
    })
}
