//! The parts that join notifications and feedback to the rest of the server: the
//! device sender, the directory, the household calendar and the settings they read.

use std::sync::{Arc, RwLock};

use heem_core::notifications::{
    DEFAULT_MORNING_MINUTE, Directory, FixedOffsetCalendar, LocalCalendar, LocalTime, RoutingRule,
    WeeklySchedule,
};
use heem_core::settings::SettingOwner;
use heem_protocol::Envelope;
use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use jiff::tz::TimeZone;
use rusqlite::{OptionalExtension, params, params_from_iter};
use serde::de::DeserializeOwned;

use crate::connection::Registry;
use crate::db::Database;
use crate::identity::{desktops_in, phone_in, web_apps_in};
use crate::notifications::{DEFAULT_SETTLED_KEPT_DAYS, DeviceSender, NotificationService};
use crate::settings::SqliteSettingStore;

/// The household setting that holds the time zone, as an IANA name such as `Europe/Amsterdam`.
pub const HOUSEHOLD_TIME_ZONE_SETTING: &str = "household_time_zone";

/// The household setting that says the time zone was taken from a device and that no
/// admin has saved it yet. The settings service keeps it; it goes with the zone.
pub const TIME_ZONE_FROM_DEVICE_SETTING: &str = "household_time_zone_from_device";

/// Whether the server knows the time zone with this name.
pub fn is_known_time_zone(name: &str) -> bool {
    TimeZone::get(name).is_ok()
}

/// The household setting that holds the routing rules, as a JSON list.
pub const NOTIFICATION_ROUTING_RULES_SETTING: &str =
    heem_core::settings::NOTIFICATION_ROUTING_RULES;

/// The household setting that holds after how many days a settled notification leaves for
/// the history.
const SETTLED_NOTIFICATIONS_KEPT_DAYS_SETTING: &str = "settled_notifications_kept_days";

/// The person and device setting that holds the quiet hours, as a JSON weekly schedule.
pub const QUIET_HOURS_SETTING: &str = "quiet_hours";

/// The person setting that holds the morning time, as the minute of the day.
pub const MORNING_TIME_SETTING: &str = "morning_time";

/// Sends to a device through the live connections.
pub struct RegistryDeviceSender {
    connections: Arc<Registry>,
}

impl RegistryDeviceSender {
    /// A sender over the connections.
    pub fn new(connections: Arc<Registry>) -> Self {
        Self { connections }
    }
}

impl DeviceSender for RegistryDeviceSender {
    fn send(&self, device: &DeviceId, envelope: Envelope) {
        self.connections.send_to_device(device, envelope);
    }
}

/// The people and devices of the household, read from the identity tables on
/// every call. Removed people and revoked devices do not count, and nothing is sent to a
/// device that is signed out.
pub struct TableDirectory {
    db: Database,
}

impl TableDirectory {
    /// A directory over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Every device of the household, personal or not.
    pub fn devices(&self) -> Vec<DeviceId> {
        self.strings(
            "SELECT device_id FROM devices WHERE revoked_at IS NULL",
            None,
        )
        .into_iter()
        .map(DeviceId)
        .collect()
    }

    fn strings(&self, sql: &str, parameter: Option<&str>) -> Vec<String> {
        let result = self.db.with(|connection| {
            let mut statement = connection.prepare(sql)?;
            let rows = statement.query_map(params_from_iter(parameter), |row| row.get(0))?;
            rows.collect::<Result<Vec<String>, _>>()
        });
        result.unwrap_or_else(|error| {
            tracing::error!("cannot read the directory: {error}");
            Vec::new()
        })
    }

    fn one_string(&self, sql: &str, parameter: &str) -> Option<String> {
        let result = self.db.with(|connection| {
            connection
                .query_row(sql, params![parameter], |row| row.get(0))
                .optional()
        });
        result.unwrap_or_else(|error| {
            tracing::error!("cannot read the directory: {error}");
            None
        })
    }

    /// The one row a name finds, or none when it finds none or more than one:
    /// a name that two share never picks one of them.
    fn only_string(&self, sql: &str, parameter: &str) -> Option<String> {
        let mut found = self.strings(sql, Some(parameter));
        (found.len() == 1).then(|| found.remove(0))
    }
}

impl Directory for TableDirectory {
    fn person_of_device(&self, device: &DeviceId) -> Option<PersonId> {
        self.one_string(
            "SELECT person_id FROM devices WHERE device_id = ?1 AND revoked_at IS NULL",
            &device.0,
        )
        .map(PersonId)
    }

