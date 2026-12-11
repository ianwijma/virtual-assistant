//! The device's side of timers: its copy of them, and ringing a due one itself.
//!
//! A timer runs on the device that rings it (decision 1381), so the ring still
//! comes when the server cannot be reached. The device then tells the server with a
//! `timer.rang` change, and drops the ring notification the server queued for the
//! same due time, so nothing rings twice.
//!
//! Ringing itself (the sound) and feeding synced events in are the app's work.

use std::sync::Arc;

use heem_protocol::ids::{ChangeId, DeviceId, LogId, TimerId, Timestamp, Version};
use heem_protocol::notifications::TimerRing;
use heem_protocol::sync::{Change, LogEvent};
use heem_protocol::timers::{
    TIMER_RANG, TIMER_SET, TIMER_STOPPED, TimerKind, TimerRang, TimerSet, TimerState, TimerStopped,
};

use super::events::{
    ApplyContext, TimerEvent, apply, log_of, timer_key, weekday_numbers, weekdays_from_numbers,
};
use super::model::Timer;
use super::store::{DeviceTimer, DeviceTimerStore};
use crate::notifications::schedule::FixedOffsetCalendar;
use crate::ports::PortError;

/// Makes the temporary ids of timers set offline, and the ids of changes.
pub type IdMaker = Arc<dyn Fn() -> String + Send + Sync>;

/// The timers of one device.
pub struct DeviceTimers {
    device: DeviceId,
    store: Arc<dyn DeviceTimerStore>,
    new_id: IdMaker,
}

impl DeviceTimers {
    /// The timers of `device`, kept in `store`. `new_id` makes unique ids (UUIDs).
    pub fn new(device: DeviceId, store: Arc<dyn DeviceTimerStore>, new_id: IdMaker) -> Self {
        Self {
            device,
            store,
            new_id,
        }
    }

    /// Fold a saved `timer.*` event into the copy. Other events are ignored.
    ///
    /// A `timer.set` that names a temporary id this device holds renames that row to
    /// the real id (decision 1382). A change the device made itself (version 0) takes
    /// the server's word when its event returns.
    pub async fn apply(&self, event: &LogEvent) -> Result<(), PortError> {
        let Some(parsed) = TimerEvent::parse(&event.kind, &event.data) else {
            return Ok(());
        };
        let version = Version(event.seq.0);
        let id = TimerId(parsed.timer_id().to_owned());
        match parsed {
            TimerEvent::Set(set) => self.apply_set(&set, version).await,
            TimerEvent::Cancelled(_) => self.store.remove(&id).await,
            other => {
                let Some(mut row) = self.store.get(&id).await? else {
                    return Ok(());
                };
                if row.timer_version >= version {
                    return Ok(());
                }
                // Our own ring: the row says it already, and the server's next repeat
                // is the one that stands.
                if let TimerEvent::Rang(rang) = &other
                    && row.timer_state == TimerState::Ringing
                {
                    row.timer_version = version;
                    if rang.next_due_at.is_some() {
                        row.next_due_at = rang.next_due_at;
                    }
                    return self.store.put(row).await;
                }
                let timer = to_timer(&row);
                // The server worked out what the event leaves out, repeats included. The
                // calendar is a stand-in that is only asked when an event carries no due
                // time, such as a hand edit of a repeating alarm.
                let calendar = FixedOffsetCalendar { offset_minutes: 0 };
                let log = log_of(&timer);
                let context = ApplyContext {
                    log: &log,
                    now: event.at,
                    calendar: &calendar,
                };
                // An event the row does not fit is the server's word against a local
                // guess: the server wins, so the row takes the state the event stands on.
                let mut applied = apply(Some(timer.clone()), &other, &context);
                if applied.is_err() {
                    let mut standing = timer;
                    presuppose(&mut standing, &other);
                    applied = apply(Some(standing), &other, &context);
                }
                if let Ok(Some(after)) = applied {
                    from_timer(&mut row, &after);
                    row.timer_version = version;
                    self.store.put(row).await?;
                }
                Ok(())
            }
        }
    }

    async fn apply_set(&self, set: &TimerSet, version: Version) -> Result<(), PortError> {
        let mut kept_ring = None;
        if let Some(temporary) = &set.temporary_timer_id {
            let from = TimerId(temporary.clone());
            if from != set.timer_id
                && let Some(own) = self.store.get(&from).await?
            {
                kept_ring = own.rang_here_for_due_at;
                self.store.remove(&from).await?;
            }
        }
        if let Some(existing) = self.store.get(&set.timer_id).await? {
            kept_ring = kept_ring.or(existing.rang_here_for_due_at);
        }
        self.store.put(row_from_set(set, version, kept_ring)).await
    }

