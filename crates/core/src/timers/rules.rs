//! What pausing, resuming, "+1 minute", restarting and editing do to one timer.
//!
//! The due times and the time left may be given: a device works them out when it
//! makes the change (decision 1394), and the server takes them over. When they
//! are not given, they are worked out from `now`.

use heem_protocol::ids::Timestamp;

use crate::notifications::schedule::LocalCalendar;

use super::book::TimerError;
use super::model::{NewTimer, Timer, TimerEdit, TimerKind, TimerState};
use super::schedule::{first_due, kept_date};

/// What one more minute adds, in milliseconds.
pub const EXTRA_MINUTE_MS: u64 = 60_000;

fn invalid(reason: &str) -> TimerError {
    TimerError::Invalid(reason.to_owned())
}

/// `now` plus `ms`.
fn after(now: Timestamp, ms: u64) -> Result<Timestamp, TimerError> {
    i64::try_from(ms)
        .ok()
        .and_then(|ms| now.0.checked_add(ms))
        .map(Timestamp)
        .ok_or_else(|| invalid("that time is too far away"))
}

impl Timer {
    /// Pause, resume, one more minute and restart apply to a timer only.
    fn need_countdown(&self) -> Result<(), TimerError> {
        if self.kind == TimerKind::Timer {
            Ok(())
        } else {
            Err(invalid(
                "only a timer can be paused, resumed, extended or restarted",
            ))
        }
    }

    /// Pause a running timer. `remaining` is the time left as the device that paused
    /// it worked it out. None takes it from the due time and `now`.
    pub fn pause(&mut self, remaining: Option<u64>, now: Timestamp) -> Result<(), TimerError> {
        self.need_countdown()?;
        if self.state != TimerState::Running {
            return Err(invalid("only a running timer can be paused"));
        }
        let left = remaining.unwrap_or_else(|| {
            self.next_due_at
                .map_or(0, |due| u64::try_from(due.0 - now.0).unwrap_or(0))
        });
        self.state = TimerState::Paused;
        self.next_due_at = None;
        self.remaining_ms = Some(left);
        Ok(())
    }

    /// Resume a paused timer. `due` is the due time the device worked out. None
    /// counts the time left from `now`.
    pub fn resume(&mut self, due: Option<Timestamp>, now: Timestamp) -> Result<(), TimerError> {
        self.need_countdown()?;
        if self.state != TimerState::Paused {
            return Err(invalid("only a paused timer can be resumed"));
        }
        let due = match due {
            Some(due) => due,
            None => after(now, self.remaining_ms.unwrap_or(0))?,
        };
        self.state = TimerState::Running;
        self.next_due_at = Some(due);
        self.remaining_ms = None;
        Ok(())
    }

    /// Give a timer one more minute. A running timer is due a minute later, a paused
    /// one has a minute more left, a ringing one runs again for a minute.
    pub fn extend(
        &mut self,
        due: Option<Timestamp>,
        remaining: Option<u64>,
        now: Timestamp,
    ) -> Result<(), TimerError> {
        self.need_countdown()?;
        match self.state {
            TimerState::Running => {
                let due = match (due, self.next_due_at) {
                    (Some(due), _) => due,
                    (None, Some(old)) => after(old, EXTRA_MINUTE_MS)?,
                    (None, None) => after(now, EXTRA_MINUTE_MS)?,
                };
                self.next_due_at = Some(due);
            }
            TimerState::Paused => {
                self.remaining_ms = Some(remaining.unwrap_or_else(|| {
                    self.remaining_ms
                        .unwrap_or(0)
                        .saturating_add(EXTRA_MINUTE_MS)
                }));
            }
            // A timer rung from a device's own copy is Done when its ring is
            // reported, so it takes the minute like a ringing one. A timer that
            // was stopped does not (a reading, see the timers design).
            TimerState::Done if !self.finished_by_device_ring => {
                return Err(invalid("a timer that was stopped cannot be extended"));
            }
            TimerState::Ringing | TimerState::Done => {
                self.state = TimerState::Running;
                self.finished_by_device_ring = false;
                self.next_due_at = Some(match due {
                    Some(due) => due,
                    None => after(now, EXTRA_MINUTE_MS)?,
                });
                self.remaining_ms = None;
            }
        }
        Ok(())
    }

