//! A day of the calendar, with no time and no time zone.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ts_rs::TS;

/// A day of the calendar. On the wire it is text, such as `2027-01-15`. A day
/// that does not exist, such as `2027-02-29`, cannot be made or read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, TS)]
#[ts(type = "string")]
pub struct CalendarDate {
    year: i64,
    month: u8,
    day: u8,
}

/// The text is not a day of the calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotACalendarDate;

impl fmt::Display for NotACalendarDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a day of the calendar, which looks like 2027-01-15")
    }
}

impl std::error::Error for NotACalendarDate {}

impl CalendarDate {
    /// The day with this year, month (1 to 12) and day of the month. None when
    /// there is no such day.
    pub fn new(year: i64, month: u8, day: u8) -> Option<Self> {
        let date = Self { year, month, day };
        // A day that does not exist counts on into the next month.
        ((1..=12).contains(&month)
            && (1..=31).contains(&day)
            && Self::from_days_since_1970(date.days_since_1970()) == date)
            .then_some(date)
    }

    /// The year.
    pub fn year(self) -> i64 {
        self.year
    }

    /// The month, 1 to 12.
    pub fn month(self) -> u8 {
        self.month
    }

    /// The day of the month, 1 to 31.
    pub fn day(self) -> u8 {
        self.day
    }

    /// How many days this day is after 1 January 1970.
    pub fn days_since_1970(self) -> i64 {
        // The year starts in March here, so a leap day is its last day.
        let month = i64::from(self.month);
        let year = if month <= 2 { self.year - 1 } else { self.year };
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + i64::from(self.day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    /// The day this many days after 1 January 1970.
    pub fn from_days_since_1970(days: i64) -> Self {
        let days = days + 719_468;
        let era = days.div_euclid(146_097);
        let day_of_era = days.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        Self {
            year: year_of_era + era * 400 + i64::from(month <= 2),
            month: month as u8,
            day: day as u8,
        }
    }

    /// The day after this one.
    pub fn next_day(self) -> Self {
        Self::from_days_since_1970(self.days_since_1970() + 1)
    }
}

impl fmt::Display for CalendarDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for CalendarDate {
    type Err = NotACalendarDate;

    fn from_str(text: &str) -> Result<Self, NotACalendarDate> {
        let shaped = text.len() == 10
            && text.bytes().enumerate().all(|(place, byte)| match place {
                4 | 7 => byte == b'-',
                _ => byte.is_ascii_digit(),
            });
        if !shaped {
            return Err(NotACalendarDate);
        }
        let number = |from: usize, to: usize| text[from..to].parse().map_err(|_| NotACalendarDate);
        let year: i64 = number(0, 4)?;
        let month = number(5, 7)? as u8;
        let day = number(8, 10)? as u8;
        Self::new(year, month, day).ok_or(NotACalendarDate)
    }
}

impl Serialize for CalendarDate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for CalendarDate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calendar_date_reads_only_days_that_exist() {
        for day in ["2028-02-29", "2000-02-29", "2026-12-31", "1969-12-31"] {
            assert_eq!(day.parse::<CalendarDate>().unwrap().to_string(), day);
        }
        for text in [
            "2027-02-29",
            "2100-02-29",
            "2027-04-31",
            "2027-13-01",
            "2027-00-10",
            "2027-1-5",
            "tomorrow",
            "",
        ] {
            assert!(text.parse::<CalendarDate>().is_err(), "{text}");
        }
    }

    #[test]
    fn a_calendar_date_counts_days() {
        let date = |text: &str| text.parse::<CalendarDate>().unwrap();
        assert_eq!(date("1970-01-01").days_since_1970(), 0);
        assert_eq!(date("2000-03-01").days_since_1970(), 11_017);
        assert_eq!(date("2026-12-31").next_day(), date("2027-01-01"));
        assert_eq!(date("2028-02-28").next_day(), date("2028-02-29"));
        for days in [-800_000, -1, 0, 59, 60, 20_000, 800_000] {
            assert_eq!(
                CalendarDate::from_days_since_1970(days).days_since_1970(),
                days
            );
        }
    }
}
