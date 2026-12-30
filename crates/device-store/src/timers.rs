//! The timers of the device store: one table for the timers and one for their repeat days.

use std::collections::{BTreeSet, HashMap};
use std::sync::{MutexGuard, PoisonError};

use heem_core::notifications::schedule::Weekday;
use heem_core::ports::PortError;
use heem_core::timers::device::{DeviceRing, DeviceSnooze, DeviceTimer, DeviceTimerStore};
use heem_core::timers::{SNOOZE_MS, TimerId, TimerKind, TimerState};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Timestamp, Version};
use heem_protocol::sync::{Change, LogEvent};
use heem_protocol::timers::{TIMER_CANCELLED, TIMER_SET};
use rusqlite::{Connection, OptionalExtension, params};

use super::refused_changes::{history_in, settle_in};
use super::signed_in_device::SignedInGeneration;
use super::{
    DeviceStore, from_sql_integer, insert_outbox_change, log_id_text, parse_log_id, port_error,
    to_sql_integer,
};
use crate::batch_timers::replayed;
use crate::refused_values::Record;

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
    remaining_ms: Option<i64>,
    timer_state: String,
    last_rang_due_at: Option<i64>,
    finished_by_device_ring: bool,
    switched_on: bool,
    snoozed_due_at: Option<i64>,
    snoozed_until: Option<i64>,
    ringing_due_at: Option<i64>,
    ringing_rang_at: Option<i64>,
    ringing_snoozed_at: Option<i64>,
    due_date: Option<String>,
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
        let due_date = self
            .due_date
            .map(|date| {
                date.parse()
                    .map_err(|_| PortError::other("device store: not a day of the calendar"))
            })
            .transpose()?;
        Ok(DeviceTimer {
            due_date,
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
            remaining_ms: self.remaining_ms.map(from_sql_integer).transpose()?,
            timer_state,
            last_rang_due_at: self.last_rang_due_at.map(Timestamp),
            finished_by_device_ring: self.finished_by_device_ring,
            switched_on: self.switched_on,
            snoozed: self
                .snoozed_due_at
                .zip(self.snoozed_until)
                .map(|(due_at, snoozed_until)| DeviceSnooze {
                    due_at: Timestamp(due_at),
                    snoozed_until: Timestamp(snoozed_until),
                }),
            ringing: self
                .ringing_due_at
                .zip(self.ringing_rang_at)
                .map(|(due_at, rang_at)| DeviceRing {
                    due_at: Timestamp(due_at),
                    rang_at: Timestamp(rang_at),
                    snoozed_at: self.ringing_snoozed_at.map(Timestamp),
                }),
            version: Version(from_sql_integer(self.version)?),
        })
    }
}

impl DeviceTimerStore for DeviceStore {
    /// The timers the person sees: those with a cancel the server has not
    /// settled yet are left out.
    fn load_timers(&self) -> Result<Vec<DeviceTimer>, PortError> {
        self.load_timers_in(false)
    }

    fn save_timer(&self, timer: &DeviceTimer) -> Result<(), PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        save_timer_in(&transaction, timer)?;
        transaction.commit().map_err(port_error)
    }

    fn remove_timer(&self, timer_id: &TimerId) -> Result<(), PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        remove_timer_in(&transaction, timer_id)?;
        transaction.commit().map_err(port_error)
    }
}

impl DeviceStore {
    /// Every timer the device holds, also those with a cancel the server has
    /// not settled yet. The fold of the server's events works on these, so a
    /// refused cancel finds the timer as the server has it.
    pub fn load_timers_with_pending_cancels(&self) -> Result<Vec<DeviceTimer>, PortError> {
        self.load_timers_in(true)
    }

    fn load_timers_in(&self, with_pending_cancels: bool) -> Result<Vec<DeviceTimer>, PortError> {
        load_timers_from(&*self.lock()?, with_pending_cancels)
    }

