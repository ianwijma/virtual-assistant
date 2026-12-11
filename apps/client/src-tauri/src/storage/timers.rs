//! The timers of the device store: one table for the timers and one for their repeat days.

use heem_core::ports::PortError;
use heem_core::timers::store::{DeviceTimer, DeviceTimerStore};
use heem_protocol::ids::{DeviceId, PersonId, TimerId, Timestamp, Version};
use heem_protocol::timers::{TimerKind, TimerState};
use rusqlite::{Connection, ErrorCode, OptionalExtension, params};

use super::{DeviceStore, from_sql_integer, port_error, to_sql_integer};

fn kind_text(kind: TimerKind) -> &'static str {
    match kind {
        TimerKind::Timer => "timer",
        TimerKind::Alarm => "alarm",
        TimerKind::Reminder => "reminder",
    }
}

fn parse_kind(text: &str) -> Result<TimerKind, PortError> {
    match text {
        "timer" => Ok(TimerKind::Timer),
        "alarm" => Ok(TimerKind::Alarm),
        "reminder" => Ok(TimerKind::Reminder),
        _ => Err(PortError::other(format!(
            "device store: bad timer kind {text:?}"
        ))),
    }
}

fn state_text(state: TimerState) -> &'static str {
    match state {
        TimerState::Running => "running",
        TimerState::Paused => "paused",
        TimerState::Ringing => "ringing",
        TimerState::Done => "done",
    }
}

fn parse_state(text: &str) -> Result<TimerState, PortError> {
    match text {
        "running" => Ok(TimerState::Running),
        "paused" => Ok(TimerState::Paused),
        "ringing" => Ok(TimerState::Ringing),
        "done" => Ok(TimerState::Done),
        _ => Err(PortError::other(format!(
            "device store: bad timer state {text:?}"
        ))),
    }
}

/// An optional count as SQLite stores it.
fn optional_to_sql(number: Option<u64>) -> Result<Option<i64>, PortError> {
    number.map(to_sql_integer).transpose()
}

fn optional_from_sql(number: Option<i64>) -> Result<Option<u64>, PortError> {
    number.map(from_sql_integer).transpose()
}

/// A row of `device_timers` as read, before its texts and numbers are parsed.
struct TimerRow {
    timer_id: String,
    timer_kind: String,
    label: String,
    owner_person_id: Option<String>,
    set_by_person_id: Option<String>,
    set_on_device_id: String,
    ring_on_device_id: Option<String>,
    duration_ms: Option<i64>,
    minute_of_day: Option<u16>,
    timer_state: String,
    next_due_at_ms: Option<i64>,
    remaining_ms: Option<i64>,
    rang_here_for_due_at_ms: Option<i64>,
    timer_version: i64,
    created_at_ms: i64,
}

const TIMER_COLUMNS: &str = "timer_id, timer_kind, label, owner_person_id, set_by_person_id,
    set_on_device_id, ring_on_device_id, duration_ms, minute_of_day, timer_state, next_due_at_ms,
    remaining_ms, rang_here_for_due_at_ms, timer_version, created_at_ms";

impl TimerRow {
    fn read(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            timer_id: row.get(0)?,
            timer_kind: row.get(1)?,
            label: row.get(2)?,
            owner_person_id: row.get(3)?,
            set_by_person_id: row.get(4)?,
            set_on_device_id: row.get(5)?,
            ring_on_device_id: row.get(6)?,
            duration_ms: row.get(7)?,
            minute_of_day: row.get(8)?,
            timer_state: row.get(9)?,
            next_due_at_ms: row.get(10)?,
            remaining_ms: row.get(11)?,
            rang_here_for_due_at_ms: row.get(12)?,
            timer_version: row.get(13)?,
            created_at_ms: row.get(14)?,
        })
    }

    fn into_timer(self, repeat_weekdays: Vec<u8>) -> Result<DeviceTimer, PortError> {
        Ok(DeviceTimer {
            timer_id: TimerId(self.timer_id),
            timer_kind: parse_kind(&self.timer_kind)?,
            label: self.label,
            owner_person_id: self.owner_person_id.map(PersonId),
            set_by_person_id: self.set_by_person_id.map(PersonId),
            set_on_device_id: DeviceId(self.set_on_device_id),
            ring_on_device_id: self.ring_on_device_id.map(DeviceId),
            duration_ms: optional_from_sql(self.duration_ms)?,
            minute_of_day: self.minute_of_day,
            repeat_weekdays,
            timer_state: parse_state(&self.timer_state)?,
            next_due_at: self.next_due_at_ms.map(Timestamp),
            remaining_ms: optional_from_sql(self.remaining_ms)?,
            rang_here_for_due_at: self.rang_here_for_due_at_ms.map(Timestamp),
            timer_version: Version(from_sql_integer(self.timer_version)?),
            created_at: Timestamp(self.created_at_ms),
        })
    }
}