    /// Set a timer while the server cannot be reached, or at once without waiting for it.
    ///
    /// `set` says what to make and must carry `next_due_at`. Its ids are replaced: the
    /// timer gets a temporary id, which the server swaps for a real one when it takes the
    /// change. The row is there at once, at version 0. Returns the change for the outbox.
    pub async fn set_offline(&self, mut set: TimerSet) -> Result<Change, PortError> {
        if set.next_due_at.is_none() {
            return Err(PortError::refused(
                "device timers: a timer set here needs its due time",
            ));
        }
        let temporary = (self.new_id)();
        set.timer_id = TimerId(temporary.clone());
        set.temporary_timer_id = Some(temporary.clone());
        set.set_on_device_id = self.device.clone();
        let row = row_from_set(&set, Version(0), None);
        let log = log_of_row(&row);
        let data = serde_json::to_value(&set)
            .map_err(|error| PortError::refused(format!("device timers: {error}")))?;
        self.store.put(row).await?;
        Ok(Change {
            change: ChangeId((self.new_id)()),
            log,
            record_key: Some(timer_key(&temporary)),
            based_on: None,
            kind: TIMER_SET.to_owned(),
            data,
        })
    }

    /// The timers this device must ring now: its own (or the ones set on it, when no
    /// device is named), running, past their due time, and not rung here for that due
    /// already. A paused timer has no due time and never fires. A reminder is the
    /// server's: it goes by the person's rules.
    pub async fn due(&self, now: Timestamp) -> Result<Vec<DeviceTimer>, PortError> {
        let mut due: Vec<DeviceTimer> = self
            .store
            .all()
            .await?
            .into_iter()
            .filter(|row| {
                row.timer_kind != TimerKind::Reminder
                    && row
                        .ring_on_device_id
                        .as_ref()
                        .unwrap_or(&row.set_on_device_id)
                        == &self.device
                    && row.timer_state == TimerState::Running
                    && row.next_due_at.is_some_and(|at| at <= now)
                    && row.rang_here_for_due_at != row.next_due_at
            })
            .collect();
        due.sort_by_key(|row| row.next_due_at);
        Ok(due)
    }

    /// The device rings the timer for `due_at`. The row says so (`rang_here_for_due_at`,
    /// state ringing) and the `timer.rang` change for the outbox is returned.
    pub async fn rang_here(
        &self,
        timer_id: &TimerId,
        due_at: Timestamp,
        now: Timestamp,
    ) -> Result<Change, PortError> {
        let mut row = self
            .store
            .get(timer_id)
            .await?
            .ok_or_else(|| PortError::not_found("device timers: no timer with that id"))?;
        row.rang_here_for_due_at = Some(due_at);
        if row.timer_state == TimerState::Running && row.next_due_at == Some(due_at) {
            row.timer_state = TimerState::Ringing;
            row.next_due_at = None;
            row.remaining_ms = None;
        }
        let log = log_of_row(&row);
        let data = serde_json::to_value(TimerRang {
            timer_id: timer_id.clone(),
            due_at,
            rang_on_device_id: Some(self.device.clone()),
            rang_at: now,
            next_due_at: None,
        })
        .map_err(|error| PortError::refused(format!("device timers: {error}")))?;
        self.store.put(row).await?;
        Ok(Change {
            change: ChangeId((self.new_id)()),
            log,
            record_key: Some(timer_key(&timer_id.0)),
            based_on: None,
            kind: TIMER_RANG.to_owned(),
            data,
        })
    }

    /// A ring that arrived by notification: the row says it rang and is ringing, and
    /// nothing is queued, so `due()` does not ring it again. The server wrote this ring
    /// itself; its event brings the version and the next repeat.
    pub async fn rang_by_notification(
        &self,
        ring: &TimerRing,
        _now: Timestamp,
    ) -> Result<(), PortError> {
        let Some(mut row) = self.store.get(&ring.timer_id).await? else {
            return Ok(());
        };
        row.rang_here_for_due_at = Some(ring.due_at);
        if row.timer_state == TimerState::Running && row.next_due_at == Some(ring.due_at) {
            row.timer_state = TimerState::Ringing;
            row.next_due_at = None;
            row.remaining_ms = None;
        }
        self.store.put(row).await
    }

    /// The person stopped the ringing timer on this device. The row is done, or running on
    /// to its next repeat, and the `timer.stopped` change for the outbox is returned. It is
    /// based on the version the device saw. The change never names a next due time: the
    /// device does not work out repeats, so the server's own next repeat (from its ring)
    /// stands.
    pub async fn stop(&self, timer_id: &TimerId, _now: Timestamp) -> Result<Change, PortError> {
        let mut row = self
            .store
            .get(timer_id)
            .await?
            .ok_or_else(|| PortError::not_found("device timers: no timer with that id"))?;
        if row.timer_state != TimerState::Ringing {
            return Err(PortError::refused(
                "device timers: only a ringing timer can be stopped",
            ));
        }
        // A repeating alarm runs on; the server's event brings its due time when it returns.
        let repeats = !row.repeat_weekdays.is_empty() && row.minute_of_day.is_some();
        if row.next_due_at.is_some() || repeats {
            row.timer_state = TimerState::Running;
        } else {
            row.timer_state = TimerState::Done;
        }
        let log = log_of_row(&row);
        let based_on = row.timer_version;
        let data = serde_json::to_value(TimerStopped {
            timer_id: timer_id.clone(),
            next_due_at: None,
        })
        .map_err(|error| PortError::refused(format!("device timers: {error}")))?;
        self.store.put(row).await?;
        Ok(Change {
            change: ChangeId((self.new_id)()),
            log,
            record_key: Some(timer_key(&timer_id.0)),
            based_on: Some(based_on),
            kind: TIMER_STOPPED.to_owned(),
            data,
        })
    }

