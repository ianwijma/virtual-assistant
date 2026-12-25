//! The calendar of the time zone this device is set to, summer time included.

use chrono::{Datelike, NaiveDate, NaiveDateTime, Offset, TimeDelta, TimeZone, Timelike};
use heem_core::notifications::schedule::{FixedOffsetCalendar, LocalCalendar, LocalTime, Weekday};
use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::Timestamp;

const UTC: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 0 };

/// A calendar in one time zone.
pub(crate) struct ZoneCalendar<Zone>(Zone);

/// The calendar of the time zone this device is set to now. The server's own
/// next occurrence, in `timer.rang` and `timer.stopped`, still wins over the one
/// a device works out, so a device in another zone than the household follows it.
pub(crate) fn system_calendar() -> ZoneCalendar<chrono::Local> {
    ZoneCalendar(chrono::Local)
}

impl<Zone: TimeZone> ZoneCalendar<Zone> {
    /// What the clock on the wall reads at `at`.
    fn wall(&self, at: Timestamp) -> Option<NaiveDateTime> {
        Some(self.0.timestamp_millis_opt(at.0).single()?.naive_local())
    }

    fn moment(&self, date: CalendarDate, minute_of_day: u16) -> Option<Timestamp> {
        let minute = u32::from(minute_of_day);
        let wall = NaiveDate::from_ymd_opt(
            i32::try_from(date.year()).ok()?,
            date.month().into(),
            date.day().into(),
        )?
        .and_hms_opt(minute / 60, minute % 60, 0)?;
        if let Some(moment) = self.0.from_local_datetime(&wall).earliest() {
            return Some(Timestamp(moment.timestamp_millis()));
        }
        // The clock skips this time: with the offset of before the change it is
        // as much later as the clock moves on.
        let before = self
            .0
            .from_local_datetime(&(wall - TimeDelta::hours(3)))
            .earliest()?;
        let offset_ms = i64::from(before.offset().fix().local_minus_utc()) * 1_000;
        Some(Timestamp(wall.and_utc().timestamp_millis() - offset_ms))
    }
}

impl<Zone: TimeZone + Send + Sync> LocalCalendar for ZoneCalendar<Zone> {
    fn local_time(&self, at: Timestamp) -> LocalTime {
        self.wall(at).map_or_else(
            || UTC.local_time(at),
            |wall| LocalTime {
                weekday: Weekday::of(self.local_date(at)),
                minute_of_day: (wall.hour() * 60 + wall.minute()) as u16,
            },
        )
    }

    fn local_date(&self, at: Timestamp) -> CalendarDate {
        self.wall(at)
            .and_then(|wall| {
                CalendarDate::new(wall.year().into(), wall.month() as u8, wall.day() as u8)
            })
            .unwrap_or_else(|| UTC.local_date(at))
    }

    fn moment_at(&self, date: CalendarDate, minute_of_day: u16) -> Timestamp {
        self.moment(date, minute_of_day)
            .unwrap_or_else(|| UTC.moment_at(date, minute_of_day))
    }
}

#[cfg(test)]
mod tests {
    use chrono::{DateTime, FixedOffset, MappedLocalTime};

    use super::*;

    /// Amsterdam in 2027: the clock goes from 02:00 to 03:00 on 28 March, and
    /// from 03:00 back to 02:00 on 31 October.
    #[derive(Clone)]
    struct Amsterdam;

    fn hours(hours: i32) -> FixedOffset {
        FixedOffset::east_opt(hours * 3_600).unwrap()
    }

    impl TimeZone for Amsterdam {
        type Offset = FixedOffset;

        fn from_offset(_offset: &FixedOffset) -> Self {
            Amsterdam
        }

        fn offset_from_local_date(&self, local: &NaiveDate) -> MappedLocalTime<FixedOffset> {
            self.offset_from_local_datetime(&local.and_hms_opt(0, 0, 0).unwrap())
        }

        fn offset_from_local_datetime(
            &self,
            local: &NaiveDateTime,
        ) -> MappedLocalTime<FixedOffset> {
            let holds = |offset: FixedOffset| {
                self.offset_from_utc_datetime(&(*local - offset)) == offset
            };
            match (holds(hours(2)), holds(hours(1))) {
                (true, true) => MappedLocalTime::Ambiguous(hours(2), hours(1)),
                (true, false) => MappedLocalTime::Single(hours(2)),
                (false, true) => MappedLocalTime::Single(hours(1)),
                (false, false) => MappedLocalTime::None,
            }
        }

        fn offset_from_utc_date(&self, utc: &NaiveDate) -> FixedOffset {
            self.offset_from_utc_datetime(&utc.and_hms_opt(0, 0, 0).unwrap())
        }

        fn offset_from_utc_datetime(&self, utc: &NaiveDateTime) -> FixedOffset {
            let change = |month, day| {
                NaiveDate::from_ymd_opt(2027, month, day)
                    .unwrap()
                    .and_hms_opt(1, 0, 0)
                    .unwrap()
            };
            hours(if (change(3, 28)..change(10, 31)).contains(utc) {
                2
            } else {
                1
            })
        }
    }

    #[test]
    fn a_day_ahead_has_its_own_offset_and_the_day_the_clock_changes_too() {
        let calendar = ZoneCalendar(Amsterdam);
        let moment = |text: &str| {
            Timestamp(DateTime::parse_from_rfc3339(text).unwrap().timestamp_millis())
        };
        for (date, minute, expected) in [
            // Set in winter, due in summer.
            ("2027-07-01", 420, "2027-07-01T07:00:00+02:00"),
            ("2027-12-01", 420, "2027-12-01T07:00:00+01:00"),
            ("2027-03-28", 420, "2027-03-28T07:00:00+02:00"),
            // 02:30 is skipped in March, and comes twice in October.
            ("2027-03-28", 150, "2027-03-28T03:30:00+02:00"),
            ("2027-10-31", 150, "2027-10-31T02:30:00+02:00"),
        ] {
            assert_eq!(
                calendar.moment_at(date.parse().unwrap(), minute),
                moment(expected)
            );
        }
        let late = moment("2027-07-01T23:30:00+02:00");
        assert_eq!(calendar.local_date(late).to_string(), "2027-07-01");
        assert_eq!(
            calendar.local_time(late),
            LocalTime {
                weekday: Weekday::Thursday,
                minute_of_day: 23 * 60 + 30,
            }
        );
        // The next day is counted on the calendar: this one has 23 hours.
        assert_eq!(
            calendar.next_day_at(moment("2027-03-28T00:30:00+01:00"), 420),
            moment("2027-03-29T07:00:00+02:00")
        );
    }
}
