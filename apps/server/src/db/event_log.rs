//! The event logs and the device positions, stored in SQLite.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::settings::{NOTIFICATION_ROUTING_RULES, SettingOwner, record_key};
use heem_core::sync::positions::Positions;
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Timestamp, Version};
use heem_protocol::sync::LogEvent;
use rusqlite::{OptionalExtension, params};

use super::devices::{DeviceAccess, Devices};
use super::shares::{event_is_in_share, owner_is_here, owners_sharing_with};
use super::{Database, log_key};

/// The [`EventLog`] and [`Positions`] on top of the SQLite database.
pub struct SqliteEventLog {
    db: Database,
    devices: Arc<dyn Devices>,
    clock: Arc<dyn Clock>,
}

impl SqliteEventLog {
    /// Event logs in this database. `devices` says what each device may follow.
    pub fn new(db: Database, devices: Arc<dyn Devices>, clock: Arc<dyn Clock>) -> Self {
        Self { db, devices, clock }
    }

    /// Where a change of this person was stored before, in the household's log or
    /// their own. A device whose answer was lost sends a change again, also after
    /// the person lost the right to make it: it stands all the same.
    pub fn stored_before(
        &self,
        person: Option<&PersonId>,
        change: &ChangeId,
    ) -> Result<Option<Seq>, PortError> {
        let own = person.map(|person| log_key(&LogId::Person(person.clone())));
        let seq: Option<i64> = self.db.with(|c| {
            c.query_row(
                "SELECT seq FROM events WHERE log IN (?1, ?2) AND change_id = ?3 AND by_person IS ?4",
                params![
                    log_key(&LogId::Household),
                    own,
                    change.0,
                    person.map(|person| &person.0)
                ],
                |row| row.get(0),
            )
            .optional()
        })?;
        Ok(seq.map(|seq| Seq(seq as u64)))
    }

    /// The same, for a change this person made in another person's log: it stands also after
    /// the share that let them make it ended.
    pub fn stored_before_in(
        &self,
        log: &LogId,
        person: &PersonId,
        change: &ChangeId,
    ) -> Result<Option<Seq>, PortError> {
        let seq: Option<i64> = self.db.with(|c| {
            c.query_row(
                "SELECT seq FROM events WHERE log = ?1 AND change_id = ?2 AND by_person = ?3",
                params![log_key(log), change.0, person.0],
                |row| row.get(0),
            )
            .optional()
        })?;
        Ok(seq.map(|seq| Seq(seq as u64)))
    }

    pub(super) fn db(&self) -> &Database {
        &self.db
    }

    pub(super) fn devices(&self) -> &dyn Devices {
        &*self.devices
    }

    fn logs_for_access(&self, access: Option<DeviceAccess>) -> Result<Vec<LogId>, PortError> {
        match access {
            None => Ok(Vec::new()),
            Some(DeviceAccess::Household) => Ok(vec![LogId::Household]),
            Some(DeviceAccess::Personal(person)) => {
                let owners = self.db.with(|c| owners_sharing_with(c, &person))?;
                let mut logs = vec![LogId::Person(person.clone()), LogId::Household];
                logs.extend(
                    owners
                        .into_iter()
                        .filter(|owner| *owner != person)
                        .map(LogId::Person),
                );
                Ok(logs)
            }
        }
    }
}

pub(super) fn to_i64(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

pub(super) fn row_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<LogEvent> {
    let event_json: String = row.get(5)?;
    Ok(LogEvent {
        seq: Seq(row.get::<_, i64>(0)? as u64),
        kind: row.get(1)?,
        record_key: row.get(2)?,
        by: row.get::<_, Option<String>>(3)?.map(PersonId),
        at: Timestamp(row.get(4)?),
        data: serde_json::from_str(&event_json).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(5, rusqlite::types::Type::Text, Box::new(e))
        })?,
    })
}

