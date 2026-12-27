//! The calendar of the time zone this device is set to, summer time included.

use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, Offset, TimeDelta, TimeZone, Timelike};
use heem_core::notifications::schedule::{FixedOffsetCalendar, LocalCalendar, LocalTime, Weekday};
use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::Timestamp;

use crate::storage::DeviceStore;

const UTC: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 0 };

/// The calendar of the time zone this device is set to.
pub(crate) struct SystemCalendar;

/// The calendar of the time zone this device is set to now. The server's own
/// next occurrence, in `timer.rang` and `timer.stopped`, still wins over the one
/// a device works out, so a device in another zone than the household follows it.
pub(crate) fn system_calendar() -> SystemCalendar {
    SystemCalendar
}

/// The calendar an alarm of this device follows: the household's time zone, as
/// the synced setting has it, also while the device is in another zone or
/// offline. Without one, the zone the device is set to.
pub(crate) fn household_calendar(store: &DeviceStore) -> DeviceCalendar {
    let name = store
        .household_time_zone()
        .inspect_err(|error| eprintln!("heem: could not read the household's time zone: {error}"))
        .ok()
        .flatten();
    let Some(name) = name else {
        return DeviceCalendar::System;
    };
    match zone_named(&name) {
        Some(zone) => DeviceCalendar::Household(zone),
        None => {
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| eprintln!("heem: the household's time zone {name} is not known"));
            DeviceCalendar::System
        }
    }
}

/// The zone, from the system or from the zones in the app.
fn zone_named(name: &str) -> Option<jiff::tz::TimeZone> {
    jiff::tz::TimeZone::get(name)
        .or_else(|_| jiff::tz::TimeZoneDatabase::bundled().get(name))
        .ok()
}

/// See [`household_calendar`].
pub(crate) enum DeviceCalendar {
    Household(jiff::tz::TimeZone),
    System,
}

/// What the clock reads in `zone`. The rules are the server's (`HouseholdCalendar`).
fn in_zone(zone: &jiff::tz::TimeZone, at: Timestamp) -> Option<jiff::civil::DateTime> {
    let moment = jiff::Timestamp::from_millisecond(at.0).ok()?;
    Some(zone.to_datetime(moment))
}

impl LocalCalendar for DeviceCalendar {
    fn local_time(&self, at: Timestamp) -> LocalTime {
        let wall = match self {
            Self::Household(zone) => in_zone(zone, at),
            Self::System => return SystemCalendar.local_time(at),
        };
        wall.map_or_else(
            || UTC.local_time(at),
            |wall| LocalTime {
                weekday: Weekday::of(self.local_date(at)),
                minute_of_day: (wall.hour() as u16) * 60 + wall.minute() as u16,
            },
        )
    }

    fn local_date(&self, at: Timestamp) -> CalendarDate {
        let wall = match self {
            Self::Household(zone) => in_zone(zone, at),
            Self::System => return SystemCalendar.local_date(at),
        };
        wall.and_then(|wall| {
            CalendarDate::new(wall.year().into(), wall.month() as u8, wall.day() as u8)
        })
        .unwrap_or_else(|| UTC.local_date(at))
    }

    fn moment_at(&self, date: CalendarDate, minute_of_day: u16) -> Timestamp {
        let zone = match self {
            Self::Household(zone) => zone,
            Self::System => return SystemCalendar.moment_at(date, minute_of_day),
        };
        let moment = || {
            let day = jiff::civil::Date::new(
                date.year().try_into().ok()?,
                date.month() as i8,
                date.day() as i8,
            )
            .ok()?;
            let wall = day.at((minute_of_day / 60) as i8, (minute_of_day % 60) as i8, 0, 0);
            // A skipped time is as much later, and one that comes twice is the first.
            let zoned = wall.to_zoned(zone.clone()).ok()?;
            Some(Timestamp(zoned.timestamp().as_millisecond()))
        };
        moment().unwrap_or_else(|| UTC.moment_at(date, minute_of_day))
    }
}

/// What the clock on the wall reads at `at`.
fn wall(at: Timestamp) -> Option<NaiveDateTime> {
    let moment = DateTime::from_timestamp_millis(at.0)?;
    Some(moment.with_timezone(&chrono::Local).naive_local())
}

