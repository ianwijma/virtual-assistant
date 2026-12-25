//! When a timer, alarm or reminder is due.
//!
//! Days are counted on the calendar, never as 24 hours: the day the clock
//! changes has 23 or 25 of them.

use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::Timestamp;

use crate::notifications::schedule::{LocalCalendar, Weekday};

use super::book::TimerError;
use super::model::{NewTimer, TimerKind};

/// The first moment after `after` that reads `minute_of_day` on the wall.
fn next_occurrence(after: Timestamp, minute_of_day: u16, cal: &dyn LocalCalendar) -> Timestamp {
    let today = cal.moment_at(cal.local_date(after), minute_of_day);
    if today > after {
        today
    } else {
        cal.next_day_at(after, minute_of_day)
    }
}

/// When a new timer is first due.
///
/// An alarm or reminder that rings once is due on its day, else at the next
/// time of day. One that repeats first rings on its first weekday, and not
/// before its day when it has one.
pub fn first_due(
    new: &NewTimer,
    now: Timestamp,
    cal: &dyn LocalCalendar,
) -> Result<Timestamp, TimerError> {
    if new.kind == TimerKind::Timer {
        return i64::try_from(new.duration_ms.unwrap_or(0))
            .ok()
            .and_then(|ms| now.0.checked_add(ms))
            .map(Timestamp)
            .ok_or_else(|| TimerError::Invalid("that duration is too long".into()));
    }
    let minute = new.minute_of_day.unwrap_or(0);
    let Some(date) = new.due_date else {
        return Ok(if new.repeat_days.is_empty() {
            next_occurrence(now, minute, cal)
        } else {
            next_repeat(minute, &new.repeat_days, now, cal)
        });
    };
    if !new.repeat_days.is_empty() {
        // The last moment before the first day.
        let before = Timestamp(cal.moment_at(date, 0).0 - 1);
        return Ok(next_repeat(minute, &new.repeat_days, now.max(before), cal));
    }
    let due = cal.moment_at(date, minute);
    if due <= now {
        let today = cal.local_date(now);
        let clock = cal.local_time(now).minute_of_day;
        return Err(TimerError::Invalid(format!(
            "{date} at {:02}:{:02} has passed: it is {today}, {:02}:{:02} now",
            minute / 60,
            minute % 60,
            clock / 60,
            clock % 60,
        )));
    }
    Ok(due)
}

/// The day a new alarm or reminder keeps, once it is known when it is due: one
/// that rings once always has a day. A timer has none.
pub fn kept_date(new: &NewTimer, due: Timestamp, cal: &dyn LocalCalendar) -> Option<CalendarDate> {
    match new.kind {
        TimerKind::Timer => None,
        TimerKind::Alarm | TimerKind::Reminder => new
            .due_date
            .or_else(|| new.repeat_days.is_empty().then(|| cal.local_date(due))),
    }
}

/// The first time after `after` at `minute_of_day` on one of the weekdays.
pub fn next_repeat(
    minute_of_day: u16,
    weekdays: &[Weekday],
    after: Timestamp,
    cal: &dyn LocalCalendar,
) -> Timestamp {
    let mut date = cal.local_date(after);
    // Today may have passed, so a week from today is looked at too.
    for _ in 0..8 {
        let at = cal.moment_at(date, minute_of_day);
        if at > after && weekdays.contains(&Weekday::of(date)) {
            return at;
        }
        date = date.next_day();
    }
    next_occurrence(after, minute_of_day, cal)
}

/// The repeat that follows the occurrence due at `due_at`, which rang or was
/// settled at `now`. The occurrences missed in between, while the server or the
/// device was off, are skipped: they ring once, not one after the other.
pub fn repeat_after_ring(
    minute_of_day: u16,
    weekdays: &[Weekday],
    due_at: Timestamp,
    now: Timestamp,
    cal: &dyn LocalCalendar,
) -> Timestamp {
    next_repeat(minute_of_day, weekdays, due_at.max(now), cal)
}

