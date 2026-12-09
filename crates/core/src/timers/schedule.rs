//! When a timer, alarm or reminder is due.

use heem_protocol::ids::Timestamp;

use crate::notifications::schedule::{LocalCalendar, Weekday};

use super::book::TimerError;
use super::model::{NewTimer, TimerKind};

const DAY_MS: i64 = 86_400_000;

/// The first moment after `after` that reads `minute_of_day` on the wall.
fn next_occurrence(after: Timestamp, minute_of_day: u16, cal: &dyn LocalCalendar) -> Timestamp {
    // A day back, "the next day" is today.
    let today = cal.next_day_at(Timestamp(after.0 - DAY_MS), minute_of_day);
    if today > after {
        today
    } else {
        cal.next_day_at(after, minute_of_day)
    }
}

/// When a new timer is first due.
pub fn first_due(
    new: &NewTimer,
    now: Timestamp,
    cal: &dyn LocalCalendar,
) -> Result<Timestamp, TimerError> {
    match new.kind {
        TimerKind::Timer => i64::try_from(new.duration_ms.unwrap_or(0))
            .ok()
            .and_then(|ms| now.0.checked_add(ms))
            .map(Timestamp)
            .ok_or_else(|| TimerError::Invalid("that duration is too long".into())),
        TimerKind::Alarm | TimerKind::Reminder => {
            let minute = new.minute_of_day.unwrap_or(0);
            Ok(if new.repeat_days.is_empty() {
                next_occurrence(now, minute, cal)
            } else {
                next_repeat(minute, &new.repeat_days, now, cal)
            })
        }
    }
}

/// The first time after `after` at `minute_of_day` on one of the weekdays.
pub fn next_repeat(
    minute_of_day: u16,
    weekdays: &[Weekday],
    after: Timestamp,
    cal: &dyn LocalCalendar,
) -> Timestamp {
    let mut at = next_occurrence(after, minute_of_day, cal);
    for _ in 0..8 {
        if weekdays.contains(&cal.local_time(at).weekday) {
            return at;
        }
        at = cal.next_day_at(at, minute_of_day);
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::schedule::FixedOffsetCalendar;

    const HOUR_MS: i64 = 3_600_000;

    #[test]
    fn next_repeat_skips_the_weekend() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        // 1970-01-02 was a Friday. 18:00 that day.
        let friday_18 = Timestamp(DAY_MS + 18 * HOUR_MS);
        let weekdays = [
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Wednesday,
            Weekday::Thursday,
            Weekday::Friday,
        ];
        let due = next_repeat(7 * 60, &weekdays, friday_18, &cal);
        let local = cal.local_time(due);
        assert_eq!(local.weekday, Weekday::Monday);
        assert_eq!(local.minute_of_day, 7 * 60);
        // Monday 1970-01-05 07:00.
        assert_eq!(due, Timestamp(4 * DAY_MS + 7 * HOUR_MS));
    }
}
