//! The timers' records, kept in the server's database.
//!
//! A change to a timer goes into the event log and into the tables in one transaction,
//! as the lists do.

use heem_core::notifications::{LocalCalendar, Weekday};
use heem_core::ports::PortError;
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::timers::book::next_repeat_after;
use heem_core::timers::events::{
    ApplyContext, TimerEvent, apply, entry, key_timer_id, log_of, timer_key, weekday_from_number,
    weekday_number,
};
use heem_core::timers::{RingRecord, Timer, TimerId, TimerKind, TimerRecords, TimerState};
use heem_protocol::ids::{DeviceId, LogId, PersonId, Seq, Timestamp, Version};
use heem_protocol::notifications::NotificationId;
use heem_protocol::timers::TimerEntry;
use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::db::event_log::append_in;
use crate::db::{Database, log_key};
use crate::identity::secrets::new_id;

/// What a change is applied with: the server's time and calendar.
pub struct RecordContext<'a> {
    /// Now.
    pub now: Timestamp,
    /// The household's calendar.
    pub calendar: &'a dyn LocalCalendar,
}

/// The timer tables of the database.
pub struct SqliteTimerStore {
    db: Database,
}

/// An event that does not fit: nothing is written.
fn invalid() -> Appended {
    Appended::Refused {
        current: None,
        version: Version(0),
    }
}

impl SqliteTimerStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Everything that was saved.
    pub fn load(&self) -> Result<TimerRecords, PortError> {
        self.db.with(|connection| {
            Ok(TimerRecords {
                timers: load_timers(connection, None)?,
                rings: load_rings(connection)?,
            })
        })
    }

    /// Add one timer event to `log` and to the tables, in one transaction.
    ///
    /// An event that is stale, does not fit the timer's state, or does not fit the timers
    /// at all is returned as the event log says, and nothing is written. A refusal names
    /// the timer as it stands and its version.
    ///
    /// A change from a device (`change` set) must say which version it saw (`based_on`),
    /// and the timer must be at that version. A change made on the server (`change:
    /// None`) is a fresh change, accepted now, and needs none. A `timer.rang` names no
    /// version either, from a device or the server: it is stored once per `(timer, due)`,
    /// and a second one for the same due is answered with the position of the first.
    ///
    /// A `timer.set` from a device that names a `temporary_timer_id` gets an id made
    /// here. The event is stored under the real id, with both ids, and the temporary id
    /// is kept in `timer_temporary_ids`. A later change that names the temporary id is
    /// rewritten to the real one first. Such a change says `Version(0)`, as the device
    /// never saw the timer from the server, and stands as based on the timer's version
    /// now.
    pub fn record(
        &self,
        log: &LogId,
        event: NewEvent,
        context: &RecordContext<'_>,
    ) -> Result<Appended, PortError> {
        self.record_all(log, vec![event], &[], context)
    }

    /// Add several events of one log in one transaction. All are stored or none is. The
    /// answer is that of the last, or the first refusal. `rings` are the notifications of
    /// a `timer.rang` among them.
    pub fn record_all(
        &self,
        log: &LogId,
        events: Vec<NewEvent>,
        rings: &[RingRecord],
        context: &RecordContext<'_>,
    ) -> Result<Appended, PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let mut last = invalid();
            for event in events {
                last = record_in(&transaction, log, event, rings, context)?;
                if matches!(last, Appended::Refused { .. }) {
                    // Dropping the transaction rolls back what came before.
                    return Ok(last);
                }
            }
            transaction.commit()?;
            Ok(last)
        })
    }

    /// Every timer, household and private, as the admin reads them, each with its version.
    pub fn entries(&self) -> Result<Vec<TimerEntry>, PortError> {
        self.db.with(|connection| {
            load_timers(connection, None)?
                .iter()
                .map(|timer| {
                    let version =
                        current_version(connection, &log_of(timer), &timer_key(&timer.id.0))?;
                    Ok(entry(timer, version))
                })
                .collect()
        })
    }

    /// The real id of a timer `device` set under a temporary id, or `id` itself.
    pub fn real_id(&self, device: &DeviceId, id: &str) -> Result<String, PortError> {
        self.db.with(|connection| {
            Ok(real_id_of(connection, device, id)?.unwrap_or_else(|| id.to_owned()))
        })
    }

    /// The sequence number of the last event of a timer in a log, `Version(0)` when none.
    pub fn version_of(&self, log: &LogId, timer: &TimerId) -> Result<Version, PortError> {
        self.db
            .with(|connection| current_version(connection, log, &timer_key(&timer.0)))
    }
}