    /// Held while the timer rows are worked out from the events and written, so
    /// a fold of new events and a rebuild after a refusal do not cross.
    pub fn timer_fold(&self) -> MutexGuard<'_, ()> {
        self.timer_folds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

fn load_timers_from(
    connection: &Connection,
    with_pending_cancels: bool,
) -> Result<Vec<DeviceTimer>, PortError> {
    {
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
                "SELECT t.timer_id, t.timer_kind, t.label, t.set_by_person_id,
                        t.set_on_device_id, t.ring_on_device_id, t.duration_ms, t.minute_of_day,
                        t.started_at, t.next_due_at, t.timer_state, t.last_rang_due_at,
                        t.version, t.remaining_ms, t.finished_by_device_ring,
                        s.due_at, s.snoozed_until, r.due_at, r.rang_at, t.switched_on,
                        t.due_date, r.snoozed_at
                 FROM timers t
                 LEFT JOIN timer_snoozes s ON s.timer_id = t.timer_id
                 LEFT JOIN timer_device_rings r ON r.timer_id = t.timer_id
                 WHERE ?1 OR t.cancel_pending_change_id IS NULL
                 ORDER BY t.timer_id",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map(params![with_pending_cancels], |row| {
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
                    remaining_ms: row.get(13)?,
                    finished_by_device_ring: row.get(14)?,
                    snoozed_due_at: row.get(15)?,
                    snoozed_until: row.get(16)?,
                    ringing_due_at: row.get(17)?,
                    ringing_rang_at: row.get(18)?,
                    ringing_snoozed_at: row.get(21)?,
                    switched_on: row.get(19)?,
                    due_date: row.get(20)?,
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
}

/// The timers the refused changes with these ids are about, with their logs.
/// Read while the changes are still in the outbox.
pub(super) fn timers_of_changes(
    connection: &Connection,
    refused: &[ChangeId],
) -> Result<BTreeSet<(String, String)>, PortError> {
    let mut found = BTreeSet::new();
    for change_id in refused {
        let about: Option<(String, Option<String>)> = connection
            .query_row(
                "SELECT log_id, record_key FROM outbox_changes WHERE change_id = ?1",
                params![change_id.0],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(port_error)?;
        if let Some((log_id, Some(record_key))) = about
            && let Some(timer_id) = record_key.strip_prefix("timer:")
        {
            found.insert((log_id, timer_id.to_owned()));
        }
    }
    Ok(found)
}

/// Works a timer's row out again after the server refused a change to it: from
/// the saved events, as a device that signs in does, with the changes that
/// still wait on top. So the timer shows, and rings, as it stands. What this
/// device rang already does not ring again.
pub(super) fn rebuild_timer(
    connection: &Connection,
    log_id: &str,
    timer_id: &str,
    refused: &[ChangeId],
) -> Result<(), PortError> {
    let device: Option<String> = connection
        .query_row(
            "SELECT device_id FROM signed_in_device WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(port_error)?;
    let Some(device) = device.map(DeviceId) else {
        return Ok(());
    };
    let record = Record::Timer(timer_id.to_owned());
    let history = history_in(connection, &parse_log_id(log_id)?, &record)?;
    let cancelled = history
        .events
        .iter()
        .any(|event| event.kind == TIMER_CANCELLED);
    let mut events = history.events;
    let mut set_refused = false;
    {
        let mut statement = connection
            .prepare(
                "SELECT change_id, event_kind, event_fields_json, made_at_ms FROM outbox_changes \
                 WHERE log_id = ?1 AND record_key = ?2 ORDER BY outbox_position",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map(params![log_id, record.key()], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            })
            .map_err(port_error)?;
        for row in rows {
            let (change_id, kind, fields, made_at) = row.map_err(port_error)?;
            if refused.iter().any(|id| id.0 == change_id) {
                set_refused |= kind == TIMER_SET;
                continue;
            }
            // A cancel that waits only hides the row.
            if kind == TIMER_CANCELLED {
                continue;
            }
            events.push(LogEvent {
                // It has no position in the log yet.
                seq: Seq(0),
                kind,
                record_key: Some(record.key()),
                by: None,
                at: Timestamp(made_at),
                data: serde_json::from_str(&fields).map_err(super::json_error)?,
            });
        }
    }
    let now = crate::now();
    let held = load_timers_from(connection, true)?
        .into_iter()
        .find(|timer| timer.timer_id.0 == timer_id);
    match replayed(&device, &events, timer_id, now)? {
        Some(mut timer) => {
            if let Some(held) = held {
                timer.keep_local_ring(&held, now);
            }
            save_timer_in(connection, &timer)
        }
        // Without the event that set it, the events do not tell of the timer yet:
        // the server took this device's own `timer.set`, and its echo is on its way.
        None if cancelled || set_refused => {
            remove_timer_in(connection, &TimerId(timer_id.to_owned()))
        }
        None => Ok(()),
    }
}

impl DeviceStore {
    /// The seq of the last event of `log` taken into the timer copy, if any.
    pub fn timer_applied_seq(&self, log: &LogId) -> Result<Option<Seq>, PortError> {
        let seq: Option<i64> = self
            .lock()?
            .query_row(
                "SELECT applied_seq FROM timer_applied_positions WHERE log_key = ?1",
                params![log_id_text(log)],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        seq.map(|seq| from_sql_integer(seq).map(Seq)).transpose()
    }

    /// Writes what a batch of `log`'s events did to the timer copy: saves
    /// `saved`, removes `removed`, and moves the log's apply position to
    /// `applied_seq`, in one transaction. Writes nothing and returns false
    /// when this store no longer holds the sign-in `generation`.
    pub fn apply_timer_batch(
        &self,
        generation: &SignedInGeneration,
        log: &LogId,
        saved: &[DeviceTimer],
        removed: &[TimerId],
        applied_seq: Seq,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        if !still_signed_in_as(&transaction, generation)? {
            return Ok(false);
        }
        for timer_id in removed {
            remove_timer_in(&transaction, timer_id)?;
        }
        for timer in saved {
            save_timer_in(&transaction, timer)?;
        }
        transaction
            .execute(
                "INSERT INTO timer_applied_positions (log_key, applied_seq) VALUES (?1, ?2) \
                 ON CONFLICT (log_key) DO UPDATE SET applied_seq = excluded.applied_seq",
                params![log_id_text(log), to_sql_integer(applied_seq.0)?],
            )
            .map_err(port_error)?;
        transaction.commit().map_err(port_error)?;
        Ok(true)
    }

    /// Writes a local ring in one transaction: the timer as it is after the
    /// ring, and its report in the outbox. Writes nothing and returns false
    /// when this store no longer holds the sign-in `generation`, or when the timer
    /// no longer waits for the occurrence due at `expected_due_at`.
    pub fn ring_locally(
        &self,
        expected_due_at: Timestamp,
        timer_after: &DeviceTimer,
        change: &Change,
        generation: &SignedInGeneration,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        if !still_signed_in_as(&transaction, generation)? {
            return Ok(false);
        }
        let duration_ms = timer_after.duration_ms.map(to_sql_integer).transpose()?;
        let updated = transaction
            .execute(
                "UPDATE timers SET timer_kind = ?2, label = ?3, set_by_person_id = ?4,
                    set_on_device_id = ?5, ring_on_device_id = ?6, duration_ms = ?7,
                    minute_of_day = ?8, started_at = ?9, next_due_at = ?10, timer_state = ?11,
                    last_rang_due_at = ?12, version = ?13, remaining_ms = ?15,
                    finished_by_device_ring = ?16
                 WHERE timer_id = ?1 AND next_due_at = ?14",
                params![
                    timer_after.timer_id.0,
                    timer_after.timer_kind.as_str(),
                    timer_after.label,
                    timer_after
                        .set_by_person_id
                        .as_ref()
                        .map(|person| &person.0),
                    timer_after.set_on_device_id.0,
                    timer_after
                        .ring_on_device_id
                        .as_ref()
                        .map(|device| &device.0),
                    duration_ms,
                    timer_after.minute_of_day,
                    timer_after.started_at.map(|at| at.0),
                    timer_after.next_due_at.map(|at| at.0),
                    timer_after.timer_state.as_str(),
                    timer_after.last_rang_due_at.map(|at| at.0),
                    to_sql_integer(timer_after.version.0)?,
                    expected_due_at.0,
                    timer_after.remaining_ms.map(to_sql_integer).transpose()?,
                    timer_after.finished_by_device_ring
                ],
            )
            .map_err(port_error)?;
        if updated == 0 {
            return Ok(false);
        }
        replace_repeat_days_in(&transaction, timer_after)?;
        replace_snooze_in(&transaction, timer_after)?;
        replace_ring_in(&transaction, timer_after)?;
        insert_outbox_change(&transaction, change)?;
        transaction.commit().map_err(port_error)?;
        drop(connection);
        self.outbox_changed();
        Ok(true)
    }

    /// Writes a local stop in one transaction: the timer as it is after the
    /// stop, and the stop in the outbox. Writes nothing and returns false
    /// when this store no longer holds the sign-in `generation`, or when the
    /// stored timer is no longer the `before` the stop was worked out from
    /// (same ring, state and version).
    pub fn stop_locally(
        &self,
        before: &DeviceTimer,
        timer_after: &DeviceTimer,
        change: &Change,
        generation: &SignedInGeneration,
    ) -> Result<bool, PortError> {
        self.edit_locally(before, timer_after, change, generation, None)
    }

    /// Writes a local edit (pause, resume, extend, restart, change) in one
    /// transaction: the timer as it is after the edit, and the edit in the
    /// outbox. Writes nothing and returns false under the same guard as a stop:
    /// the sign-in is the same, and the stored timer is still the `before` the
    /// edit was worked out from. With `for_choice`, the edit takes the place of
    /// that refused change, which goes in the same transaction.
    pub fn edit_locally(
        &self,
        before: &DeviceTimer,
        timer_after: &DeviceTimer,
        change: &Change,
        generation: &SignedInGeneration,
        for_choice: Option<&ChangeId>,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        if !still_signed_in_as(&transaction, generation)? {
            return Ok(false);
        }
        let unchanged = transaction
            .query_row(
                "SELECT 1 FROM timers WHERE timer_id = ?1 AND timer_state = ?2 \
                 AND version = ?3 AND last_rang_due_at IS ?4",
                params![
                    before.timer_id.0,
                    before.timer_state.as_str(),
                    to_sql_integer(before.version.0)?,
                    before.last_rang_due_at.map(|at| at.0)
                ],
                |_| Ok(()),
            )
            .optional()
            .map_err(port_error)?
            .is_some();
        if !unchanged {
            return Ok(false);
        }
        save_timer_in(&transaction, timer_after)?;
        insert_outbox_change(&transaction, change)?;
        if let Some(refused) = for_choice {
            settle_in(&transaction, refused)?;
        }
        transaction.commit().map_err(port_error)?;
        drop(connection);
        self.outbox_changed();
        Ok(true)
    }

    /// Writes a local snooze in one transaction: the timer with its snooze, and
    /// the snooze in the outbox. Writes nothing and returns false when this
    /// store no longer holds the sign-in `generation`, or when the stored timer
    /// is no longer the `before` the snooze was worked out from (same ring,
    /// state and version).
    pub fn snooze_locally(
        &self,
        before: &DeviceTimer,
        timer_after: &DeviceTimer,
        change: &Change,
        generation: &SignedInGeneration,
    ) -> Result<bool, PortError> {
        // The same guard as a stop: the row is still the one that rang.
        self.stop_locally(before, timer_after, change, generation)
    }

    /// Writes a timer made on this device in one transaction: the new row with
    /// its repeat days, and `timer.set` in the outbox. Writes nothing and
    /// returns false when this store no longer holds the sign-in `generation`,
    /// or already holds a timer with that id. With `for_choice`, the timer takes
    /// the place of that refused change, which goes in the same transaction.
    pub fn set_locally(
        &self,
        timer_after: &DeviceTimer,
        change: &Change,
        generation: &SignedInGeneration,
        for_choice: Option<&ChangeId>,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        if !still_signed_in_as(&transaction, generation)? {
            return Ok(false);
        }
        let held = transaction
            .query_row(
                "SELECT 1 FROM timers WHERE timer_id = ?1",
                params![timer_after.timer_id.0],
                |_| Ok(()),
            )
            .optional()
            .map_err(port_error)?
            .is_some();
        if held {
            return Ok(false);
        }
        save_timer_in(&transaction, timer_after)?;
        insert_outbox_change(&transaction, change)?;
        if let Some(refused) = for_choice {
            settle_in(&transaction, refused)?;
        }
        transaction.commit().map_err(port_error)?;
        drop(connection);
        self.outbox_changed();
        Ok(true)
    }

    /// Writes a local cancel in one transaction: the timer is hidden, and the
    /// cancel is put in the outbox. The row stays with the server's state, so
    /// when the server refuses the cancel (the timer was edited elsewhere
    /// meanwhile), the outbox's `remove_answered` brings it back in the same transaction
    /// that takes the refused cancel out of the outbox; the echo
    /// of an accepted cancel removes it. Writes nothing and returns false when
    /// this store no longer holds the sign-in `generation`, or the stored timer
    /// is no longer the `before` the cancel was worked out from (same state and
    /// version).
    pub fn cancel_locally(
        &self,
        before: &DeviceTimer,
        change: &Change,
        generation: &SignedInGeneration,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        if !still_signed_in_as(&transaction, generation)? {
            return Ok(false);
        }
        let unchanged = transaction
            .query_row(
                "SELECT 1 FROM timers WHERE timer_id = ?1 AND timer_state = ?2 AND version = ?3 \
                 AND cancel_pending_change_id IS NULL",
                params![
                    before.timer_id.0,
                    before.timer_state.as_str(),
                    to_sql_integer(before.version.0)?
                ],
                |_| Ok(()),
            )
            .optional()
            .map_err(port_error)?
            .is_some();
        if !unchanged {
            return Ok(false);
        }
        transaction
            .execute(
                "UPDATE timers SET cancel_pending_change_id = ?2 WHERE timer_id = ?1",
                params![before.timer_id.0, change.change.0],
            )
            .map_err(port_error)?;
        insert_outbox_change(&transaction, change)?;
        transaction.commit().map_err(port_error)?;
        drop(connection);
        self.outbox_changed();
        Ok(true)
    }

    /// Ends the snooze of `timer_id` that rings again at `snoozed_until`, so the
    /// ring is made once. Returns false and writes nothing when the store no
    /// longer holds the sign-in `generation`, or the timer is not snoozed until
    /// then any more (it was stopped, cancelled or snoozed again). The snoozed
    /// occurrence then rings: it is written as the ring of this device, rung at
    /// `rang_at`, in the same transaction.
    pub fn end_snooze(
        &self,
        timer_id: &TimerId,
        snoozed_until: Timestamp,
        rang_at: Timestamp,
        generation: &SignedInGeneration,
    ) -> Result<bool, PortError> {
        self.end_snooze_in(timer_id, snoozed_until, rang_at, None, generation)
    }

    /// [`Self::end_snooze`], with the report of that ring in the outbox, in the
    /// same transaction. For a web app.
    pub fn end_snooze_with_report(
        &self,
        timer_id: &TimerId,
        snoozed_until: Timestamp,
        rang_at: Timestamp,
        report: &Change,
        generation: &SignedInGeneration,
    ) -> Result<bool, PortError> {
        self.end_snooze_in(timer_id, snoozed_until, rang_at, Some(report), generation)
    }

    fn end_snooze_in(
        &self,
        timer_id: &TimerId,
        snoozed_until: Timestamp,
        rang_at: Timestamp,
        report: Option<&Change>,
        generation: &SignedInGeneration,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        if !still_signed_in_as(&transaction, generation)? {
            return Ok(false);
        }
        let ended = transaction
            .execute(
                "INSERT INTO timer_device_rings (timer_id, due_at, rang_at, snoozed_at)
                 SELECT timer_id, due_at, ?3, ?4 FROM timer_snoozes
                 WHERE timer_id = ?1 AND snoozed_until = ?2
                 ON CONFLICT (timer_id) DO UPDATE SET
                    due_at = excluded.due_at, rang_at = excluded.rang_at,
                    snoozed_at = excluded.snoozed_at",
                params![
                    timer_id.0,
                    snoozed_until.0,
                    rang_at.0,
                    snoozed_until.0 - SNOOZE_MS
                ],
            )
            .map_err(port_error)?;
        transaction
            .execute(
                "DELETE FROM timer_snoozes WHERE timer_id = ?1 AND snoozed_until = ?2",
                params![timer_id.0, snoozed_until.0],
            )
            .map_err(port_error)?;
        let report = report.filter(|_| ended > 0);
        if let Some(report) = report {
            insert_outbox_change(&transaction, report)?;
        }
        transaction.commit().map_err(port_error)?;
        drop(connection);
        if report.is_some() {
            self.outbox_changed();
        }
        Ok(ended > 0)
    }
}

/// Whether the store still holds this sign-in (id and time), read inside the caller's transaction.
fn still_signed_in_as(
    connection: &Connection,
    generation: &SignedInGeneration,
) -> Result<bool, PortError> {
    connection
        .query_row(
            "SELECT 1 FROM signed_in_device \
             WHERE id = 1 AND device_id = ?1 AND signed_in_at = ?2",
            params![generation.device.0, generation.signed_in_at_ms],
            |_| Ok(()),
        )
        .optional()
        .map(|row| row.is_some())
        .map_err(port_error)
}

/// Adds or replaces a timer with its repeat days, in the caller's transaction.
fn save_timer_in(connection: &Connection, timer: &DeviceTimer) -> Result<(), PortError> {
    let duration_ms = timer.duration_ms.map(to_sql_integer).transpose()?;
    let version = to_sql_integer(timer.version.0)?;
    connection
        .execute(
            "INSERT INTO timers (timer_id, timer_kind, label, set_by_person_id,
                                     set_on_device_id, ring_on_device_id, duration_ms,
                                     minute_of_day, started_at, next_due_at, timer_state,
                                     last_rang_due_at, version, remaining_ms,
                                     finished_by_device_ring, switched_on, due_date)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                         ?17)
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
                    version = excluded.version,
                    remaining_ms = excluded.remaining_ms,
                    finished_by_device_ring = excluded.finished_by_device_ring,
                    switched_on = excluded.switched_on,
                    due_date = excluded.due_date",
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
                version,
                timer.remaining_ms.map(to_sql_integer).transpose()?,
                timer.finished_by_device_ring,
                timer.switched_on,
                timer.due_date.map(|date| date.to_string())
            ],
        )
        .map_err(port_error)?;
    replace_repeat_days_in(connection, timer)?;
    replace_snooze_in(connection, timer)?;
    replace_ring_in(connection, timer)
}

/// Replaces the occurrence that rings on this device with that of `timer`, or
/// removes it when none rings, in the caller's transaction.
fn replace_ring_in(connection: &Connection, timer: &DeviceTimer) -> Result<(), PortError> {
    match timer.ringing {
        Some(ring) => connection.execute(
            "INSERT INTO timer_device_rings (timer_id, due_at, rang_at, snoozed_at) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (timer_id) DO UPDATE SET \
                due_at = excluded.due_at, rang_at = excluded.rang_at, \
                snoozed_at = excluded.snoozed_at",
            params![
                timer.timer_id.0,
                ring.due_at.0,
                ring.rang_at.0,
                ring.snoozed_at.map(|at| at.0)
            ],
        ),
        None => connection.execute(
            "DELETE FROM timer_device_rings WHERE timer_id = ?1",
            params![timer.timer_id.0],
        ),
    }
    .map(|_| ())
    .map_err(port_error)
}

/// Replaces a timer's snooze with that of `timer`, or removes it when the
/// timer is not snoozed, in the caller's transaction.
fn replace_snooze_in(connection: &Connection, timer: &DeviceTimer) -> Result<(), PortError> {
    match timer.snoozed {
        Some(snooze) => connection.execute(
            "INSERT INTO timer_snoozes (timer_id, due_at, snoozed_until) VALUES (?1, ?2, ?3) \
             ON CONFLICT (timer_id) DO UPDATE SET \
                due_at = excluded.due_at, snoozed_until = excluded.snoozed_until",
            params![timer.timer_id.0, snooze.due_at.0, snooze.snoozed_until.0],
        ),
        None => connection.execute(
            "DELETE FROM timer_snoozes WHERE timer_id = ?1",
            params![timer.timer_id.0],
        ),
    }
    .map(|_| ())
    .map_err(port_error)
}

/// Replaces a timer's repeat days with those of `timer`, in the caller's transaction.
fn replace_repeat_days_in(connection: &Connection, timer: &DeviceTimer) -> Result<(), PortError> {
    connection
        .execute(
            "DELETE FROM timer_repeat_days WHERE timer_id = ?1",
            params![timer.timer_id.0],
        )
        .map_err(port_error)?;
    for day in &timer.repeat_days {
        connection
            .execute(
                "INSERT OR IGNORE INTO timer_repeat_days (timer_id, weekday) VALUES (?1, ?2)",
                params![timer.timer_id.0, weekday_number(*day)],
            )
            .map_err(port_error)?;
    }
    Ok(())
}

/// Removes a timer and its repeat days, in the caller's transaction. Repeat
/// days go first, so this does not rely on the foreign-key pragma.
fn remove_timer_in(connection: &Connection, timer_id: &TimerId) -> Result<(), PortError> {
    for statement in [
        "DELETE FROM timer_repeat_days WHERE timer_id = ?1",
        "DELETE FROM timer_snoozes WHERE timer_id = ?1",
        "DELETE FROM timer_device_rings WHERE timer_id = ?1",
        "DELETE FROM timers WHERE timer_id = ?1",
    ] {
        connection
            .execute(statement, params![timer_id.0])
            .map_err(port_error)?;
    }
    Ok(())
}
