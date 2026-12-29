//! When a digest is due. Pure: the time and the calendar are handed in.

use heem_core::notifications::LocalCalendar;
use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::Timestamp;

const MINUTE_MS: i64 = 60_000;

/// How often a person gets a digest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Frequency {
    Hourly,
    Daily {
        /// The minute of the day at home.
        at_minute: u16,
    },
}

/// The hours without an hourly digest, for everyone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Night {
    pub starts_minute: u16,
    pub ends_minute: u16,
}

impl Night {
    fn contains(self, minute: u16) -> bool {
        if self.starts_minute <= self.ends_minute {
            (self.starts_minute..self.ends_minute).contains(&minute)
        } else {
            minute >= self.starts_minute || minute < self.ends_minute
        }
    }
}

/// Whether a digest waits for the end of the night or of the person's own quiet hours, also
/// one that is tried again. The daily one never does: its person chose the time.
pub(super) fn is_held(
    frequency: Frequency,
    now: Timestamp,
    night: Night,
    is_quiet: bool,
    calendar: &dyn LocalCalendar,
) -> bool {
    frequency == Frequency::Hourly
        && (is_quiet || night.contains(calendar.local_time(now).minute_of_day))
}

/// Whether the next digest is due, for someone whose last one was made at `last_made`. One
/// that is due may still have to wait: see [`is_held`].
///
/// The hourly one comes at the whole hour, and the daily one at its own time. One that was
/// missed, as the server was off, comes as soon as it can.
pub(super) fn is_due(
    frequency: Frequency,
    last_made: Timestamp,
    now: Timestamp,
    calendar: &dyn LocalCalendar,
) -> bool {
    match frequency {
        Frequency::Hourly => {
            let minute = calendar.local_time(now).minute_of_day;
            let hour_start =
                now.0 - now.0.rem_euclid(MINUTE_MS) - i64::from(minute % 60) * MINUTE_MS;
            last_made.0 < hour_start
        }
        Frequency::Daily { at_minute } => {
            let today = calendar.local_date(now);
            let at_today = calendar.moment_at(today, at_minute);
            let last = if at_today <= now {
                at_today
            } else {
                let yesterday = CalendarDate::from_days_since_1970(today.days_since_1970() - 1);
                calendar.moment_at(yesterday, at_minute)
            };
            last_made < last
        }
    }
}

#[cfg(test)]
mod tests {
    use heem_core::notifications::FixedOffsetCalendar;

    use super::*;

    const HOUR: i64 = 60 * MINUTE_MS;
    const DAY: i64 = 24 * HOUR;
    const NIGHT: Night = Night {
        starts_minute: 22 * 60,
        ends_minute: 7 * 60,
    };

    fn due(frequency: Frequency, last_made: i64, now: i64) -> bool {
        let calendar = FixedOffsetCalendar { offset_minutes: 0 };
        is_due(frequency, Timestamp(last_made), Timestamp(now), &calendar)
            && !is_held(frequency, Timestamp(now), NIGHT, false, &calendar)
    }

    #[test]
    fn the_hourly_one_comes_once_an_hour_and_not_at_night() {
        let hourly = |covered, now| due(Frequency::Hourly, covered, now);
        let at = |hour: i64, minute: i64| DAY + hour * HOUR + minute * MINUTE_MS;
        assert!(!hourly(at(14, 0), at(14, 59)));
        assert!(hourly(at(14, 0), at(15, 0)));
        assert!(!hourly(at(15, 0), at(15, 1)));
        // The server was off for a while.
        assert!(hourly(at(9, 0), at(15, 20)));
        // It waits from 22:00 until 07:00.
        assert!(hourly(at(20, 0), at(21, 59)));
        assert!(!hourly(at(21, 0), at(22, 0)));
        assert!(!hourly(at(21, 0), DAY + at(6, 59)));
        assert!(hourly(at(21, 0), DAY + at(7, 0)));
    }

    #[test]
    fn the_daily_one_comes_at_its_time_also_when_that_was_missed() {
        let evening = Frequency::Daily { at_minute: 23 * 60 };
        let at = |day: i64, hour: i64| day * DAY + hour * HOUR;
        assert!(!due(evening, at(1, 23), at(2, 22)));
        assert!(due(evening, at(1, 23), at(2, 23)));
        assert!(due(evening, at(1, 23), at(3, 9)));
        assert!(!due(evening, at(3, 9), at(3, 10)));
        // Moved to a later time after today's went: the next one is tonight's.
        assert!(!due(evening, at(3, 8), at(3, 12)));
        assert!(due(evening, at(3, 8), at(3, 23)));
    }

    #[test]
    fn a_night_that_starts_and_ends_at_the_same_time_is_none() {
        let none = Night {
            starts_minute: 600,
            ends_minute: 600,
        };
        assert!((0..1440).all(|minute| !none.contains(minute)));
    }
}
