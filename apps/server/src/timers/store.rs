//! The timers' records, kept in the server's database.

use std::sync::Arc;

use heem_core::notifications::Weekday;
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::timers::{
    DeviceRingRecord, DeviceSnoozeRecord, RingRecord, SNOOZE_MS, Timer, TimerId, TimerKind,
    TimerRecords, TimerState,
};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Timestamp, Version};
use heem_protocol::notifications::NotificationId;
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::db::event_log::append_in;
use crate::db::{Database, log_key};

/// What a log says about a record and a change before the change is applied.
pub struct RecordState {
    /// Where the log already holds an event with this change id.
    pub resend: Option<Seq>,
    /// The version of the record now, `Version(0)` when it has none.
    pub version: Version,
}

const WEEKDAYS: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

/// The timer tables of the database.
///
/// `save` rewrites every row each time: simple, and fine while a household
/// has few timers.
pub struct SqliteTimerStore {
    db: Database,
    clock: Arc<dyn Clock>,
}

impl SqliteTimerStore {
    /// A store over the database. The clock stamps the events saved with the timers.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    /// Everything that was saved.
    pub fn load(&self) -> Result<TimerRecords, PortError> {
        self.db.with(|connection| {
            Ok(TimerRecords {
                timers: load_timers(connection)?,
                rings: load_rings(connection)?,
                device_rings: load_device_rings(connection)?,
                device_snoozes: load_device_snoozes(connection)?,
            })
        })
    }