/// Whether a repeat at `minute_of_day` on these weekdays has an occurrence at `at`.
pub fn repeats_at(
    minute_of_day: u16,
    weekdays: &[Weekday],
    at: Timestamp,
    cal: &dyn LocalCalendar,
) -> bool {
    let date = cal.local_date(at);
    weekdays.contains(&Weekday::of(date)) && cal.moment_at(date, minute_of_day) == at
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::schedule::FixedOffsetCalendar;

    const DAY_MS: i64 = 86_400_000;
    const HOUR_MS: i64 = 3_600_000;
    const CAL: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 60 };

    fn date(text: &str) -> CalendarDate {
        text.parse().unwrap()
    }

    fn alarm(due_date: Option<&str>, repeat_days: Vec<Weekday>) -> NewTimer {
        NewTimer {
            kind: TimerKind::Alarm,
            label: String::new(),
            duration_ms: None,
            minute_of_day: Some(7 * 60),
            due_date: due_date.map(date),
            repeat_days,
            ring_on: None,
        }
    }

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

    #[test]
    fn a_date_ahead_is_due_on_that_day_and_a_past_one_is_refused() {
        // Saturday 26 December 2026, 10:00.
        let now = CAL.moment_at(date("2026-12-26"), 600);
        let new = alarm(Some("2028-02-29"), Vec::new());
        let due = first_due(&new, now, &CAL).unwrap();
        assert_eq!(due, CAL.moment_at(date("2028-02-29"), 7 * 60));
        assert_eq!(kept_date(&new, due, &CAL), Some(date("2028-02-29")));

        // Yesterday, and this morning.
        for past in ["2026-12-25", "2026-12-26"] {
            let refused = first_due(&alarm(Some(past), Vec::new()), now, &CAL).unwrap_err();
            assert!(refused.to_string().contains("has passed"), "{refused}");
        }

        // Without a day it is the next 07:00, and it keeps that day.
        let new = alarm(None, Vec::new());
        let due = first_due(&new, now, &CAL).unwrap();
        assert_eq!(due, CAL.moment_at(date("2026-12-27"), 7 * 60));
        assert_eq!(kept_date(&new, due, &CAL), Some(date("2026-12-27")));
    }

    #[test]
    fn a_repeat_with_a_date_starts_on_or_after_it() {
        let now = CAL.moment_at(date("2026-12-26"), 600);
        // Every Monday from Friday 15 January: the first is the 18th.
        let ahead = alarm(Some("2027-01-15"), vec![Weekday::Monday]);
        assert_eq!(
            first_due(&ahead, now, &CAL).unwrap(),
            CAL.moment_at(date("2027-01-18"), 7 * 60)
        );
        // A first day that is gone changes nothing.
        let gone = alarm(Some("2026-01-01"), vec![Weekday::Monday]);
        assert_eq!(
            first_due(&gone, now, &CAL).unwrap(),
            CAL.moment_at(date("2026-12-28"), 7 * 60)
        );
    }

    #[test]
    fn missed_repeats_are_skipped() {
        let monday = CAL.moment_at(date("2026-12-28"), 7 * 60);
        let friday = CAL.moment_at(date("2027-01-01"), 8 * 60);
        let every_day = [
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Wednesday,
            Weekday::Thursday,
            Weekday::Friday,
            Weekday::Saturday,
            Weekday::Sunday,
        ];
        assert_eq!(
            repeat_after_ring(7 * 60, &every_day, monday, friday, &CAL),
            CAL.moment_at(date("2027-01-02"), 7 * 60)
        );
        assert!(repeats_at(7 * 60, &every_day, monday, &CAL));
        assert!(!repeats_at(7 * 60, &[Weekday::Friday], monday, &CAL));
        assert!(!repeats_at(8 * 60, &every_day, monday, &CAL));
    }
}