    fn is_household_device(&self, device: &DeviceId) -> bool {
        self.one_string(
            "SELECT device_id FROM devices \
             WHERE device_id = ?1 AND device_kind = 'household' AND revoked_at IS NULL",
            &device.0,
        )
        .is_some()
    }

    fn device_is_removed(&self, device: &DeviceId) -> bool {
        self.one_string(
            // Removing a person does not revoke their devices. One that is signed out gets
            // nothing either, until it is set up again.
            "SELECT d.device_id FROM devices d LEFT JOIN people p ON p.person_id = d.person_id \
             WHERE d.device_id = ?1 AND (d.revoked_at IS NOT NULL \
                OR d.signed_out_at IS NOT NULL OR p.removed_at IS NOT NULL)",
            &device.0,
        )
        .is_some()
    }

    fn person_is_removed(&self, person: &PersonId) -> bool {
        self.one_string(
            "SELECT person_id FROM people WHERE person_id = ?1 AND removed_at IS NOT NULL",
            &person.0,
        )
        .is_some()
    }

    fn phone_of(&self, person: &PersonId) -> Option<DeviceId> {
        self.db
            .with(|connection| phone_in(connection, person))
            .unwrap_or_else(|error| {
                tracing::error!("cannot read the directory: {error}");
                None
            })
    }

    fn desktops_of(&self, person: &PersonId) -> Vec<DeviceId> {
        self.db
            .with(|connection| desktops_in(connection, person))
            .unwrap_or_else(|error| {
                tracing::error!("cannot read the directory: {error}");
                Vec::new()
            })
    }

    fn web_apps_of(&self, person: &PersonId) -> Vec<DeviceId> {
        self.db
            .with(|connection| web_apps_in(connection, person))
            .unwrap_or_else(|error| {
                tracing::error!("cannot read the directory: {error}");
                Vec::new()
            })
    }

    fn admins(&self) -> Vec<PersonId> {
        self.strings(
            "SELECT person_id FROM people WHERE role = 'admin' AND removed_at IS NULL",
            None,
        )
        .into_iter()
        .map(PersonId)
        .collect()
    }

    fn devices_of(&self, person: &PersonId) -> Vec<DeviceId> {
        self.strings(
            "SELECT device_id FROM devices \
             WHERE person_id = ?1 AND revoked_at IS NULL AND signed_out_at IS NULL",
            Some(&person.0),
        )
        .into_iter()
        .map(DeviceId)
        .collect()
    }

    fn people(&self) -> Vec<PersonId> {
        self.strings(
            "SELECT person_id FROM people WHERE removed_at IS NULL",
            None,
        )
        .into_iter()
        .map(PersonId)
        .collect()
    }

    fn may_say_more(&self, device: &DeviceId, person: &PersonId) -> bool {
        let result = self.db.with(|connection| {
            connection.query_row(
                // The choice of a removed person stays stored, and counts again when they return.
                "SELECT EXISTS (SELECT 1 FROM person_devices_that_say_more m \
                 JOIN people p ON p.person_id = m.person_id \
                 WHERE m.person_id = ?1 AND m.device_id = ?2 AND p.removed_at IS NULL)",
                params![person.0, device.0],
                |row| row.get(0),
            )
        });
        result.unwrap_or_else(|error| {
            tracing::error!("cannot read what a household device may say: {error}");
            false
        })
    }

    fn person_name(&self, person: &PersonId) -> Option<String> {
        self.one_string(
            "SELECT person_name FROM people WHERE person_id = ?1 AND removed_at IS NULL \
             AND person_name <> ''",
            &person.0,
        )
    }

    fn find_person(&self, name_or_id: &str) -> Option<PersonId> {
        self.only_string(
            "SELECT person_id FROM people \
             WHERE (lower(person_id) = lower(?1) OR email = lower(?1)) AND removed_at IS NULL",
            name_or_id,
        )
        .or_else(|| {
            // "Guest" is the guest among the choices of a card, never a member.
            if name_or_id.eq_ignore_ascii_case("guest") {
                return None;
            }
            self.only_string(
                "SELECT person_id FROM people \
                 WHERE lower(person_name) = lower(?1) AND removed_at IS NULL",
                name_or_id,
            )
        })
        .map(PersonId)
    }