    /// The household's time zone the due times were worked out in, if one was saved.
    pub fn load_time_zone(&self) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row("SELECT time_zone_name FROM timer_time_zone", [], |row| {
                    row.get(0)
                })
                .optional()
        })
    }

    /// The "being worked on" notification of each running timer that has one.
    pub fn load_running_items(&self) -> Result<Vec<(TimerId, NotificationId)>, PortError> {
        self.db.with(|connection| {
            let mut statement =
                connection.prepare("SELECT timer_id, notification_id FROM timer_running_items")?;
            statement
                .query_map([], |row| {
                    Ok((TimerId(row.get(0)?), NotificationId(row.get(1)?)))
                })?
                .collect()
        })
    }

    /// Remember the notification that shows a running timer.
    pub fn insert_running_item(
        &self,
        timer: &TimerId,
        notification: &NotificationId,
    ) -> Result<(), PortError> {
        let posted_at = self.clock.now().0;
        self.db.with(|connection| {
            connection.execute(
                "INSERT OR REPLACE INTO timer_running_items (timer_id, notification_id, posted_at) \
                 VALUES (?1, ?2, ?3)",
                params![timer.0, notification.0, posted_at],
            )?;
            Ok(())
        })
    }

    /// Forget the notification of a timer that is no longer running.
    pub fn delete_running_item(&self, timer: &TimerId) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "DELETE FROM timer_running_items WHERE timer_id = ?1",
                [&timer.0],
            )?;
            Ok(())
        })
    }

    /// What `log` says about a record and a change.
    pub fn record_state(
        &self,
        log: &LogId,
        change: Option<&ChangeId>,
        record_key: &str,
    ) -> Result<RecordState, PortError> {
        let key = log_key(log);
        self.db.with(|connection| {
            let resend: Option<i64> = match change {
                Some(change) => connection
                    .query_row(
                        "SELECT seq FROM events WHERE log = ?1 AND change_id = ?2",
                        params![key, change.0],
                        |row| row.get(0),
                    )
                    .optional()?,
                None => None,
            };
            let version: Option<i64> = connection
                .query_row(
                    "SELECT version FROM record_versions WHERE log = ?1 AND record_key = ?2",
                    params![key, record_key],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(RecordState {
                resend: resend.map(|seq| Seq(seq as u64)),
                version: Version(version.unwrap_or(0) as u64),
            })
        })
    }

    /// What a device's change, based on `based_on`, missed since: None when
    /// something other than the device's own changes happened to the record (an
    /// edit, a pause or a ring of another device), which makes the change stale.
    /// Otherwise whether the device's own ring, and the server's stop of it, is
    /// among them: its due times then are from before that ring. The device's
    /// own set, edits, snoozes and stops are not that: an offline chain is
    /// based on the version before its own earlier changes.
    pub fn only_own_changes_since(
        &self,
        log: &LogId,
        record_key: &str,
        based_on: Version,
        device: &DeviceId,
    ) -> Result<Option<bool>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT e.kind, json_extract(e.event_json, '$.due_at'), \
                 json_extract(e.event_json, '$.device'), \
                 json_extract(e.event_json, '$.set_on'), c.device_id \
                 FROM events e \
                 LEFT JOIN timer_change_devices c ON c.log = e.log AND c.seq = e.seq \
                 WHERE e.log = ?1 AND e.record_key = ?2 AND e.seq > ?3 ORDER BY e.seq",
            )?;
            let since = statement
                .query_map(
                    params![log_key(log), record_key, based_on.0 as i64],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<i64>>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, Option<String>>(3)?,
                            row.get::<_, Option<String>>(4)?,
                        ))
                    },
                )?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let rang: Vec<Option<i64>> = since
                .iter()
                // Only a web app says that it rang after a snooze.
                .filter(|(kind, _, ring_device, ..)| {
                    kind == "timer.rang_on_device"
                        || (kind == "timer.rang_after_snooze"
                            && ring_device.as_deref() == Some(&device.0))
                })
                .map(|(_, due_at, ..)| *due_at)
                .collect();
            let own = |pushed_by: &Option<String>| pushed_by.as_deref() == Some(&device.0);
            let only_own = since
                .iter()
                .all(
                    |(kind, due_at, ring_device, set_on, pushed_by)| match kind.as_str() {
                        "timer.rang_on_device" | "timer.snoozed_on_device" => {
                            ring_device.as_deref() == Some(&device.0)
                        }
                        // Changes nothing of the timer, whichever device says it.
                        "timer.rang_after_snooze" => true,
                        // The server's own ring (a fallback) and the stop of
                        // an occurrence the device reported are not edits.
                        "timer.rang" => rang.contains(due_at),
                        "timer.stopped" => own(pushed_by) || rang.contains(due_at),
                        // A timer set offline lands in the same push, before the
                        // changes that follow it: its own set is not an edit. A
                        // timer set for the device by a tool (set_on names the
                        // device, but the server wrote it) is not its own set.
                        "timer.set" => own(pushed_by) && set_on.as_deref() == Some(&device.0),
                        "timer.changed" | "timer.paused" | "timer.resumed" | "timer.extended"
                        | "timer.restarted" => own(pushed_by),
                        _ => false,
                    },
                );
            let ring_seen = since.iter().any(|(kind, ..)| {
                matches!(
                    kind.as_str(),
                    "timer.rang_on_device" | "timer.rang" | "timer.stopped"
                )
            });
            Ok(only_own.then_some(ring_seen))
        })
    }

    /// Where the log holds the report of `device` for this occurrence.
    pub fn device_ring_seq(
        &self,
        log: &LogId,
        record_key: &str,
        due_at: Timestamp,
        device: &DeviceId,
    ) -> Result<Option<Seq>, PortError> {
        self.db.with(|connection| {
            let seq: Option<i64> = connection
                .query_row(
                    "SELECT seq FROM events WHERE log = ?1 AND record_key = ?2 \
                     AND kind = 'timer.rang_on_device' \
                     AND json_extract(event_json, '$.due_at') = ?3 \
                     AND json_extract(event_json, '$.device') = ?4 \
                     ORDER BY seq LIMIT 1",
                    params![log_key(log), record_key, due_at.0, device.0],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(seq.map(|seq| Seq(seq as u64)))
        })
    }

    /// Where the log holds a person's `timer.stopped` for this occurrence. The
    /// server's own stop after a device's ring report is not one, nor is one
    /// after which a device snoozed the occurrence: that is to be stopped still.
    pub fn stopped_seq(
        &self,
        log: &LogId,
        record_key: &str,
        due_at: Timestamp,
    ) -> Result<Option<Seq>, PortError> {
        self.db.with(|connection| {
            let seq: Option<i64> = connection
                .query_row(
                    "SELECT stop.seq FROM events stop \
                     WHERE stop.log = ?1 AND stop.record_key = ?2 \
                     AND stop.kind = 'timer.stopped' \
                     AND json_extract(stop.event_json, '$.due_at') = ?3 \
                     AND json_extract(stop.event_json, '$.stopped_by_person') = 1 \
                     AND NOT EXISTS (SELECT 1 FROM events snooze \
                       WHERE snooze.log = stop.log AND snooze.record_key = stop.record_key \
                       AND snooze.kind = 'timer.snoozed_on_device' \
                       AND json_extract(snooze.event_json, '$.due_at') = ?3 \
                       AND json_extract(snooze.event_json, '$.snoozed_until') - ?4 \
                           > json_extract(stop.event_json, '$.stopped_at')) \
                     ORDER BY stop.seq LIMIT 1",
                    params![log_key(log), record_key, due_at.0, SNOOZE_MS],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(seq.map(|seq| Seq(seq as u64)))
        })
    }

    /// Whether a person stopped this occurrence at `since` or later.
    pub fn stopped_since(
        &self,
        log: &LogId,
        record_key: &str,
        due_at: Timestamp,
        since: Timestamp,
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM events WHERE log = ?1 AND record_key = ?2 \
                 AND kind = 'timer.stopped' \
                 AND json_extract(event_json, '$.due_at') = ?3 \
                 AND json_extract(event_json, '$.stopped_by_person') = 1 \
                 AND json_extract(event_json, '$.stopped_at') >= ?4)",
                params![log_key(log), record_key, due_at.0, since.0],
                |row| row.get(0),
            )
        })
    }

    /// Whether the record has a change after `based_on` other than its own
    /// `timer.set`, the rings of the occurrence due at `due_at`, and the snoozes
    /// of it on a web app (`is_web_app`) that were made by `stopped_at`: those the
    /// stop ends. A later snooze is a change that the person who stopped it did
    /// not know of.
    pub fn changed_beyond_rings(
        &self,
        log: &LogId,
        record_key: &str,
        based_on: Version,
        due_at: Timestamp,
        stopped_at: Timestamp,
        is_web_app: impl Fn(&DeviceId) -> bool,
    ) -> Result<bool, PortError> {
        // The device and the end of each snooze. Of any other change, neither.
        let changes: Vec<(Option<String>, Option<i64>)> = self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT CASE WHEN is_snooze THEN json_extract(event_json, '$.device') END, \
                        CASE WHEN is_snooze THEN json_extract(event_json, '$.snoozed_until') END \
                 FROM (SELECT event_json, kind = 'timer.snoozed_on_device' \
                              AND json_extract(event_json, '$.due_at') = ?4 AS is_snooze \
                       FROM events WHERE log = ?1 AND record_key = ?2 AND seq > ?3 \
                       AND kind <> 'timer.set' \
                       AND NOT (kind IN ('timer.rang', 'timer.rang_on_device', \
                                         'timer.rang_after_snooze') \
                                AND json_extract(event_json, '$.due_at') = ?4))",
            )?;
            statement
                .query_map(
                    params![log_key(log), record_key, based_on.0 as i64, due_at.0],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )?
                .collect()
        })?;
        // Outside the database's lock: `is_web_app` may ask the database too.
        Ok(changes.into_iter().any(|change| match change {
            (Some(device), Some(until)) => {
                until - SNOOZE_MS > stopped_at.0 || !is_web_app(&DeviceId(device))
            }
            _ => true,
        }))
    }

    /// Replace what is saved with `records`, and add `events` to their logs, in
    /// one transaction.
    ///
    /// When the log does not store every event (a refusal or a resend), nothing
    /// is written, rows included, and the answers say so. `pushed_by` is the
    /// device that pushed the events, if a device did.
    pub fn save(
        &self,
        records: &TimerRecords,
        events: &[(LogId, NewEvent)],
        pushed_by: Option<&DeviceId>,
    ) -> Result<Vec<Appended>, PortError> {
        self.save_with(records, events, pushed_by, |_| Ok(true))
    }

    /// Like [`Self::save`], with the household's new time zone and what `also` writes in
    /// the same transaction: all of it is stored, or nothing. `also` says no with
    /// `false`. Returns whether it was stored.
    pub fn save_in_zone(
        &self,
        records: &TimerRecords,
        events: &[(LogId, NewEvent)],
        zone_name: &str,
        also: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<bool>,
    ) -> Result<bool, PortError> {
        let mut agreed = true;
        let appended = self.save_with(records, events, None, |transaction| {
            transaction.execute(
                "INSERT OR REPLACE INTO timer_time_zone (time_zone_row, time_zone_name) \
                 VALUES (1, ?1)",
                [zone_name],
            )?;
            agreed = also(transaction)?;
            Ok(agreed)
        })?;
        if !agreed {
            return Ok(false);
        }
        // A move of our own is based on nothing, so the log has no reason to refuse it.
        if appended
            .iter()
            .any(|appended| !matches!(appended, Appended::Stored(_)))
        {
            return Err(PortError::other("the log refused the moved alarms"));
        }
        Ok(true)
    }

    fn save_with(
        &self,
        records: &TimerRecords,
        events: &[(LogId, NewEvent)],
        pushed_by: Option<&DeviceId>,
        also: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<bool>,
    ) -> Result<Vec<Appended>, PortError> {
        let at = self.clock.now();
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let mut appended = Vec::new();
            for (log, event) in events {
                appended.push(append_in(&transaction, log, at, event)?);
            }
            if appended
                .iter()
                .any(|appended| !matches!(appended, Appended::Stored(_)))
            {
                // Dropped without a commit: the transaction rolls back.
                return Ok(appended);
            }
            if let Some(device) = pushed_by {
                for ((log, _), stored) in events.iter().zip(&appended) {
                    if let Appended::Stored(seq) = stored {
                        transaction.execute(
                            "INSERT OR REPLACE INTO timer_change_devices (log, seq, device_id) \
                             VALUES (?1, ?2, ?3)",
                            params![log_key(log), seq.0 as i64, device.0],
                        )?;
                    }
                }
            }
            // The repeat days and rings go with the timers (cascade; foreign keys are on).
            transaction.execute("DELETE FROM timers", [])?;
            for timer in &records.timers {
                transaction.execute(
                    "INSERT INTO timers (timer_id, timer_kind, label, set_by_person_id, \
                     set_on_device_id, ring_on_device_id, duration_ms, minute_of_day, \
                     timer_state, next_due_at, remaining_ms, finished_by_device_ring, \
                     created_at, switched_on, due_date, finished_at, last_rang_date) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, \
                     ?15, ?16, ?17)",
                    params![
                        timer.id.0,
                        timer.kind.as_str(),
                        timer.label,
                        timer.set_by.as_ref().map(|person| person.0.as_str()),
                        timer.set_on.0,
                        timer.ring_on.as_ref().map(|device| device.0.as_str()),
                        timer.duration_ms.map(|ms| ms as i64),
                        timer.minute_of_day,
                        timer.state.as_str(),
                        timer.next_due_at.map(|at| at.0),
                        timer.remaining_ms.map(|ms| ms as i64),
                        timer.finished_by_device_ring,
                        timer.created_at.0,
                        timer.switched_on,
                        timer.due_date.map(|date| date.to_string()),
                        timer.finished_at.map(|at| at.0),
                        timer.last_rang_date.map(|date| date.to_string()),
                    ],
                )?;
                for day in &timer.repeat_days {
                    transaction.execute(
                        "INSERT OR IGNORE INTO timer_repeat_days (timer_id, weekday) \
                         VALUES (?1, ?2)",
                        params![timer.id.0, weekday_number(*day)],
                    )?;
                }
            }
            for ring in &records.rings {
                transaction.execute(
                    "INSERT INTO timer_rings (notification_id, timer_id, device_id, due_at, \
                     rang_at, settled_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        ring.notification_id.0,
                        ring.timer_id.0,
                        ring.device.as_ref().map(|device| device.0.as_str()),
                        ring.due_at.0,
                        ring.rang_at.0,
                        ring.settled_at.map(|at| at.0),
                    ],
                )?;
            }
            for ring in &records.device_rings {
                transaction.execute(
                    "INSERT OR IGNORE INTO timer_device_rings \
                     (timer_id, due_at, device_id, rang_at) VALUES (?1, ?2, ?3, ?4)",
                    params![
                        ring.timer_id.0,
                        ring.due_at.0,
                        ring.device.0,
                        ring.rang_at.0
                    ],
                )?;
            }
            for snooze in &records.device_snoozes {
                transaction.execute(
                    "INSERT INTO timer_device_snoozes \
                     (timer_id, due_at, device_id, snoozed_until, heard_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        snooze.timer_id.0,
                        snooze.due_at.0,
                        snooze.device.0,
                        snooze.snoozed_until.0,
                        snooze.heard_at.0
                    ],
                )?;
            }
            if also(&transaction)? {
                transaction.commit()?;
            }
            Ok(appended)
        })
    }
}

