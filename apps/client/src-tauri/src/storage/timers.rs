//! The timers of the device store: one table for the timers and one for their repeat days.

use std::collections::HashMap;

use heem_core::notifications::schedule::Weekday;
use heem_core::ports::PortError;
use heem_core::timers::device::{DeviceTimer, DeviceTimerStore};
use heem_core::timers::{TimerId, TimerKind, TimerState};
use heem_protocol::ids::{DeviceId, PersonId, Timestamp, Version};
use rusqlite::params;

use super::{DeviceStore, from_sql_integer, port_error, to_sql_integer};

const WEEKDAYS: [Weekday; 7] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
    Weekday::Saturday,
    Weekday::Sunday,
];

/// The number a weekday is stored as: 0 is Monday.
fn weekday_number(day: Weekday) -> i64 {
    WEEKDAYS
        .iter()
        .position(|candidate| *candidate == day)
        .map_or(0, |index| index as i64)
}

fn weekday_from_number(number: i64) -> Result<Weekday, PortError> {
    usize::try_from(number)
        .ok()
        .and_then(|index| WEEKDAYS.get(index).copied())
        .ok_or_else(|| PortError::other("device store: weekday out of range"))
}

/// A timer row as SQLite returns it, before its text and numbers are checked.
struct TimerRow {
    timer_id: String,
    timer_kind: String,
    label: String,
    set_by_person_id: Option<String>,
    set_on_device_id: String,
    ring_on_device_id: Option<String>,
    duration_ms: Option<i64>,
    minute_of_day: Option<i64>,
    started_at: Option<i64>,
    next_due_at: Option<i64>,
    timer_state: String,
    last_rang_due_at: Option<i64>,
    version: i64,
}

impl TimerRow {
    fn into_timer(self, repeat_days: Vec<Weekday>) -> Result<DeviceTimer, PortError> {
        let timer_kind = TimerKind::parse(&self.timer_kind)
            .ok_or_else(|| PortError::other("device store: unknown timer kind"))?;
        let timer_state = TimerState::parse(&self.timer_state)
            .ok_or_else(|| PortError::other("device store: unknown timer state"))?;
        let minute_of_day = self
            .minute_of_day
            .map(|minute| {
                u16::try_from(minute)
                    .map_err(|_| PortError::other("device store: minute of day out of range"))
            })
            .transpose()?;
        let duration_ms = self.duration_ms.map(from_sql_integer).transpose()?;
        Ok(DeviceTimer {
            timer_id: TimerId(self.timer_id),
            timer_kind,
            label: self.label,
            set_by_person_id: self.set_by_person_id.map(PersonId),
            set_on_device_id: DeviceId(self.set_on_device_id),
            ring_on_device_id: self.ring_on_device_id.map(DeviceId),
            duration_ms,
            minute_of_day,
            repeat_days,
            started_at: self.started_at.map(Timestamp),
            next_due_at: self.next_due_at.map(Timestamp),
            timer_state,
            last_rang_due_at: self.last_rang_due_at.map(Timestamp),
            version: Version(from_sql_integer(self.version)?),
        })
    }
}

impl DeviceTimerStore for DeviceStore {
    fn load_timers(&self) -> Result<Vec<DeviceTimer>, PortError> {
        let connection = self.lock()?;
        let mut days_by_timer: HashMap<String, Vec<Weekday>> = HashMap::new();
        {
            let mut statement = connection
                .prepare("SELECT timer_id, weekday FROM timer_repeat_days ORDER BY weekday")
                .map_err(port_error)?;
            let rows = statement
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(port_error)?;
            for row in rows {
                let (timer_id, weekday) = row.map_err(port_error)?;
                days_by_timer
                    .entry(timer_id)
                    .or_default()
                    .push(weekday_from_number(weekday)?);
            }
        }
        let mut statement = connection
            .prepare(
                "SELECT timer_id, timer_kind, label, set_by_person_id, set_on_device_id,
                        ring_on_device_id, duration_ms, minute_of_day, started_at, next_due_at,
                        timer_state, last_rang_due_at, version
                 FROM timers ORDER BY timer_id",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok(TimerRow {
                    timer_id: row.get(0)?,
                    timer_kind: row.get(1)?,
                    label: row.get(2)?,
                    set_by_person_id: row.get(3)?,
                    set_on_device_id: row.get(4)?,
                    ring_on_device_id: row.get(5)?,
                    duration_ms: row.get(6)?,
                    minute_of_day: row.get(7)?,
                    started_at: row.get(8)?,
                    next_due_at: row.get(9)?,
                    timer_state: row.get(10)?,
                    last_rang_due_at: row.get(11)?,
                    version: row.get(12)?,
                })
            })
            .map_err(port_error)?;
        let mut timers = Vec::new();
        for row in rows {
            let row = row.map_err(port_error)?;
            let repeat_days = days_by_timer.remove(&row.timer_id).unwrap_or_default();
            timers.push(row.into_timer(repeat_days)?);
        }
        Ok(timers)
    }

    fn save_timer(&self, timer: &DeviceTimer) -> Result<(), PortError> {
        let duration_ms = timer.duration_ms.map(to_sql_integer).transpose()?;
        let version = to_sql_integer(timer.version.0)?;
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        transaction
            .execute(
                "INSERT INTO timers (timer_id, timer_kind, label, set_by_person_id,
                                     set_on_device_id, ring_on_device_id, duration_ms,
                                     minute_of_day, started_at, next_due_at, timer_state,
                                     last_rang_due_at, version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT (timer_id) DO UPDATE SET
                    timer_kind = excluded.timer_kind,
                    label = excluded.label,
                    set_by_person_id = excluded.set_by_person_id,
                    set_on_device_id = excluded.set_on_device_id,
                    ring_on_device_id = excluded.ring_on_device_id,
                    duration_ms = excluded.duration_ms,
                    minute_of_day = excluded.minute_of_day,
                    started_at = excluded.started_at,
                    next_due_at = excluded.next_due_at,
                    timer_state = excluded.timer_state,
                    last_rang_due_at = excluded.last_rang_due_at,
                    version = excluded.version",
                params![
                    timer.timer_id.0,
                    timer.timer_kind.as_str(),
                    timer.label,
                    timer.set_by_person_id.as_ref().map(|person| &person.0),
                    timer.set_on_device_id.0,
                    timer.ring_on_device_id.as_ref().map(|device| &device.0),
                    duration_ms,
                    timer.minute_of_day,
                    timer.started_at.map(|at| at.0),
                    timer.next_due_at.map(|at| at.0),
                    timer.timer_state.as_str(),
                    timer.last_rang_due_at.map(|at| at.0),
                    version
                ],
            )
            .map_err(port_error)?;
        transaction
            .execute(
                "DELETE FROM timer_repeat_days WHERE timer_id = ?1",
                params![timer.timer_id.0],
            )
            .map_err(port_error)?;
        for day in &timer.repeat_days {
            transaction
                .execute(
                    "INSERT OR IGNORE INTO timer_repeat_days (timer_id, weekday) VALUES (?1, ?2)",
                    params![timer.timer_id.0, weekday_number(*day)],
                )
                .map_err(port_error)?;
        }
        transaction.commit().map_err(port_error)
    }

    fn remove_timer(&self, timer_id: &TimerId) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "DELETE FROM timers WHERE timer_id = ?1",
                params![timer_id.0],
            )
            .map(|_| ())
            .map_err(port_error)
    }
}
