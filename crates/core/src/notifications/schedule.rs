//! Weekly schedules, for quiet hours and routing rules.
//!
//! The core has no time zone. The caller turns a timestamp into the
//! household's local time ([`LocalTime`]) and hands that in.

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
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

/// A span of the day, on some days of the week.
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
