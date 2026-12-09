//! The timers' records, kept in the server's database.

use heem_core::notifications::Weekday;
use heem_core::ports::PortError;
use heem_core::timers::{RingRecord, Timer, TimerId, TimerKind, TimerRecords, TimerState};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::NotificationId;
use rusqlite::types::Type;
use rusqlite::{Connection, params};

use crate::db::Database;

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
                timers: load_timers(connection)?,
                rings: load_rings(connection)?,
            })
        })
    }

    /// Replace what is saved with `records`, in one transaction.
    pub fn save(&self, records: &TimerRecords) -> Result<(), PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            // The repeat days and rings go with the timers (cascade; foreign keys are on).
            transaction.execute("DELETE FROM timers", [])?;
            for timer in &records.timers {
                transaction.execute(
                    "INSERT INTO timers (timer_id, timer_kind, label, set_by_person_id, \
                     set_on_device_id, ring_on_device_id, duration_ms, minute_of_day, \
                     timer_state, next_due_at, created_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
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
                        timer.created_at.0,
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
                    "INSERT INTO timer_rings (notification_id, timer_id, device_id, rang_at) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        ring.notification_id.0,
                        ring.timer_id.0,
                        ring.device.as_ref().map(|device| device.0.as_str()),
                        ring.rang_at.0,
                    ],
                )?;
            }
            transaction.commit()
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
         ring_on_device_id, duration_ms, minute_of_day, timer_state, next_due_at, created_at \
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
            created_at: Timestamp(row.get(10)?),
            id: TimerId(id),
        });
    }
    Ok(timers)
}

fn load_rings(connection: &Connection) -> rusqlite::Result<Vec<RingRecord>> {
    let mut statement = connection.prepare(
        "SELECT notification_id, timer_id, device_id, rang_at FROM timer_rings \
         ORDER BY rang_at, notification_id",
    )?;
    let rings = statement
        .query_map([], |row| {
            Ok(RingRecord {
                notification_id: NotificationId(row.get(0)?),
                timer_id: TimerId(row.get(1)?),
                device: row.get::<_, Option<String>>(2)?.map(DeviceId),
                rang_at: Timestamp(row.get(3)?),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rings)
}