/// The repeat days of one timer, in order.
fn repeat_days(connection: &Connection, timer_id: &str) -> Result<Vec<u8>, PortError> {
    let mut statement = connection
        .prepare(
            "SELECT weekday FROM device_timer_repeat_days WHERE timer_id = ?1 ORDER BY weekday",
        )
        .map_err(port_error)?;
    let days = statement
        .query_map(params![timer_id], |row| row.get::<_, u8>(0))
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)?;
    Ok(days)
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl DeviceTimerStore for DeviceStore {
    async fn put(&self, timer: DeviceTimer) -> Result<(), PortError> {
        let duration = optional_to_sql(timer.duration_ms)?;
        let remaining = optional_to_sql(timer.remaining_ms)?;
        let version = to_sql_integer(timer.timer_version.0)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        transaction
            .execute(
                "INSERT INTO device_timers (timer_id, timer_kind, label, owner_person_id,
                    set_by_person_id, set_on_device_id, ring_on_device_id, duration_ms,
                    minute_of_day, timer_state, next_due_at_ms, remaining_ms,
                    rang_here_for_due_at_ms, timer_version, created_at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT (timer_id) DO UPDATE SET
                    timer_kind = excluded.timer_kind,
                    label = excluded.label,
                    owner_person_id = excluded.owner_person_id,
                    set_by_person_id = excluded.set_by_person_id,
                    set_on_device_id = excluded.set_on_device_id,
                    ring_on_device_id = excluded.ring_on_device_id,
                    duration_ms = excluded.duration_ms,
                    minute_of_day = excluded.minute_of_day,
                    timer_state = excluded.timer_state,
                    next_due_at_ms = excluded.next_due_at_ms,
                    remaining_ms = excluded.remaining_ms,
                    rang_here_for_due_at_ms = excluded.rang_here_for_due_at_ms,
                    timer_version = excluded.timer_version,
                    created_at_ms = excluded.created_at_ms",
                params![
                    timer.timer_id.0,
                    kind_text(timer.timer_kind),
                    timer.label,
                    timer.owner_person_id.as_ref().map(|person| &person.0),
                    timer.set_by_person_id.as_ref().map(|person| &person.0),
                    timer.set_on_device_id.0,
                    timer.ring_on_device_id.as_ref().map(|device| &device.0),
                    duration,
                    timer.minute_of_day,
                    state_text(timer.timer_state),
                    timer.next_due_at.map(|at| at.0),
                    remaining,
                    timer.rang_here_for_due_at.map(|at| at.0),
                    version,
                    timer.created_at.0
                ],
            )
            .map_err(port_error)?;
        transaction
            .execute(
                "DELETE FROM device_timer_repeat_days WHERE timer_id = ?1",
                params![timer.timer_id.0],
            )
            .map_err(port_error)?;
        for weekday in &timer.repeat_weekdays {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO device_timer_repeat_days (timer_id, weekday)
                     VALUES (?1, ?2)",
                    params![timer.timer_id.0, weekday],
                )
                .map_err(port_error)?;
        }
        transaction.commit().map_err(port_error)
    }

    async fn get(&self, timer_id: &TimerId) -> Result<Option<DeviceTimer>, PortError> {
        let connection = self.lock()?;
        let row = connection
            .query_row(
                &format!("SELECT {TIMER_COLUMNS} FROM device_timers WHERE timer_id = ?1"),
                params![timer_id.0],
                TimerRow::read,
            )
            .optional()
            .map_err(port_error)?;
        row.map(|row| {
            let days = repeat_days(&connection, &row.timer_id)?;
            row.into_timer(days)
        })
        .transpose()
    }

    async fn all(&self) -> Result<Vec<DeviceTimer>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "SELECT {TIMER_COLUMNS} FROM device_timers ORDER BY timer_id"
            ))
            .map_err(port_error)?;
        let rows = statement
            .query_map([], TimerRow::read)
            .map_err(port_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(port_error)?;
        rows.into_iter()
            .map(|row| {
                let days = repeat_days(&connection, &row.timer_id)?;
                row.into_timer(days)
            })
            .collect()
    }

    async fn remove(&self, timer_id: &TimerId) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "DELETE FROM device_timers WHERE timer_id = ?1",
                params![timer_id.0],
            )
            .map(|_| ())
            .map_err(port_error)
    }

    async fn rename(&self, from: &TimerId, to: &TimerId) -> Result<(), PortError> {
        if from == to {
            return Ok(());
        }
        let changed = self
            .lock()?
            .execute(
                "UPDATE device_timers SET timer_id = ?2 WHERE timer_id = ?1",
                params![from.0, to.0],
            )
            .map_err(|error| match error.sqlite_error_code() {
                Some(ErrorCode::ConstraintViolation) => {
                    PortError::refused("device timers: the new id is taken")
                }
                _ => port_error(error),
            })?;
        if changed == 0 {
            return Err(PortError::not_found("device timers: no timer with that id"));
        }
        Ok(())
    }
}