    fn find_device(&self, name_or_id: &str) -> Option<DeviceId> {
        // An id wins, so a device named like another's id never hides it.
        self.only_string(
            "SELECT device_id FROM devices \
             WHERE lower(device_id) = lower(?1) AND revoked_at IS NULL \
               AND signed_out_at IS NULL",
            name_or_id,
        )
        .or_else(|| {
            self.only_string(
                "SELECT device_id FROM devices \
                 WHERE lower(device_name) = lower(?1) AND revoked_at IS NULL \
                   AND signed_out_at IS NULL",
                name_or_id,
            )
        })
        .map(DeviceId)
    }
}

/// The household's calendar in an IANA time zone. UTC until a zone is set.
pub struct HouseholdCalendar {
    zone: RwLock<TimeZone>,
}

impl HouseholdCalendar {
    /// A calendar in UTC.
    pub fn new() -> Self {
        Self {
            zone: RwLock::new(TimeZone::UTC),
        }
    }

    /// A calendar in this zone. `None` for a name that is not known.
    pub fn in_zone(name: &str) -> Option<Self> {
        let zone = TimeZone::get(name).ok()?;
        Some(Self {
            zone: RwLock::new(zone),
        })
    }

    /// Change the zone. An unknown name leaves UTC.
    pub fn set_zone(&self, name: Option<&str>) {
        let zone = match name.map(TimeZone::get) {
            Some(Ok(zone)) => zone,
            Some(Err(error)) => {
                tracing::warn!("unknown household time zone: {error}");
                TimeZone::UTC
            }
            None => TimeZone::UTC,
        };
        *self.zone.write().unwrap() = zone;
    }

    /// The IANA name of the zone it reads now, such as `Europe/Amsterdam`.
    pub fn zone_name(&self) -> String {
        let zone = self.zone.read().unwrap();
        zone.iana_name().unwrap_or("UTC").to_owned()
    }
}

impl Default for HouseholdCalendar {
    fn default() -> Self {
        Self::new()
    }
}

const UTC: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 0 };

impl LocalCalendar for HouseholdCalendar {
    fn local_time(&self, at: Timestamp) -> LocalTime {
        let zone = self.zone.read().unwrap().clone();
        let Ok(moment) = jiff::Timestamp::from_millisecond(at.0) else {
            return UTC.local_time(at);
        };
        let local = zone.to_datetime(moment);
        LocalTime {
            weekday: weekday(local.weekday()),
            minute_of_day: (local.hour() as u16) * 60 + local.minute() as u16,
        }
    }

    fn local_date(&self, at: Timestamp) -> CalendarDate {
        let zone = self.zone.read().unwrap().clone();
        jiff::Timestamp::from_millisecond(at.0)
            .ok()
            .and_then(|moment| {
                let date = zone.to_datetime(moment).date();
                CalendarDate::new(date.year().into(), date.month() as u8, date.day() as u8)
            })
            .unwrap_or_else(|| UTC.local_date(at))
    }

    fn moment_at(&self, date: CalendarDate, minute_of_day: u16) -> Timestamp {
        let zone = self.zone.read().unwrap().clone();
        let moment = || {
            let day = jiff::civil::Date::new(
                date.year().try_into().ok()?,
                date.month() as i8,
                date.day() as i8,
            )
            .ok()?;
            let wall = day.at((minute_of_day / 60) as i8, (minute_of_day % 60) as i8, 0, 0);
            // A skipped time is as much later, and one that comes twice is the first.
            let zoned = wall.to_zoned(zone).ok()?;
            Some(Timestamp(zoned.timestamp().as_millisecond()))
        };
        moment().unwrap_or_else(|| UTC.moment_at(date, minute_of_day))
    }
}

fn weekday(day: jiff::civil::Weekday) -> heem_core::notifications::Weekday {
    use heem_core::notifications::Weekday;
    match day {
        jiff::civil::Weekday::Monday => Weekday::Monday,
        jiff::civil::Weekday::Tuesday => Weekday::Tuesday,
        jiff::civil::Weekday::Wednesday => Weekday::Wednesday,
        jiff::civil::Weekday::Thursday => Weekday::Thursday,
        jiff::civil::Weekday::Friday => Weekday::Friday,
        jiff::civil::Weekday::Saturday => Weekday::Saturday,
        jiff::civil::Weekday::Sunday => Weekday::Sunday,
    }
}

/// Read a setting and decode it. A missing or unreadable value is `None`.
fn stored<T: DeserializeOwned>(
    settings: &SqliteSettingStore,
    owner: &SettingOwner,
    setting_key: &str,
) -> Option<T> {
    match settings.value(owner, setting_key) {
        Ok(Some(value)) => match serde_json::from_value(value) {
            Ok(decoded) => Some(decoded),
            Err(error) => {
                tracing::warn!("cannot read the setting {setting_key}: {error}");
                None
            }
        },
        Ok(None) => None,
        Err(error) => {
            tracing::warn!("cannot read the setting {setting_key}: {error}");
            None
        }
    }
}