fn weekday_number(day: Weekday) -> i64 {
    WEEKDAYS.iter().position(|d| *d == day).unwrap_or(0) as i64
}

fn bad_text(column: usize, text: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        Type::Text,
        format!("unknown value `{text}`").into(),
    )
}

fn load_timers(connection: &Connection) -> rusqlite::Result<Vec<Timer>> {
    let mut statement = connection.prepare(
        "SELECT timer_id, timer_kind, label, set_by_person_id, set_on_device_id, \
         ring_on_device_id, duration_ms, minute_of_day, timer_state, next_due_at, remaining_ms, \
         finished_by_device_ring, created_at, switched_on, due_date, finished_at, last_rang_date \
         FROM timers ORDER BY created_at, timer_id",
    )?;
    let mut days = connection
        .prepare("SELECT weekday FROM timer_repeat_days WHERE timer_id = ?1 ORDER BY weekday")?;
    let mut timers = Vec::new();
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let kind_text: String = row.get(1)?;
        let state_text: String = row.get(8)?;
        let repeat_days = days
            .query_map([&id], |day| day.get::<_, i64>(0))?
            .filter_map(|number| {
                number
                    .ok()
                    .and_then(|n| WEEKDAYS.get(usize::try_from(n).ok()?).copied())
            })
            .collect();
        let date_in = |column: usize| {
            row.get::<_, Option<String>>(column)?
                .map(|text| text.parse().map_err(|_| bad_text(column, &text)))
                .transpose()
        };
        timers.push(Timer {
            due_date: date_in(14)?,
            last_rang_date: date_in(16)?,
            finished_at: row.get::<_, Option<i64>>(15)?.map(Timestamp),
            kind: TimerKind::parse(&kind_text).ok_or_else(|| bad_text(1, &kind_text))?,
            label: row.get(2)?,
            set_by: row.get::<_, Option<String>>(3)?.map(PersonId),
            set_on: DeviceId(row.get(4)?),
            ring_on: row.get::<_, Option<String>>(5)?.map(DeviceId),
            duration_ms: row.get::<_, Option<i64>>(6)?.map(|ms| ms as u64),
            minute_of_day: row.get(7)?,
            repeat_days,
            state: TimerState::parse(&state_text).ok_or_else(|| bad_text(8, &state_text))?,
            next_due_at: row.get::<_, Option<i64>>(9)?.map(Timestamp),
            remaining_ms: row.get::<_, Option<i64>>(10)?.map(|ms| ms as u64),
            finished_by_device_ring: row.get(11)?,
            created_at: Timestamp(row.get(12)?),
            switched_on: row.get(13)?,
            id: TimerId(id),
        });
    }
    Ok(timers)
}