    /// Start a timer again at its full length, from any state.
    pub fn restart(&mut self, due: Option<Timestamp>, now: Timestamp) -> Result<(), TimerError> {
        self.need_countdown()?;
        if self.state == TimerState::Done && !self.finished_by_device_ring {
            return Err(invalid("a timer that was stopped cannot be restarted"));
        }
        let due = match (due, self.duration_ms) {
            (Some(due), _) => due,
            (None, Some(length)) => after(now, length)?,
            (None, None) => return Err(invalid("this timer has no length")),
        };
        self.state = TimerState::Running;
        self.finished_by_device_ring = false;
        self.next_due_at = Some(due);
        self.remaining_ms = None;
        Ok(())
    }

    /// Edit a timer by hand. A new length on a running timer restarts it at that
    /// length (decision 1442). On a paused timer it stays paused, with the new
    /// length left (decision 1443). A new day, time of day or weekdays work out
    /// the next due time again, also of a ringing repeat. `due` and `remaining`
    /// are what the device worked out.
    pub fn edit(
        &mut self,
        edit: &TimerEdit,
        due: Option<Timestamp>,
        remaining: Option<u64>,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<(), TimerError> {
        // A one-shot alarm that has gone off is Done, and it can still be switched off
        // and on again: switching it on schedules its next occurrence. So does a
        // new day or time, for a reminder too. A new name or place alone leaves it
        // as it is.
        let set_again = self.is_set_again(edit);
        if self.state == TimerState::Done && self.kind == TimerKind::Timer {
            return Err(invalid("a finished timer cannot be edited"));
        }
        match self.kind {
            TimerKind::Timer => {
                if edit.minute_of_day.is_some()
                    || edit.due_date.is_some()
                    || edit.repeat_days.is_some()
                {
                    return Err(invalid("a timer has no day and no time of day"));
                }
                if edit.duration_ms == Some(0) {
                    return Err(invalid("a timer needs a duration"));
                }
            }
            TimerKind::Alarm | TimerKind::Reminder => {
                if edit.duration_ms.is_some() {
                    return Err(invalid("only a timer has a length"));
                }
                if edit.minute_of_day.is_some_and(|minute| minute >= 1440) {
                    return Err(invalid("an alarm or reminder needs a time of day"));
                }
            }
        }
        if self.kind == TimerKind::Reminder && edit.ring_on.is_some() {
            return Err(invalid("a reminder does not ring on a device"));
        }
        if edit.switched_on.is_some() && self.kind != TimerKind::Alarm {
            return Err(invalid("only an alarm can be switched on or off"));
        }
        // Work on a copy, so a refusal part-way leaves the timer as it was.
        let mut timer = self.clone();
        if let Some(label) = &edit.label {
            timer.label = label.clone();
        }
        if let Some(place) = &edit.ring_on {
            timer.ring_on = Some(place.clone().unwrap_or_else(|| timer.set_on.clone()));
        }
        match edit.duration_ms {
            Some(length) => {
                timer.duration_ms = Some(length);
                match timer.state {
                    TimerState::Paused => timer.remaining_ms = Some(length),
                    TimerState::Running => {
                        timer.next_due_at = Some(match due {
                            Some(due) => due,
                            None => after(now, length)?,
                        });
                    }
                    TimerState::Ringing | TimerState::Done => {}
                }
            }
            None => match timer.state {
                TimerState::Running if due.is_some() => timer.next_due_at = due,
                TimerState::Paused if remaining.is_some() => timer.remaining_ms = remaining,
                _ => {}
            },
        }
        if edit.minute_of_day.is_some()
            || edit.due_date.is_some()
            || edit.repeat_days.is_some()
            || edit.switched_on.is_some()
        {
            // What rang belonged to the schedule of before.
            timer.last_rang_date = None;
        }
        if let Some(minute) = edit.minute_of_day {
            timer.minute_of_day = Some(minute);
        }
        let new_date = edit.due_date.filter(|date| self.due_date != Some(*date));
        if new_date.is_some() {
            timer.due_date = new_date;
        }
        if let Some(days) = &edit.repeat_days {
            timer.repeat_days = days.clone();
        }
        if let Some(on) = edit.switched_on {
            timer.switched_on = on;
        } else if set_again {
            timer.switched_on = true;
        }
        if !timer.switched_on {
            // An alarm that is off has no next occurrence. Switching it off ends the
            // ring that is going on, as a stop does.
            timer.next_due_at = None;
            if edit.switched_on == Some(false) {
                // Nothing rings or waits for a stop once the alarm is off.
                timer.finished_by_device_ring = false;
            }
            if edit.switched_on == Some(false) && timer.state == TimerState::Ringing {
                timer.state = if timer.repeat_days.is_empty() {
                    TimerState::Done
                } else {
                    TimerState::Running
                };
            }
        } else if edit.minute_of_day.is_some()
            || new_date.is_some()
            || edit.repeat_days.is_some()
            || edit.switched_on == Some(true)
        {
            // Switching on counts the next occurrence from now. A ringing alarm
            // that has no occurrence after the one that rings gets one only when
            // it repeats.
            let switched_on_again = edit.switched_on == Some(true);
            if timer.state == TimerState::Done && (switched_on_again || set_again) {
                // A finished one-shot alarm switched on or set again waits for its
                // next occurrence, counted from now.
                timer.state = TimerState::Running;
                timer.finished_by_device_ring = false;
                timer.remaining_ms = None;
                timer.schedule_again(new_date.is_some(), due, now, cal)?;
            } else if timer.state == TimerState::Running
                || (timer.state == TimerState::Ringing
                    && (timer.next_due_at.is_some()
                        || (switched_on_again && !timer.repeat_days.is_empty())))
            {
                if timer.state == TimerState::Ringing && timer.repeat_days.is_empty() {
                    // No repeat is left, so no later occurrence follows the one
                    // that rings now.
                    timer.next_due_at = None;
                } else {
                    timer.schedule_again(new_date.is_some(), due, now, cal)?;
                }
            }
        }
        *self = timer;
        Ok(())
    }

    /// Whether this edit gives an alarm or reminder that is over a new day, time
    /// or weekdays, so that it rings again. An edit that repeats what it has, or
    /// that switches it off, does not.
    pub(super) fn is_set_again(&self, edit: &TimerEdit) -> bool {
        let new = |changed: bool| changed && edit.switched_on != Some(false);
        self.state == TimerState::Done
            && self.kind != TimerKind::Timer
            && new(
                (edit.minute_of_day.is_some() && edit.minute_of_day != self.minute_of_day)
                    || (edit.due_date.is_some() && edit.due_date != self.due_date)
                    || edit
                        .repeat_days
                        .as_ref()
                        .is_some_and(|days| *days != self.repeat_days),
            )
    }

    /// Work out again when an alarm or reminder is due, after an edit or a
    /// switch. `due` is the due time the device worked out.
    ///
    /// A day the edit names (`new_date`) must be ahead. The day it had before is
    /// kept while its time is ahead, and is let go once that has passed: an old
    /// alarm that is switched on again rings at the next time of day.
    fn schedule_again(
        &mut self,
        new_date: bool,
        due: Option<Timestamp>,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<(), TimerError> {
        let minute = self.minute_of_day.unwrap_or(0);
        if !new_date
            && self
                .due_date
                .is_some_and(|date| cal.moment_at(date, minute) <= now)
        {
            self.due_date = None;
        }
        let new = NewTimer {
            kind: self.kind,
            label: String::new(),
            duration_ms: None,
            minute_of_day: self.minute_of_day,
            due_date: self.due_date,
            repeat_days: self.repeat_days.clone(),
            ring_on: None,
        };
        let due = match due {
            Some(due) => due,
            None => first_due(&new, now, cal)?,
        };
        self.due_date = kept_date(&new, due, cal);
        self.next_due_at = Some(due);
        Ok(())
    }
}