/// Read the household's time zone into the calendar.
pub fn load_time_zone(settings: &SqliteSettingStore, calendar: &HouseholdCalendar) {
    let zone: Option<String> = stored(
        settings,
        &SettingOwner::Household,
        HOUSEHOLD_TIME_ZONE_SETTING,
    );
    calendar.set_zone(zone.as_deref());
}

/// How the household wants its assistants to talk, when it chose words of its own.
pub fn household_way_of_talking(settings: &SqliteSettingStore) -> Option<String> {
    stored(
        settings,
        &SettingOwner::Household,
        "assistant_way_of_talking",
    )
}

/// Load the routing rules, quiet hours and morning times from the settings into the
/// service. Called at start and again every minute.
pub fn load_notification_settings(
    settings: &SqliteSettingStore,
    service: &NotificationService,
    directory: &TableDirectory,
) {
    // A removed or unreadable setting goes back to its default, so removing a
    // value takes effect without a restart.
    let rules = stored::<Vec<RoutingRule>>(
        settings,
        &SettingOwner::Household,
        NOTIFICATION_ROUTING_RULES_SETTING,
    );
    service.set_rules(rules.unwrap_or_default());
    let kept_days = stored::<u32>(
        settings,
        &SettingOwner::Household,
        SETTLED_NOTIFICATIONS_KEPT_DAYS_SETTING,
    );
    service.set_settled_kept_days(kept_days.unwrap_or(DEFAULT_SETTLED_KEPT_DAYS));
    for person in directory.people() {
        let owner = SettingOwner::Person(person.clone());
        let schedule = stored::<WeeklySchedule>(settings, &owner, QUIET_HOURS_SETTING);
        service.set_person_quiet(person.clone(), schedule.unwrap_or_default());
        let minute = stored::<u16>(settings, &owner, MORNING_TIME_SETTING);
        service.set_person_morning(person, minute.unwrap_or(DEFAULT_MORNING_MINUTE));
    }
    for device in directory.devices() {
        let owner = SettingOwner::Device(device.clone());
        let schedule = stored::<WeeklySchedule>(settings, &owner, QUIET_HOURS_SETTING);
        service.set_device_quiet(device, schedule.unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use heem_core::fakes::FakeClock;
    use heem_core::notifications::Weekday;
    use heem_core::timers::next_repeat;
    use heem_protocol::people::Role;
    use heem_protocol::session::Capabilities;
    use heem_protocol::signin::DeviceKind;

    use super::*;
    use crate::identity::{Identity, NewDevice};

    #[test]
    fn a_device_is_removed_with_its_person_too() {
        let db = Database::open_in_memory().unwrap();
        let identity = Identity::new(db.clone(), Arc::new(FakeClock::new(Timestamp(1_000))));
        let directory = TableDirectory::new(db);
        identity.create_first_admin("a@example.org").unwrap();
        let member = identity
            .invite_person("b@example.org", Role::Member)
            .unwrap()
            .id;
        let add = |name: &str, kind: DeviceKind, person: Option<PersonId>| {
            let id = DeviceId(name.to_owned());
            identity
                .register_device(NewDevice {
                    id: id.clone(),
                    kind,
                    person,
                    name: name.to_owned(),
                    room: None,
                    capabilities: Capabilities::default(),
                })
                .unwrap();
            id
        };
        let phone = add("phone", DeviceKind::Personal, Some(member.clone()));
        let tablet = add("tablet", DeviceKind::Household, None);

        assert!(!directory.person_is_removed(&member));
        assert!(!directory.device_is_removed(&phone));
        assert!(!directory.device_is_removed(&tablet));
        // One that never was is not known to be removed.
        assert!(!directory.device_is_removed(&DeviceId("other".to_owned())));

        directory
            .db
            .with(|connection| {
                connection.execute(
                    "INSERT INTO person_devices_that_say_more (person_id, device_id) \
                     VALUES (?1, ?2)",
                    params![member.0, tablet.0],
                )
            })
            .unwrap();
        assert!(directory.may_say_more(&tablet, &member));

        identity.remove_person(&member).unwrap();
        assert!(directory.person_is_removed(&member));
        assert!(directory.device_is_removed(&phone));
        // The tablet says nothing more of somebody who is gone.
        assert!(!directory.may_say_more(&tablet, &member));
        assert!(identity.revoke_device(&tablet).unwrap());
        assert!(directory.device_is_removed(&tablet));
    }

    #[test]
    fn a_signed_out_phone_gets_nothing_and_rings_nothing() {
        use heem_core::timers::TimerCopyHolders;
        use heem_protocol::signin::DeviceForm;

        let db = Database::open_in_memory().unwrap();
        let identity = Identity::new(db.clone(), Arc::new(FakeClock::new(Timestamp(1_000))));
        let directory = TableDirectory::new(db.clone());
        let copies = crate::timers::TableCopyHolders::new(db);
        let first_admin = identity.create_first_admin("a@example.org").unwrap();
        let ann = first_admin.unwrap().id;
        let phone = DeviceId("phone".to_owned());
        identity
            .register_device(NewDevice {
                id: phone.clone(),
                kind: DeviceKind::Personal,
                person: Some(ann.clone()),
                name: "Phone".to_owned(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap();
        identity.set_device_form(&phone, DeviceForm::Phone).unwrap();
        assert_eq!(directory.devices_of(&ann), vec![phone.clone()]);
        assert_eq!(directory.phone_of(&ann), Some(phone.clone()));
        assert!(copies.holds_own_copy(&phone));

        assert!(identity.sign_out_device(&phone).unwrap());
        assert!(directory.devices_of(&ann).is_empty());
        assert_eq!(directory.phone_of(&ann), None);
        assert_eq!(directory.find_device("Phone"), None);
        assert!(directory.device_is_removed(&phone));
        assert!(!copies.holds_own_copy(&phone));
    }

    /// The moment of a wall-clock time with its offset, such as `2027-03-28T03:30+02`.
    fn moment(text: &str) -> Timestamp {
        Timestamp(text.parse::<jiff::Timestamp>().unwrap().as_millisecond())
    }

    /// In Amsterdam the clock goes from 02:00 to 03:00 on 28 March 2027, and
    /// from 03:00 back to 02:00 on 31 October 2027.
    #[test]
    fn an_alarm_keeps_its_time_and_misses_no_day_when_the_clock_changes() {
        let calendar = HouseholdCalendar::new();
        assert_eq!(calendar.zone_name(), "UTC");
        calendar.set_zone(Some("Europe/Amsterdam"));
        assert_eq!(calendar.zone_name(), "Europe/Amsterdam");
        let every_day = [
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Wednesday,
            Weekday::Thursday,
            Weekday::Friday,
            Weekday::Saturday,
            Weekday::Sunday,
        ];
        let after = |minute, from: &str| next_repeat(minute, &every_day, moment(from), &calendar);

        // 07:00 stays 07:00, over both changes.
        let seven = 7 * 60;
        for (from, next) in [
            ("2027-03-27T07:00+01", "2027-03-28T07:00+02"),
            ("2027-03-28T07:00+02", "2027-03-29T07:00+02"),
            ("2027-10-30T07:00+02", "2027-10-31T07:00+01"),
            ("2027-10-31T07:00+01", "2027-11-01T07:00+01"),
            // 24 hours before these is not the day before: the old step got them wrong.
            ("2027-03-29T00:30+02", "2027-03-29T07:00+02"),
            ("2027-10-31T23:30+01", "2027-11-01T07:00+01"),
        ] {
            assert_eq!(after(seven, from), moment(next), "after {from}");
        }

        // 02:30 does not exist in March: it rings at 03:30, once, and the next
        // day at 02:30 again.
        let half_past_two = 2 * 60 + 30;
        for (from, next) in [
            ("2027-03-27T02:30+01", "2027-03-28T03:30+02"),
            ("2027-03-28T03:30+02", "2027-03-29T02:30+02"),
            // It comes twice in October: it rings the first time only.
            ("2027-10-30T02:30+02", "2027-10-31T02:30+02"),
            ("2027-10-31T02:30+02", "2027-11-01T02:30+01"),
        ] {
            assert_eq!(after(half_past_two, from), moment(next), "after {from}");
        }

        // A day set in winter for the summer has the summer's clock.
        assert_eq!(
            calendar.moment_at("2027-07-01".parse().unwrap(), seven),
            moment("2027-07-01T07:00+02")
        );
        // The household's day, not the server's (UTC).
        assert_eq!(
            calendar.local_date(moment("2026-12-31T23:30Z")).to_string(),
            "2027-01-01"
        );
    }
}