/// The moment the clock on the wall reads `minute_of_day` on `date`.
///
/// chrono is asked only which offset holds at a moment, never the other way
/// round: for a time that comes twice its answer has the later one first, and it
/// calls the first minute after the change one that comes twice too.
fn moment(date: CalendarDate, minute_of_day: u16) -> Option<Timestamp> {
    let minute = u32::from(minute_of_day);
    let clock = NaiveDate::from_ymd_opt(
        i32::try_from(date.year()).ok()?,
        date.month().into(),
        date.day().into(),
    )?
    .and_hms_opt(minute / 60, minute % 60, 0)?;
    // With the offset of a day before and of a day after: around a change the
    // two differ.
    let with_offset_at = |day: TimeDelta| {
        let near = clock.checked_add_signed(day)?;
        let offset = chrono::Local.offset_from_utc_datetime(&near).fix();
        let seconds = i64::from(offset.local_minus_utc());
        Some(Timestamp(
            clock.and_utc().timestamp_millis() - seconds * 1_000,
        ))
    };
    let before = with_offset_at(TimeDelta::days(-1))?;
    let after = with_offset_at(TimeDelta::days(1))?;
    // The first moment that reads so. A skipped time is never read: with the
    // offset of before the change it is as much later as the clock moves on.
    [before.min(after), before.max(after)]
        .into_iter()
        .find(|at| wall(*at) == Some(clock))
        .or(Some(before))
}

impl LocalCalendar for SystemCalendar {
    fn local_time(&self, at: Timestamp) -> LocalTime {
        wall(at).map_or_else(
            || UTC.local_time(at),
            |wall| LocalTime {
                weekday: Weekday::of(self.local_date(at)),
                minute_of_day: (wall.hour() * 60 + wall.minute()) as u16,
            },
        )
    }

    fn local_date(&self, at: Timestamp) -> CalendarDate {
        wall(at)
            .and_then(|wall| {
                CalendarDate::new(wall.year().into(), wall.month() as u8, wall.day() as u8)
            })
            .unwrap_or_else(|| UTC.local_date(at))
    }

    fn moment_at(&self, date: CalendarDate, minute_of_day: u16) -> Timestamp {
        moment(date, minute_of_day).unwrap_or_else(|| UTC.moment_at(date, minute_of_day))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_zones_are_in_the_app() {
        let zones = jiff::tz::TimeZoneDatabase::bundled();
        assert!(zones.get("Europe/Amsterdam").is_ok());
        assert!(zone_named("No/Such_Place").is_none());
    }

    const IN_AMSTERDAM: &str = "HEEM_TEST_IN_AMSTERDAM";
    const RAN: &str = "ran in Amsterdam";

    /// Runs itself again with the time zone set, so the real rules of the zone
    /// are read as the app reads them. In 2027 the clock goes from 02:00 to 03:00
    /// on 28 March, and from 03:00 back to 02:00 on 31 October.
    #[test]
    fn the_day_the_clock_changes_follows_the_rules_of_the_zone() {
        if std::env::var_os(IN_AMSTERDAM).is_none() {
            let name =
                "system_calendar::tests::the_day_the_clock_changes_follows_the_rules_of_the_zone";
            let run = std::process::Command::new(std::env::current_exe().unwrap())
                .args([name, "--exact", "--nocapture"])
                .env("TZ", "Europe/Amsterdam")
                .env(IN_AMSTERDAM, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&run.stdout);
            assert!(
                run.status.success() && said.contains(RAN),
                "{said}{}",
                String::from_utf8_lossy(&run.stderr)
            );
            return;
        }
        let calendar = system_calendar();
        let at = |text: &str| {
            Timestamp(
                DateTime::parse_from_rfc3339(text)
                    .unwrap()
                    .timestamp_millis(),
            )
        };
        for (date, minute, expected) in [
            // Set in winter, due in summer.
            ("2027-07-01", 420, "2027-07-01T07:00:00+02:00"),
            ("2027-12-01", 420, "2027-12-01T07:00:00+01:00"),
            // Forward: 02:00 to 02:59 do not exist.
            ("2027-03-28", 119, "2027-03-28T01:59:00+01:00"),
            ("2027-03-28", 120, "2027-03-28T03:00:00+02:00"),
            ("2027-03-28", 150, "2027-03-28T03:30:00+02:00"),
            ("2027-03-28", 180, "2027-03-28T03:00:00+02:00"),
            ("2027-03-28", 420, "2027-03-28T07:00:00+02:00"),
            // Back: 02:00 to 02:59 come twice, and 03:00 comes once.
            ("2027-10-31", 119, "2027-10-31T01:59:00+02:00"),
            ("2027-10-31", 120, "2027-10-31T02:00:00+02:00"),
            ("2027-10-31", 150, "2027-10-31T02:30:00+02:00"),
            ("2027-10-31", 180, "2027-10-31T03:00:00+01:00"),
            ("2027-10-31", 420, "2027-10-31T07:00:00+01:00"),
        ] {
            assert_eq!(
                calendar.moment_at(date.parse().unwrap(), minute),
                at(expected),
                "{date} at minute {minute}"
            );
        }
        let late = at("2027-07-01T23:30:00+02:00");
        assert_eq!(calendar.local_date(late).to_string(), "2027-07-01");
        assert_eq!(calendar.local_time(late).minute_of_day, 23 * 60 + 30);
        println!("{RAN}");
    }
}
