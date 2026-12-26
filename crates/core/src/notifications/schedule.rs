//! Weekly schedules, for quiet hours and routing rules.
//!
//! The core has no time zone. The caller turns a timestamp into the
//! household's local time ([`LocalTime`]) and hands that in, through a
//! [`LocalCalendar`] where it also needs calendar days.

use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::Timestamp;
use serde::{Deserialize, Serialize};

use crate::ports::{SendOutsideWasm, SyncOutsideWasm};

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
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

impl Weekday {
    /// The weekday of a day of the calendar.
    pub fn of(date: CalendarDate) -> Weekday {
        // 1 January 1970 was a Thursday.
        match (date.days_since_1970() + 3).rem_euclid(7) {
            0 => Weekday::Monday,
            1 => Weekday::Tuesday,
            2 => Weekday::Wednesday,
            3 => Weekday::Thursday,
            4 => Weekday::Friday,
            5 => Weekday::Saturday,
            _ => Weekday::Sunday,
        }
    }

    /// The day before this one.
    fn previous(self) -> Weekday {
        match self {
            Weekday::Monday => Weekday::Sunday,
            Weekday::Tuesday => Weekday::Monday,
            Weekday::Wednesday => Weekday::Tuesday,
            Weekday::Thursday => Weekday::Wednesday,
            Weekday::Friday => Weekday::Thursday,
            Weekday::Saturday => Weekday::Friday,
            Weekday::Sunday => Weekday::Saturday,
        }
    }
}

/// A moment in the household's local time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    /// The day of the week.
    pub weekday: Weekday,
    /// Minutes since local midnight, 0 to 1439.
    pub minute_of_day: u16,
}

/// The household's calendar: how a timestamp reads on the wall, and where the
/// next local day starts. The core has no time zone, so the caller supplies it.
pub trait LocalCalendar: SendOutsideWasm + SyncOutsideWasm {
    /// The local weekday and minute of a moment.
    fn local_time(&self, at: Timestamp) -> LocalTime;
    /// The local calendar day of a moment.
    fn local_date(&self, at: Timestamp) -> CalendarDate;
    /// The moment the clock on the wall reads `minute_of_day` on `date`, with
    /// seconds 00.
    ///
    /// A time that the clock skips on that day, when summer time starts, is that
    /// much later: 02:30 becomes 03:30. A time that comes twice, when summer
    /// time ends, is the first of the two.
    fn moment_at(&self, date: CalendarDate, minute_of_day: u16) -> Timestamp;
    /// The next local calendar day after `after`, at the wall-clock minute
    /// `minute_of_day`, with seconds 00.
    fn next_day_at(&self, after: Timestamp, minute_of_day: u16) -> Timestamp {
        self.moment_at(self.local_date(after).next_day(), minute_of_day)
    }
}

/// A [`LocalCalendar`] with a fixed offset from UTC and no daylight saving time.
///
/// The real household time zone comes with the Settings wiring.
#[derive(Clone, Copy, Debug)]
pub struct FixedOffsetCalendar {
    /// Minutes east of UTC.
    pub offset_minutes: i32,
}

const DAY_MS: i64 = 86_400_000;
const MINUTE_MS: i64 = 60_000;

impl FixedOffsetCalendar {
    fn local_ms(&self, at: Timestamp) -> i64 {
        at.0 + i64::from(self.offset_minutes) * MINUTE_MS
    }
}

impl LocalCalendar for FixedOffsetCalendar {
    fn local_time(&self, at: Timestamp) -> LocalTime {
        LocalTime {
            weekday: Weekday::of(self.local_date(at)),
            minute_of_day: (self.local_ms(at).rem_euclid(DAY_MS) / MINUTE_MS) as u16,
        }
    }

    fn local_date(&self, at: Timestamp) -> CalendarDate {
        CalendarDate::from_days_since_1970(self.local_ms(at).div_euclid(DAY_MS))
    }

    fn moment_at(&self, date: CalendarDate, minute_of_day: u16) -> Timestamp {
        Timestamp(
            date.days_since_1970() * DAY_MS + i64::from(minute_of_day) * MINUTE_MS
                - i64::from(self.offset_minutes) * MINUTE_MS,
        )
    }
}

/// A span of the day, on some days of the week.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeeklyWindow {
    /// The days the window starts on.
    pub weekdays: Vec<Weekday>,
    /// Minute of the day the window starts.
    pub start_minute: u16,
    /// Minute of the day the window ends (not included). When it is not
    /// after `start_minute`, the window runs past midnight into the next day.
    pub end_minute: u16,
}

impl WeeklyWindow {
    fn contains(&self, at: LocalTime) -> bool {
        let minute = at.minute_of_day;
        if self.end_minute > self.start_minute {
            self.weekdays.contains(&at.weekday)
                && minute >= self.start_minute
                && minute < self.end_minute
        } else {
            (self.weekdays.contains(&at.weekday) && minute >= self.start_minute)
                || (self.weekdays.contains(&at.weekday.previous()) && minute < self.end_minute)
        }
    }
}

/// A set of windows in the week.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeeklySchedule {
    /// The windows. The schedule holds when any one of them does.
    pub windows: Vec<WeeklyWindow>,
}

impl WeeklySchedule {
    /// Whether `at` falls inside any window.
    pub fn contains(&self, at: LocalTime) -> bool {
        self.windows.iter().any(|window| window.contains(at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(weekday: Weekday, hour: u16) -> LocalTime {
        LocalTime {
            weekday,
            minute_of_day: hour * 60,
        }
    }

    #[test]
    fn plain_window() {
        let schedule = WeeklySchedule {
            windows: vec![WeeklyWindow {
                weekdays: vec![Weekday::Monday],
                start_minute: 9 * 60,
                end_minute: 17 * 60,
            }],
        };
        assert!(schedule.contains(at(Weekday::Monday, 12)));
        assert!(!schedule.contains(at(Weekday::Monday, 17)));
        assert!(!schedule.contains(at(Weekday::Tuesday, 12)));
    }

    #[test]
    fn window_over_midnight() {
        let schedule = WeeklySchedule {
            windows: vec![WeeklyWindow {
                weekdays: vec![Weekday::Monday],
                start_minute: 22 * 60,
                end_minute: 7 * 60,
            }],
        };
        assert!(schedule.contains(at(Weekday::Monday, 23)));
        assert!(schedule.contains(at(Weekday::Tuesday, 6)));
        assert!(!schedule.contains(at(Weekday::Tuesday, 8)));
        assert!(!schedule.contains(at(Weekday::Monday, 6)));
    }
}