fn load_rings(connection: &Connection) -> rusqlite::Result<Vec<RingRecord>> {
    let mut statement = connection.prepare(
        "SELECT notification_id, timer_id, device_id, due_at, rang_at, settled_at \
         FROM timer_rings ORDER BY rang_at, notification_id",
    )?;
    let rings = statement
        .query_map([], |row| {
            Ok(RingRecord {
                notification_id: NotificationId(row.get(0)?),
                timer_id: TimerId(row.get(1)?),
                device: row.get::<_, Option<String>>(2)?.map(DeviceId),
                due_at: Timestamp(row.get(3)?),
                rang_at: Timestamp(row.get(4)?),
                settled_at: row.get::<_, Option<i64>>(5)?.map(Timestamp),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rings)
}

fn load_device_snoozes(connection: &Connection) -> rusqlite::Result<Vec<DeviceSnoozeRecord>> {
    let mut statement = connection.prepare(
        "SELECT timer_id, due_at, device_id, snoozed_until, heard_at FROM timer_device_snoozes \
         ORDER BY snoozed_until, timer_id, device_id",
    )?;
    statement
        .query_map([], |row| {
            Ok(DeviceSnoozeRecord {
                timer_id: TimerId(row.get(0)?),
                due_at: Timestamp(row.get(1)?),
                device: DeviceId(row.get(2)?),
                snoozed_until: Timestamp(row.get(3)?),
                heard_at: Timestamp(row.get(4)?),
            })
        })?
        .collect()
}

fn load_device_rings(connection: &Connection) -> rusqlite::Result<Vec<DeviceRingRecord>> {
    let mut statement = connection.prepare(
        "SELECT timer_id, due_at, device_id, rang_at FROM timer_device_rings \
         ORDER BY rang_at, timer_id, device_id",
    )?;
    statement
        .query_map([], |row| {
            Ok(DeviceRingRecord {
                timer_id: TimerId(row.get(0)?),
                due_at: Timestamp(row.get(1)?),
                device: DeviceId(row.get(2)?),
                rang_at: Timestamp(row.get(3)?),
            })
        })?
        .collect()
}