/// Append an event inside a transaction of the caller. It does not commit: the caller decides.
pub fn append_in(
    tx: &rusqlite::Transaction<'_>,
    log: &LogId,
    at: Timestamp,
    event: &NewEvent,
) -> rusqlite::Result<Appended> {
    let key = log_key(log);
    let event_json = event.data.to_string();
    if let Some(ChangeId(change)) = &event.change {
        let seq: Option<i64> = tx
            .query_row(
                "SELECT seq FROM events WHERE log = ?1 AND change_id = ?2",
                params![key, change],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(seq) = seq {
            return Ok(Appended::Duplicate(Seq(seq as u64)));
        }
    }
    if let Some(record_key) = &event.record_key
        && (event.creates_record || event.based_on.is_some())
    {
        let version: Option<i64> = tx
            .query_row(
                "SELECT version FROM record_versions WHERE log = ?1 AND record_key = ?2",
                params![key, record_key],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(version) = version
            && (event.creates_record
                || event
                    .based_on
                    .is_some_and(|Version(based_on)| version as u64 > based_on))
        {
            let current: Option<String> = tx
                .query_row(
                    "SELECT event_json FROM events WHERE log = ?1 AND seq = ?2",
                    params![key, version],
                    |r| r.get(0),
                )
                .optional()?;
            let current = current.and_then(|text| serde_json::from_str(&text).ok());
            return Ok(Appended::Refused {
                current,
                version: Version(version as u64),
            });
        }
    }
    let seq: i64 = tx.query_row(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM events WHERE log = ?1",
        params![key],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO events (log, seq, kind, record_key, by_person, at, event_json, change_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            key,
            seq,
            event.kind,
            event.record_key,
            event.by.as_ref().map(|p| &p.0),
            at.0,
            event_json,
            event.change.as_ref().map(|c| &c.0),
        ],
    )?;
    if let Some(record_key) = &event.record_key {
        tx.execute(
            "INSERT INTO record_versions (log, record_key, version) VALUES (?1, ?2, ?3)
             ON CONFLICT (log, record_key) DO UPDATE SET version = excluded.version",
            params![key, record_key, seq],
        )?;
    }
    Ok(Appended::Stored(Seq(seq as u64)))
}

#[async_trait::async_trait]
impl EventLog for SqliteEventLog {
    async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        let at = self.clock.now();
        self.db.with(|c| {
            let tx = c.transaction()?;
            let appended = append_in(&tx, log, at, &event)?;
            tx.commit()?;
            Ok(appended)
        })
    }

    async fn read(
        &self,
        device: &DeviceId,
        log: &LogId,
        after: Seq,
        limit: u32,
    ) -> Result<Vec<LogEvent>, PortError> {
        let access = self.devices.access(device)?;
        let allowed = self.logs_for_access(access.clone())?;
        if !allowed.contains(log) {
            return Err(PortError::refused("this device may not read that log"));
        }
        let key = log_key(log);
        let after = to_i64(after.0);
        // Another person's log is only open through shares: filter to the shared records.
        let shared_with = match (&access, log) {
            (Some(DeviceAccess::Personal(me)), LogId::Person(owner)) if owner != me => {
                Some((owner.0.clone(), me.0.clone()))
            }
            _ => None,
        };
        // The notification rules sit in the household's log, but only an admin reads
        // them (decision 1540). The role is that of this moment.
        let hidden = match log {
            LogId::Household if !self.devices.is_of_admin(device)? => Some(record_key(
                &SettingOwner::Household,
                NOTIFICATION_ROUTING_RULES,
            )),
            _ => None,
        };
        self.db.with(|c| {
            let columns = "seq, kind, record_key, by_person, at, event_json";
            match shared_with {
                None => {
                    let mut statement = c.prepare(&format!(
                        "SELECT {columns} FROM events WHERE log = ?1 AND seq > ?2
                         AND (?4 IS NULL OR record_key IS NOT ?4)
                         ORDER BY seq LIMIT ?3"
                    ))?;
                    statement
                        .query_map(params![key, after, limit, hidden], row_event)?
                        .collect()
                }
                Some((owner, me)) => {
                    let in_share = event_is_in_share!();
                    let owner_is_here = owner_is_here!();
                    let mut statement = c.prepare(&format!(
                        "SELECT {columns} FROM events WHERE log = ?1 AND seq > ?2
                         AND EXISTS (SELECT 1 FROM shares WHERE owner = ?4 AND shared_with = ?5
                                     AND {in_share} AND {owner_is_here})
                         ORDER BY seq LIMIT ?3"
                    ))?;
                    statement
                        .query_map(params![key, after, limit, owner, me], row_event)?
                        .collect()
                }
            }
        })
    }

    async fn logs_for(&self, device: &DeviceId) -> Result<Vec<LogId>, PortError> {
        let access = self.devices.access(device)?;
        self.logs_for_access(access)
    }
}

#[async_trait::async_trait]
impl Positions for SqliteEventLog {
    async fn read_to(&self, device: &DeviceId, log: &LogId) -> Result<Seq, PortError> {
        let key = log_key(log);
        let seq: Option<i64> = self.db.with(|c| {
            c.query_row(
                "SELECT seq FROM positions WHERE device = ?1 AND log = ?2",
                params![device.0, key],
                |r| r.get(0),
            )
            .optional()
        })?;
        Ok(Seq(seq.unwrap_or(0) as u64))
    }

    async fn set_read_to(&self, device: &DeviceId, log: &LogId, seq: Seq) -> Result<(), PortError> {
        let key = log_key(log);
        self.db.with(|c| {
            c.execute(
                "INSERT INTO positions (device, log, seq) VALUES (?1, ?2, ?3)
                 ON CONFLICT (device, log) DO UPDATE SET seq = MAX(seq, excluded.seq)",
                params![device.0, key, to_i64(seq.0)],
            )
            .map(|_| ())
        })
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use heem_core::fakes::FakeClock;
    use serde_json::json;

    use super::super::devices::MemoryDevices;
    use super::*;

    struct Setup {
        db: Database,
        devices: Arc<MemoryDevices>,
        log: SqliteEventLog,
    }

    fn setup() -> Setup {
        let db = Database::open_in_memory().unwrap();
        let devices = Arc::new(MemoryDevices::new());
        let clock = Arc::new(FakeClock::new(Timestamp(1000)));
        let log = SqliteEventLog::new(db.clone(), devices.clone(), clock);
        Setup { db, devices, log }
    }

    fn person(id: &str) -> PersonId {
        PersonId(id.to_string())
    }

    fn device(id: &str) -> DeviceId {
        DeviceId(id.to_string())
    }

    fn event(
        change: Option<&str>,
        record_key: Option<&str>,
        based_on: Option<u64>,
        n: i64,
    ) -> NewEvent {
        NewEvent {
            change: change.map(|c| ChangeId(c.to_string())),
            kind: "test.event".to_string(),
            record_key: record_key.map(str::to_string),
            based_on: based_on.map(Version),
            creates_record: false,
            by: None,
            data: json!({ "n": n }),
        }
    }

    fn count(db: &Database) -> i64 {
        db.with(|c| c.query_row("SELECT count(*) FROM events", [], |r| r.get(0)))
            .unwrap()
    }

    #[test]
    fn append_stores_in_order_and_per_log() {
        let s = setup();
        let a = LogId::Person(person("a"));
        assert_eq!(
            block_on(s.log.append(&a, event(None, None, None, 1))).unwrap(),
            Appended::Stored(Seq(1))
        );
        assert_eq!(
            block_on(s.log.append(&a, event(None, None, None, 2))).unwrap(),
            Appended::Stored(Seq(2))
        );
        assert_eq!(
            block_on(s.log.append(&LogId::Household, event(None, None, None, 3))).unwrap(),
            Appended::Stored(Seq(1))
        );
    }

    #[test]
    fn resend_is_duplicate_and_adds_nothing() {
        let s = setup();
        let log = LogId::Household;
        block_on(s.log.append(&log, event(Some("c1"), None, None, 1))).unwrap();
        block_on(s.log.append(&log, event(None, None, None, 2))).unwrap();
        assert_eq!(
            block_on(s.log.append(&log, event(Some("c1"), None, None, 1))).unwrap(),
            Appended::Duplicate(Seq(1))
        );
        assert_eq!(count(&s.db), 2);
    }

    #[test]
    fn change_on_old_version_is_refused() {
        let s = setup();
        let log = LogId::Household;
        // The record is created at version 1, then changed at version 2.
        block_on(s.log.append(&log, event(None, Some("t"), None, 1))).unwrap();
        block_on(s.log.append(&log, event(None, Some("t"), Some(1), 2))).unwrap();
        let result = block_on(s.log.append(&log, event(None, Some("t"), Some(1), 3))).unwrap();
        assert_eq!(
            result,
            Appended::Refused {
                current: Some(json!({ "n": 2 })),
                version: Version(2),
            }
        );
        assert_eq!(count(&s.db), 2);
    }

    #[test]
    fn making_a_record_that_exists_is_refused() {
        let s = setup();
        let log = LogId::Household;
        let made = |change: &str, n| NewEvent {
            creates_record: true,
            ..event(Some(change), Some("t"), None, n)
        };
        assert_eq!(
            block_on(s.log.append(&log, made("a", 1))).unwrap(),
            Appended::Stored(Seq(1))
        );
        // Another device made the same record: the first stands.
        assert_eq!(
            block_on(s.log.append(&log, made("b", 2))).unwrap(),
            Appended::Refused {
                current: Some(json!({ "n": 1 })),
                version: Version(1),
            }
        );
        // The same change sent twice is no conflict.
        assert_eq!(
            block_on(s.log.append(&log, made("a", 1))).unwrap(),
            Appended::Duplicate(Seq(1))
        );
        // A change that only adds to the record is always applied.
        assert_eq!(
            block_on(s.log.append(&log, event(None, Some("t"), None, 3))).unwrap(),
            Appended::Stored(Seq(2))
        );
    }

    #[test]
    fn a_change_stored_before_is_found_for_the_person_who_made_it_only() {
        let s = setup();
        let (a, b) = (person("a"), person("b"));
        let made = |change: &str| NewEvent {
            by: Some(person("a")),
            ..event(Some(change), None, None, 1)
        };
        block_on(s.log.append(&LogId::Household, made("home"))).unwrap();
        block_on(s.log.append(&LogId::Person(a.clone()), made("own"))).unwrap();
        for change in ["home", "own"] {
            let change = ChangeId(change.to_string());
            assert_eq!(
                s.log.stored_before(Some(&a), &change).unwrap(),
                Some(Seq(1))
            );
            assert_eq!(s.log.stored_before(Some(&b), &change).unwrap(), None);
            assert_eq!(s.log.stored_before(None, &change).unwrap(), None);
        }
        let other = ChangeId("other".to_string());
        assert_eq!(s.log.stored_before(Some(&a), &other).unwrap(), None);
    }

    #[test]
    fn devices_only_get_their_logs() {
        let s = setup();
        s.devices.set(device("home"), Some(DeviceAccess::Household));
        s.devices
            .set(device("b-phone"), Some(DeviceAccess::Personal(person("b"))));
        let a = LogId::Person(person("a"));
        block_on(s.log.append(&a, event(None, Some("shared"), None, 1))).unwrap();
        block_on(s.log.append(&a, event(None, Some("secret"), None, 2))).unwrap();
        block_on(s.log.append(&a, event(None, Some("shared"), Some(1), 3))).unwrap();

        assert_eq!(
            block_on(s.log.logs_for(&device("home"))).unwrap(),
            vec![LogId::Household]
        );
        assert!(block_on(s.log.read(&device("home"), &a, Seq(0), 10)).is_err());
        assert!(
            block_on(s.log.logs_for(&device("nobody")))
                .unwrap()
                .is_empty()
        );
        assert!(block_on(s.log.read(&device("nobody"), &LogId::Household, Seq(0), 10)).is_err());

        // Not shared yet: B cannot read A's log.
        assert!(block_on(s.log.read(&device("b-phone"), &a, Seq(0), 10)).is_err());

        let at = Timestamp(2000);
        s.db.share(&person("a"), "shared", &person("b"), false, at)
            .unwrap();
        assert!(
            block_on(s.log.logs_for(&device("b-phone")))
                .unwrap()
                .contains(&a)
        );
        let seen = block_on(s.log.read(&device("b-phone"), &a, Seq(0), 10)).unwrap();
        assert_eq!(
            seen.iter().map(|e| e.seq).collect::<Vec<_>>(),
            vec![Seq(1), Seq(3)]
        );

        s.db.end_share(&person("a"), "shared", &person("b"), &person("a"), at)
            .unwrap();
        assert!(block_on(s.log.read(&device("b-phone"), &a, Seq(0), 10)).is_err());
    }

    #[test]
    fn only_an_admins_devices_get_the_notification_rules() {
        let s = setup();
        let rules = record_key(&SettingOwner::Household, NOTIFICATION_ROUTING_RULES);
        s.devices
            .set(device("tablet"), Some(DeviceAccess::Household));
        s.devices
            .set(device("a-phone"), Some(DeviceAccess::Personal(person("a"))));
        s.devices
            .set(device("b-phone"), Some(DeviceAccess::Personal(person("b"))));
        s.devices.set_admin(person("a"), true);
        for key in [None, Some(rules.as_str()), Some("setting/household/accent")] {
            block_on(s.log.append(&LogId::Household, event(None, key, None, 1))).unwrap();
        }
        let seen = |name: &str, after: u64| -> Vec<u64> {
            block_on(s.log.read(&device(name), &LogId::Household, Seq(after), 10))
                .unwrap()
                .iter()
                .map(|event| event.seq.0)
                .collect()
        };
        assert_eq!(seen("a-phone", 0), [1, 2, 3]);
        assert_eq!(seen("b-phone", 0), [1, 3]);
        assert_eq!(seen("tablet", 0), [1, 3]);
        // The role counts at each read, also while the device stays connected.
        s.devices.set_admin(person("a"), false);
        s.devices.set_admin(person("b"), true);
        assert_eq!(seen("a-phone", 1), [3]);
        assert_eq!(seen("b-phone", 1), [2, 3]);
    }

    #[test]
    fn positions_never_move_back() {
        let s = setup();
        let d = device("d");
        let log = LogId::Household;
        assert_eq!(block_on(s.log.read_to(&d, &log)).unwrap(), Seq(0));
        block_on(s.log.set_read_to(&d, &log, Seq(5))).unwrap();
        block_on(s.log.set_read_to(&d, &log, Seq(3))).unwrap();
        assert_eq!(block_on(s.log.read_to(&d, &log)).unwrap(), Seq(5));
    }
}