/// The version of a record in a log now, `Version(0)` when it has none.
fn current_version(
    connection: &Connection,
    log: &LogId,
    record_key: &str,
) -> rusqlite::Result<Version> {
    let current: Option<i64> = connection
        .query_row(
            "SELECT version FROM record_versions WHERE log = ?1 AND record_key = ?2",
            params![log_key(log), record_key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(Version(current.unwrap_or(0) as u64))
}

/// The position of the event of this change in the log, when it is stored already.
fn resend_of(
    transaction: &Transaction<'_>,
    log: &LogId,
    event: &NewEvent,
) -> rusqlite::Result<Option<Seq>> {
    let Some(change) = &event.change else {
        return Ok(None);
    };
    let found: Option<i64> = transaction
        .query_row(
            "SELECT seq FROM events WHERE log = ?1 AND change_id = ?2",
            params![log_key(log), change.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.map(|seq| Seq(seq as u64)))
}

/// The position of the `timer.rang` of a timer for this due time, when one is stored.
fn rang_of(
    transaction: &Transaction<'_>,
    log: &LogId,
    record_key: &str,
    due_at: Timestamp,
) -> rusqlite::Result<Option<Seq>> {
    let found: Option<i64> = transaction
        .query_row(
            "SELECT seq FROM events WHERE log = ?1 AND record_key = ?2 AND kind = 'timer.rang' \
             AND json_extract(event_json, '$.due_at') = ?3 ORDER BY seq LIMIT 1",
            params![log_key(log), record_key, due_at.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.map(|seq| Seq(seq as u64)))
}

/// Whether the only event of a record after `based_on` is a `timer.rang`. Such a ring is
/// for the due time the timer had at `based_on`, the one a device rang when it stops it.
fn only_ring_since(
    transaction: &Transaction<'_>,
    log: &LogId,
    record_key: &str,
    based_on: Version,
) -> rusqlite::Result<bool> {
    let mut statement = transaction.prepare(
        "SELECT kind FROM events WHERE log = ?1 AND record_key = ?2 AND seq > ?3 \
         ORDER BY seq LIMIT 2",
    )?;
    let after: Vec<String> = statement
        .query_map(
            params![log_key(log), record_key, based_on.0 as i64],
            |row| row.get(0),
        )?
        .collect::<rusqlite::Result<_>>()?;
    Ok(after.as_slice() == ["timer.rang"])
}

/// A refusal that shows the timer as it stands, when it is in this log.
fn standing(transaction: &Transaction<'_>, log: &LogId, id: &str) -> rusqlite::Result<Appended> {
    let Some(timer) = load_timer(transaction, id)? else {
        return Ok(invalid());
    };
    if &log_of(&timer) != log {
        // A refusal must not show another log's timer.
        return Ok(invalid());
    }
    let version = current_version(transaction, log, &timer_key(id))?;
    Ok(Appended::Refused {
        current: serde_json::to_value(entry(&timer, version)).ok(),
        version,
    })
}

/// The real id a temporary id was given, when this device set a timer under it. Another
/// device may use the same temporary id for a timer of its own.
fn real_id_of(
    transaction: &Connection,
    device: &DeviceId,
    temporary: &str,
) -> rusqlite::Result<Option<String>> {
    transaction
        .query_row(
            "SELECT timer_id FROM timer_temporary_ids \
             WHERE set_on_device_id = ?1 AND temporary_timer_id = ?2",
            params![device.0, temporary],
            |row| row.get(0),
        )
        .optional()
}

/// The position of the `timer.set` event of a timer in a log.
fn set_event_seq(
    transaction: &Transaction<'_>,
    log: &LogId,
    record_key: &str,
) -> rusqlite::Result<Option<u64>> {
    let found: Option<i64> = transaction
        .query_row(
            "SELECT seq FROM events WHERE log = ?1 AND record_key = ?2 AND kind = 'timer.set'",
            params![log_key(log), record_key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.map(|seq| seq as u64))
}

fn record_in(
    transaction: &Transaction<'_>,
    log: &LogId,
    mut event: NewEvent,
    rings: &[RingRecord],
    context: &RecordContext<'_>,
) -> rusqlite::Result<Appended> {
    // A resend is answered as a duplicate, before anything else.
    if let Some(seq) = resend_of(transaction, log, &event)? {
        return Ok(Appended::Duplicate(seq));
    }
    let from_device = event.change.is_some();
    let Some(mut parsed) = TimerEvent::parse(&event.kind, &event.data) else {
        return Ok(invalid());
    };
    if parsed.kind() != event.kind {
        return Ok(invalid());
    }
    let Some(key_id) = event.record_key.as_deref().and_then(key_timer_id) else {
        return Ok(invalid());
    };
    if key_id != parsed.timer_id() {
        return Ok(invalid());
    }
    // The device that pushed it: its id is what the server knows, not what the payload says.
    let pushing_device = match (from_device, event.device.clone()) {
        (true, None) => return Ok(invalid()),
        (_, device) => device,
    };

    let mut through_temporary_id = false;
    let mut temporary_mapping: Option<(String, String)> = None;
    let real_id = if let TimerEvent::Set(set) = &mut parsed {
        if !heem_core::lists::valid_id(&set.timer_id.0) {
            return Ok(invalid());
        }
        if let Some(device) = &pushing_device {
            // A device sets timers for the person who pushed, on itself.
            if set.set_by_person_id != event.by {
                return Ok(invalid());
            }
            set.set_on_device_id = device.clone();
        }
        match (&pushing_device, set.temporary_timer_id.clone()) {
            (Some(device), Some(temporary)) => {
                if temporary != set.timer_id.0 {
                    return Ok(invalid());
                }
                if let Some(existing) = real_id_of(transaction, device, &temporary)? {
                    return standing(transaction, log, &existing);
                }
                let real = new_id();
                set.timer_id.0 = real.clone();
                temporary_mapping = Some((device.0.clone(), temporary));
                real
            }
            _ => set.timer_id.0.clone(),
        }
    } else {
        let mapped = match &pushing_device {
            Some(device) => real_id_of(transaction, device, key_id)?,
            None => None,
        };
        match mapped {
            Some(real) => {
                through_temporary_id = true;
                parsed = parsed.with_timer_id(&real);
                real
            }
            None => key_id.to_owned(),
        }
    };
    let record_key = timer_key(&real_id);
    let current = load_timer(transaction, &real_id)?;
    let version = current_version(transaction, log, &record_key)?;

    if !matches!(parsed, TimerEvent::Set(_)) {
        let Some(timer) = &current else {
            return Ok(invalid());
        };
        if &log_of(timer) != log {
            return Ok(invalid());
        }
        // A reminder is rung by the server, by the person's rules, never by a device.
        if from_device && matches!(parsed, TimerEvent::Rang(_)) && timer.kind == TimerKind::Reminder
        {
            return Ok(invalid());
        }
        // A ring only adds: it names no version, and it is idempotent per `(timer, due)`.
        // The same ring may be there already, from the tick or from another push.
        if let TimerEvent::Rang(rang) = &parsed
            && from_device
            && let Some(seq) = rang_of(transaction, log, &record_key, rang.due_at)?
        {
            return Ok(Appended::Duplicate(seq));
        }
        if from_device && !matches!(parsed, TimerEvent::Rang(_)) {
            let Some(mut based_on) = event.based_on else {
                return Ok(invalid());
            };
            // Version 0 through a temporary id says "the timer I set": it stands only while
            // the timer is still at its set event.
            if through_temporary_id
                && based_on == Version(0)
                && set_event_seq(transaction, log, &record_key)? == Some(version.0)
            {
                based_on = version;
            }
            // A stop made while cut off is based on the version from before the ring the
            // device made itself: that ring (or the server's, for the same due) is stored
            // first and raised the version. A ring is the only change in between, so the
            // stop stands. Any other newer change refuses it.
            if based_on != version
                && matches!(parsed, TimerEvent::Stopped(_))
                && only_ring_since(transaction, log, &record_key, based_on)?
            {
                based_on = version;
            }
            if based_on != version {
                return standing(transaction, log, &real_id);
            }
            event.based_on = Some(based_on);
        }
        // The server works out a ring's next repeat, whoever rang. A device says it rang;
        // the server's calendar says when it rings again.
        if let TimerEvent::Rang(rang) = &mut parsed {
            if let Some(device) = &pushing_device {
                rang.rang_on_device_id = Some(device.clone());
            }
            rang.next_due_at = next_repeat_after(timer, rang.rang_at, context.calendar);
        }
    }

    // A device that rang a repeating timer cannot work out its next repeat. A stop with none
    // keeps the repeat the ring already made (the server worked it out when it took the ring).
    if let TimerEvent::Stopped(stopped) = &mut parsed
        && stopped.next_due_at.is_none()
        && let Some(timer) = &current
        && !timer.repeat_days.is_empty()
    {
        stopped.next_due_at = timer.next_due_at;
    }

    let apply_context = ApplyContext {
        log,
        now: context.now,
        calendar: context.calendar,
    };
    let after = match apply(current.clone(), &parsed, &apply_context) {
        Ok(after) => after,
        Err(_) if current.is_some() => return standing(transaction, log, &real_id),
        Err(_) => return Ok(invalid()),
    };

    event.record_key = Some(record_key);
    event.data = parsed.data();
    if through_temporary_id && event.based_on == Some(Version(0)) {
        event.based_on = Some(version);
    }
    let appended = append_in(transaction, log, context.now, &event)?;
    if !matches!(appended, Appended::Stored(_)) {
        return Ok(appended);
    }
    match after {
        Some(timer) => {
            write_timer(transaction, &timer)?;
            if let Some((device, temporary)) = &temporary_mapping {
                transaction.execute(
                    "INSERT INTO timer_temporary_ids \
                     (timer_id, set_on_device_id, temporary_timer_id) VALUES (?1, ?2, ?3)",
                    params![real_id, device, temporary],
                )?;
            }
            if let TimerEvent::Rang(_) = parsed {
                // Only the latest ring of a timer can be stopped.
                transaction.execute(
                    "DELETE FROM timer_rings WHERE timer_id = ?1",
                    params![real_id],
                )?;
                for ring in rings.iter().filter(|ring| ring.timer_id.0 == real_id) {
                    transaction.execute(
                        "INSERT INTO timer_rings \
                         (notification_id, timer_id, device_id, rang_at, due_at) \
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![
                            ring.notification_id.0,
                            ring.timer_id.0,
                            ring.device.as_ref().map(|device| device.0.as_str()),
                            ring.rang_at.0,
                            ring.due_at.0,
                        ],
                    )?;
                }
            }
        }
        None => {
            // The repeat days, rings and temporary id go with the timer (cascade).
            transaction.execute("DELETE FROM timers WHERE timer_id = ?1", params![real_id])?;
        }
    }
    Ok(appended)
}

/// Write a timer's row and repeat days, a new one or a changed one.
fn write_timer(transaction: &Transaction<'_>, timer: &Timer) -> rusqlite::Result<()> {
    transaction.execute(
        "INSERT INTO timers (timer_id, timer_kind, label, set_by_person_id, \
         set_on_device_id, ring_on_device_id, duration_ms, minute_of_day, \
         timer_state, next_due_at, remaining_ms, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12) \
         ON CONFLICT (timer_id) DO UPDATE SET label = excluded.label, \
         ring_on_device_id = excluded.ring_on_device_id, duration_ms = excluded.duration_ms, \
         minute_of_day = excluded.minute_of_day, timer_state = excluded.timer_state, \
         next_due_at = excluded.next_due_at, remaining_ms = excluded.remaining_ms",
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
            timer.created_at.0,
        ],
    )?;
    transaction.execute(
        "DELETE FROM timer_repeat_days WHERE timer_id = ?1",
        params![timer.id.0],
    )?;
    for day in &timer.repeat_days {
        transaction.execute(
            "INSERT OR IGNORE INTO timer_repeat_days (timer_id, weekday) VALUES (?1, ?2)",
            params![timer.id.0, weekday_number(*day)],
        )?;
    }
    Ok(())
}

fn bad_text(column: usize, text: &str) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        column,
        Type::Text,
        format!("unknown value `{text}`").into(),
    )
}

const TIMER_COLUMNS: &str = "timer_id, timer_kind, label, set_by_person_id, set_on_device_id, \
     ring_on_device_id, duration_ms, minute_of_day, timer_state, next_due_at, remaining_ms, \
     created_at";

fn load_timer(connection: &Connection, id: &str) -> rusqlite::Result<Option<Timer>> {
    Ok(load_timers(connection, Some(id))?.into_iter().next())
}

/// Every timer, or the one with this id.
fn load_timers(connection: &Connection, only: Option<&str>) -> rusqlite::Result<Vec<Timer>> {
    let mut statement = connection.prepare(&format!(
        "SELECT {TIMER_COLUMNS} FROM timers WHERE (?1 IS NULL OR timer_id = ?1) \
         ORDER BY created_at, timer_id"
    ))?;
    let mut days = connection
        .prepare("SELECT weekday FROM timer_repeat_days WHERE timer_id = ?1 ORDER BY weekday")?;
    let mut timers = Vec::new();
    let mut rows = statement.query(params![only])?;
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        let kind_text: String = row.get(1)?;
        let state_text: String = row.get(8)?;
        let repeat_days: Vec<Weekday> = days
            .query_map([&id], |day| day.get::<_, i64>(0))?
            .filter_map(|number| {
                number
                    .ok()
                    .and_then(|n| weekday_from_number(u8::try_from(n).ok()?))
            })
            .collect();
        timers.push(Timer {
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
            created_at: Timestamp(row.get(11)?),
            id: TimerId(id),
        });
    }
    Ok(timers)
}

fn load_rings(connection: &Connection) -> rusqlite::Result<Vec<RingRecord>> {
    let mut statement = connection.prepare(
        "SELECT notification_id, timer_id, device_id, rang_at, due_at FROM timer_rings \
         ORDER BY rang_at, notification_id",
    )?;
    let rings = statement
        .query_map([], |row| {
            Ok(RingRecord {
                notification_id: NotificationId(row.get(0)?),
                timer_id: TimerId(row.get(1)?),
                device: row.get::<_, Option<String>>(2)?.map(DeviceId),
                rang_at: Timestamp(row.get(3)?),
                due_at: Timestamp(row.get(4)?),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rings)
}