    /// Whether a ring notification is for a due this device rang already: then it is
    /// dropped and the device does not ring again (decision 1381).
    pub async fn drops_ring(&self, ring: &TimerRing) -> Result<bool, PortError> {
        Ok(self
            .store
            .get(&ring.timer_id)
            .await?
            .is_some_and(|row| row.rang_here_for_due_at == Some(ring.due_at)))
    }

    /// One timer as the device holds it.
    pub async fn get(&self, timer_id: &TimerId) -> Result<Option<DeviceTimer>, PortError> {
        self.store.get(timer_id).await
    }
}

fn log_of_row(row: &DeviceTimer) -> LogId {
    match &row.owner_person_id {
        Some(person) => LogId::Person(person.clone()),
        None => LogId::Household,
    }
}

fn row_from_set(
    set: &TimerSet,
    version: Version,
    rang_here_for_due_at: Option<Timestamp>,
) -> DeviceTimer {
    DeviceTimer {
        timer_id: set.timer_id.clone(),
        timer_kind: set.timer_kind,
        label: set.label.clone(),
        owner_person_id: set.owner_person_id.clone(),
        set_by_person_id: set.set_by_person_id.clone(),
        set_on_device_id: set.set_on_device_id.clone(),
        ring_on_device_id: set.ring_on_device_id.clone(),
        duration_ms: set.duration_ms,
        minute_of_day: set.minute_of_day,
        repeat_weekdays: set.repeat_weekdays.clone(),
        timer_state: TimerState::Running,
        next_due_at: set.next_due_at,
        remaining_ms: None,
        rang_here_for_due_at,
        timer_version: version,
        created_at: set.created_at,
    }
}

/// The row as the timer the rules work on.
fn to_timer(row: &DeviceTimer) -> Timer {
    Timer {
        id: row.timer_id.clone(),
        kind: row.timer_kind,
        label: row.label.clone(),
        // A private reminder is its owner's, as the server reads it.
        set_by: row.set_by_person_id.clone().or_else(|| {
            (row.timer_kind == TimerKind::Reminder)
                .then(|| row.owner_person_id.clone())
                .flatten()
        }),
        set_on: row.set_on_device_id.clone(),
        ring_on: row.ring_on_device_id.clone(),
        duration_ms: row.duration_ms,
        minute_of_day: row.minute_of_day,
        repeat_days: weekdays_from_numbers(&row.repeat_weekdays).unwrap_or_default(),
        state: row.timer_state,
        next_due_at: row.next_due_at,
        remaining_ms: row.remaining_ms,
        created_at: row.created_at,
    }
}

/// Put a timer in the state the server's event was made from, when the device guessed
/// otherwise: the server saw it so, and its word stands.
fn presuppose(timer: &mut Timer, event: &TimerEvent) {
    match event {
        TimerEvent::Stopped(_) => timer.state = TimerState::Ringing,
        TimerEvent::Rang(rang) => {
            timer.state = TimerState::Running;
            timer.next_due_at = Some(rang.due_at);
            timer.remaining_ms = None;
        }
        TimerEvent::Resumed(_) => timer.state = TimerState::Paused,
        // The server paused or lengthened it while the device showed it ringing: the
        // server wins, and the timer was running as it saw it.
        TimerEvent::Paused(_) | TimerEvent::Extended(_) if timer.state == TimerState::Ringing => {
            timer.state = TimerState::Running;
        }
        TimerEvent::Paused(_)
        | TimerEvent::Extended(_)
        | TimerEvent::Restarted(_)
        | TimerEvent::Changed(_) => {
            if timer.state == TimerState::Done {
                timer.state = TimerState::Running;
            }
        }
        TimerEvent::Set(_) | TimerEvent::Cancelled(_) => {}
    }
}

/// Take what an event changed back into the row.
fn from_timer(row: &mut DeviceTimer, timer: &Timer) {
    debug_assert_eq!(timer.kind, row.timer_kind);
    row.label = timer.label.clone();
    row.ring_on_device_id = timer.ring_on.clone();
    row.duration_ms = timer.duration_ms;
    row.minute_of_day = timer.minute_of_day;
    row.repeat_weekdays = weekday_numbers(&timer.repeat_days);
    row.timer_state = timer.state;
    row.next_due_at = timer.next_due_at;
    row.remaining_ms = timer.remaining_ms;
}
