//! A device's own copy of the timers, and what it rings by itself.
//!
//! The device keeps one row per timer, with its repeat days, in its own tables
//! (`timers` and `timer_repeat_days`). It fills them from the events it is sent
//! and rings what is due, also when the server cannot be reached.

use std::sync::Arc;

use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Timestamp, Version};
use heem_protocol::sync::{Change, LogEvent};
use heem_protocol::timers::{
    TIMER_CANCELLED, TIMER_CHANGED, TIMER_EXTENDED, TIMER_PAUSED, TIMER_RANG, TIMER_RANG_ON_DEVICE,
    TIMER_RESTARTED, TIMER_RESUMED, TIMER_SET, TIMER_STOPPED, TimerCancelled, TimerChanged,
    TimerExtended, TimerPaused, TimerRang, TimerRangOnDevice, TimerRestarted, TimerResumed,
    TimerRingPlace, TimerSet, TimerStopped,
};

use crate::notifications::schedule::{LocalCalendar, Weekday};
use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

use super::events::{core_weekday, timer_from_set};
use super::model::{Timer, TimerId, TimerKind, TimerState};
use super::schedule::next_repeat;
use super::sync::{rang_on_device_change, stop_timer_change};

/// One timer, alarm or reminder as the device holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceTimer {
    /// The timer's id.
    pub timer_id: TimerId,
    /// Timer, alarm or reminder.
    pub timer_kind: TimerKind,
    /// What the person called it.
    pub label: String,
    /// Who set it, when someone was recognised.
    pub set_by_person_id: Option<PersonId>,
    /// The device it was set on.
    pub set_on_device_id: DeviceId,
    /// The device that rings it. A reminder has none.
    pub ring_on_device_id: Option<DeviceId>,
    /// How long a timer runs.
    pub duration_ms: Option<u64>,
    /// The wall-clock minute an alarm or reminder is due.
    pub minute_of_day: Option<u16>,
    /// The weekdays it repeats on. Empty when it does not repeat.
    pub repeat_days: Vec<Weekday>,
    /// When a timer was started.
    pub started_at: Option<Timestamp>,
    /// The next occurrence. None when it is finished.
    pub next_due_at: Option<Timestamp>,
    /// The time left of a paused timer. None unless the timer is paused.
    pub remaining_ms: Option<u64>,
    /// Where the timer is.
    pub timer_state: TimerState,
    /// The occurrence this device last rang, or saw rung or stopped, by the
    /// moment it was due.
    pub last_rang_due_at: Option<Timestamp>,
    /// The version of the record: the position of the last event about it.
    pub version: Version,
}

impl DeviceTimer {
    fn from_timer(timer: Timer, started_at: Option<Timestamp>, version: Version) -> Self {
        Self {
            timer_id: timer.id,
            timer_kind: timer.kind,
            label: timer.label,
            set_by_person_id: timer.set_by,
            set_on_device_id: timer.set_on,
            ring_on_device_id: timer.ring_on,
            duration_ms: timer.duration_ms,
            minute_of_day: timer.minute_of_day,
            repeat_days: timer.repeat_days,
            started_at,
            next_due_at: timer.next_due_at,
            remaining_ms: timer.remaining_ms,
            timer_state: timer.state,
            last_rang_due_at: None,
            version,
        }
    }

    /// The device that rings this timer.
    fn rings_on(&self) -> &DeviceId {
        self.ring_on_device_id
            .as_ref()
            .unwrap_or(&self.set_on_device_id)
    }

    /// Mark the occurrence due at `due_at` as rung on this device or by a
    /// device's report, and move on to the next repeat, computed locally with
    /// `cal`.
    ///
    /// A desktop whose fixed-offset calendar differs from the household's can
    /// compute a different repeat than the server while it is offline. The
    /// server's `timer.rang` or `timer.stopped` for the occurrence then
    /// replaces it, see [`DeviceTimer::adopt_server_next`].
    fn mark_rung(&mut self, due_at: Timestamp, cal: &dyn LocalCalendar) {
        self.note_rung(due_at);
        if self.next_due_at != Some(due_at) {
            return;
        }
        match (self.repeat_days.is_empty(), self.minute_of_day) {
            (false, Some(minute)) => {
                self.timer_state = TimerState::Running;
                self.next_due_at = Some(next_repeat(minute, &self.repeat_days, due_at, cal));
            }
            _ => {
                self.timer_state = TimerState::Done;
                self.next_due_at = None;
            }
        }
    }
}

impl DeviceTimer {
    /// The timer counts down to `due`.
    fn run_until(&mut self, due: Timestamp) {
        self.timer_state = TimerState::Running;
        self.next_due_at = Some(due);
        self.remaining_ms = None;
    }

    /// Take a hand edit in. The next due time and the time left are the ones
    /// the editing device worked out.
    fn change(&mut self, changed: TimerChanged) {
        if let Some(label) = changed.label {
            self.label = label;
        }
        if let Some(length) = changed.duration_ms {
            self.duration_ms = Some(length);
        }
        if let Some(minute) = changed.minute_of_day {
            self.minute_of_day = Some(minute);
        }
        let repeat_cleared = changed.repeat_days.as_ref().is_some_and(Vec::is_empty);
        if let Some(days) = changed.repeat_days {
            self.repeat_days = days.into_iter().map(core_weekday).collect();
        }
        match changed.ring_on {
            Some(TimerRingPlace::SetOnDevice) => {
                self.ring_on_device_id = Some(self.set_on_device_id.clone());
            }
            Some(TimerRingPlace::Device { device_id }) => self.ring_on_device_id = Some(device_id),
            None => {}
        }
        match self.timer_state {
            TimerState::Paused => {
                if changed.remaining_ms.is_some() {
                    self.remaining_ms = changed.remaining_ms;
                }
            }
            TimerState::Running | TimerState::Ringing => {
                if let Some(due) = changed.next_due_at {
                    // A stale edit may carry an occurrence this device already
                    // rang: it does not bring that deadline back.
                    if self.last_rang_due_at.is_none_or(|last| due > last) {
                        self.next_due_at = Some(due);
                    }
                } else if repeat_cleared {
                    // No repeat is left: no occurrence follows the one that rings,
                    // whether this device still shows it ringing or already moved
                    // on to the next repeat. The server's schedule wins.
                    self.next_due_at = None;
                    if self.timer_state == TimerState::Running {
                        self.timer_state = TimerState::Done;
                    }
                }
            }
            TimerState::Done => {
                // The device rang its old deadline offline, and the server
                // accepted an edit with a later one: that countdown must ring.
                // An edit that carries a deadline no later than the one rung
                // is older than the ring and changes nothing.
                if let Some(due) = changed.next_due_at
                    && self.last_rang_due_at.is_some_and(|last| due > last)
                {
                    self.next_due_at = Some(due);
                    self.timer_state = TimerState::Running;
                }
            }
        }
    }

    fn note_rung(&mut self, due_at: Timestamp) {
        self.last_rang_due_at = Some(
            self.last_rang_due_at
                .map_or(due_at, |last| last.max(due_at)),
        );
    }

    /// The server rang or stopped the occurrence due at `due_at`, and says
    /// which occurrence follows. The server's value always wins over one this
    /// device computed itself. An event about an occurrence older than one the
    /// device already rang is ignored.
    fn adopt_server_next(&mut self, due_at: Timestamp, next_due_at: Option<Timestamp>) {
        // A report about an old occurrence does not touch a newer state: a
        // pause, or a restart that is waiting for its own due time.
        let current = match self.timer_state {
            TimerState::Paused => false,
            TimerState::Running => {
                self.timer_kind != TimerKind::Timer || self.next_due_at == Some(due_at)
            }
            TimerState::Ringing | TimerState::Done => true,
        };
        if !current {
            return;
        }
        self.note_rung(due_at);
        if self.last_rang_due_at != Some(due_at) {
            return;
        }
        self.next_due_at = next_due_at;
        self.timer_state = if next_due_at.is_some() {
            TimerState::Running
        } else {
            TimerState::Done
        };
    }
}

/// A local ring that is worked out but not yet written: the timer as it must be
/// saved, and the change that tells the server.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalRing {
    /// The timer as it must be saved after the ring.
    pub timer_after: DeviceTimer,
    /// The `timer.rang_on_device` change for the outbox.
    pub change: Change,
}

/// A local stop that is worked out but not yet written.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalStop {
    /// The timer as it must be saved after the stop.
    pub timer_after: DeviceTimer,
    /// The `timer.stopped` change for the outbox.
    pub change: Change,
}

/// Where a device keeps its timers. The device fills it from its own tables.
pub trait DeviceTimerStore: SendOutsideWasm + SyncOutsideWasm {
    /// Every timer the device holds.
    fn load_timers(&self) -> Result<Vec<DeviceTimer>, PortError>;
    /// Add a timer, or replace the one with the same id, with its repeat days.
    fn save_timer(&self, timer: &DeviceTimer) -> Result<(), PortError>;
    /// Remove a timer and its repeat days.
    fn remove_timer(&self, timer_id: &TimerId) -> Result<(), PortError>;
}

/// The timers of one device: kept up to date from events, and fired locally.
pub struct DeviceTimers {
    store: Arc<dyn DeviceTimerStore>,
    device: DeviceId,
}

impl DeviceTimers {
    /// The timers of `device`, kept in `store`.
    pub fn new(store: Arc<dyn DeviceTimerStore>, device: DeviceId) -> Self {
        Self { store, device }
    }

    /// Take one event of a log into the device's copy. Other kinds and broken
    /// payloads are ignored.
    pub fn apply(
        &self,
        event: &LogEvent,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<(), PortError> {
        let version = Version(event.seq.0);
        match event.kind.as_str() {
            TIMER_SET => {
                let Ok(set) = serde_json::from_value::<TimerSet>(event.data.clone()) else {
                    return Ok(());
                };
                let Ok(timer) = timer_from_set(&set, now, cal) else {
                    return Ok(());
                };
                if self.find(&timer.id)?.is_some() {
                    return Ok(());
                }
                self.store
                    .save_timer(&DeviceTimer::from_timer(timer, set.started_at, version))
            }
            TIMER_CANCELLED => {
                let Ok(cancelled) = serde_json::from_value::<TimerCancelled>(event.data.clone())
                else {
                    return Ok(());
                };
                self.store.remove_timer(&TimerId(cancelled.timer_id.0))
            }
            TIMER_RANG => {
                let Ok(rang) = serde_json::from_value::<TimerRang>(event.data.clone()) else {
                    return Ok(());
                };
                self.server_occurrence_rung(
                    &rang.timer_id.0,
                    rang.due_at,
                    rang.next_due_at,
                    version,
                )
            }
            TIMER_STOPPED => {
                let Ok(stopped) = serde_json::from_value::<TimerStopped>(event.data.clone()) else {
                    return Ok(());
                };
                self.server_occurrence_rung(
                    &stopped.timer_id.0,
                    stopped.due_at,
                    stopped.next_due_at,
                    version,
                )
            }
            TIMER_RANG_ON_DEVICE => {
                let Ok(rang) = serde_json::from_value::<TimerRangOnDevice>(event.data.clone())
                else {
                    return Ok(());
                };
                self.occurrence_rung(&rang.timer_id.0, rang.due_at, version, cal)
            }
            TIMER_PAUSED => {
                let Ok(paused) = serde_json::from_value::<TimerPaused>(event.data.clone()) else {
                    return Ok(());
                };
                self.fold(&paused.timer_id.0, version, |timer| {
                    timer.timer_state = TimerState::Paused;
                    timer.next_due_at = None;
                    timer.remaining_ms = Some(paused.remaining_ms);
                })
            }
            TIMER_RESUMED => {
                let Ok(resumed) = serde_json::from_value::<TimerResumed>(event.data.clone()) else {
                    return Ok(());
                };
                self.fold(&resumed.timer_id.0, version, |timer| {
                    timer.run_until(resumed.next_due_at);
                })
            }
            TIMER_RESTARTED => {
                let Ok(restarted) = serde_json::from_value::<TimerRestarted>(event.data.clone())
                else {
                    return Ok(());
                };
                self.fold(&restarted.timer_id.0, version, |timer| {
                    timer.run_until(restarted.next_due_at);
                })
            }
            TIMER_EXTENDED => {
                let Ok(extended) = serde_json::from_value::<TimerExtended>(event.data.clone())
                else {
                    return Ok(());
                };
                self.fold(&extended.timer_id.0, version, |timer| {
                    match (extended.next_due_at, extended.remaining_ms) {
                        (Some(due), _) => timer.run_until(due),
                        (None, Some(left)) => timer.remaining_ms = Some(left),
                        (None, None) => {}
                    }
                })
            }
            TIMER_CHANGED => {
                let Ok(changed) = serde_json::from_value::<TimerChanged>(event.data.clone()) else {
                    return Ok(());
                };
                self.fold(&changed.timer_id.0.clone(), version, |timer| {
                    timer.change(changed);
                })
            }
            _ => Ok(()),
        }
    }

    /// Change a timer the device holds, and move its version on. Nothing happens
    /// when the device does not hold it.
    fn fold(
        &self,
        timer_id: &str,
        version: Version,
        change: impl FnOnce(&mut DeviceTimer),
    ) -> Result<(), PortError> {
        let Some(mut timer) = self.find(&TimerId(timer_id.to_string()))? else {
            return Ok(());
        };
        change(&mut timer);
        timer.version = timer.version.max(version);
        self.store.save_timer(&timer)
    }

    /// The timers this device must ring now, and has not rung yet.
    pub fn due(&self, now: Timestamp) -> Result<Vec<DeviceTimer>, PortError> {
        Ok(self
            .store
            .load_timers()?
            .into_iter()
            .filter(|timer| {
                timer.timer_kind != TimerKind::Reminder
                    && !matches!(timer.timer_state, TimerState::Done | TimerState::Paused)
                    && timer.rings_on() == &self.device
                    && timer.next_due_at.is_some_and(|due| due <= now)
                    && timer.last_rang_due_at != timer.next_due_at
            })
            .collect())
    }

    /// Work out what ringing this timer does, and write nothing. The result
    /// holds the timer as it must be saved and the change for the outbox, so
    /// the caller can write both in one transaction. It is refused when the
    /// timer's current occurrence is not the one due at `expected_due_at`, so a
    /// stale or concurrent callback cannot advance the wrong repeat.
    pub fn plan_local_ring(
        &self,
        timer_id: &TimerId,
        expected_due_at: Timestamp,
        now: Timestamp,
        change: ChangeId,
        cal: &dyn LocalCalendar,
    ) -> Result<LocalRing, PortError> {
        let due_at = expected_due_at;
        let mut timer = self
            .find(timer_id)?
            .ok_or_else(|| PortError::not_found("that timer is not on this device"))?;
        if timer.timer_kind == TimerKind::Reminder {
            return Err(PortError::refused("a reminder is not rung by a device"));
        }
        if timer.timer_state == TimerState::Paused {
            return Err(PortError::refused("a paused timer does not ring"));
        }
        if timer.next_due_at != Some(due_at) {
            return Err(PortError::refused(
                "that occurrence is not the one the timer waits for",
            ));
        }
        timer.mark_rung(due_at, cal);
        let rang = TimerRangOnDevice {
            timer_id: heem_protocol::ids::TimerId(timer_id.0.clone()),
            due_at,
            device: self.device.clone(),
            rang_at: now,
        };
        Ok(LocalRing {
            timer_after: timer,
            change: rang_on_device_change(change, LogId::Household, &rang),
        })
    }

    /// The device rang this timer. The occurrence is marked rung in the store, so
    /// it never rings twice, also after a restart. The returned change goes to
    /// the outbox. A thin wrapper over [`Self::plan_local_ring`] for tests and
    /// fakes: the store write and the outbox are not atomic here, so a native
    /// caller saves `timer_after` and the change in one transaction instead.
    pub fn rang_locally(
        &self,
        timer_id: &TimerId,
        due_at: Timestamp,
        now: Timestamp,
        change: ChangeId,
        cal: &dyn LocalCalendar,
    ) -> Result<Change, PortError> {
        let ring = self.plan_local_ring(timer_id, due_at, now, change, cal)?;
        self.store.save_timer(&ring.timer_after)?;
        Ok(ring.change)
    }

    /// Work out what stopping the ringing occurrence due at `due_at` does, and
    /// write nothing. It is refused unless this device rang that occurrence, or
    /// saw it rung. The change carries no next due time, so the server's own
    /// value for a repeat stands, and it is based on the version the device
    /// holds (`Version(0)` for a timer set offline that the server has not
    /// confirmed). The row is done, or running on its next repeat. It returns
    /// `None`, a stop that changes nothing, when the timer has moved on since
    /// that occurrence rang: a pause, or a restart or edit that left it
    /// waiting for a new due time.
    pub fn plan_local_stop(
        &self,
        timer_id: &TimerId,
        due_at: Timestamp,
        change: ChangeId,
    ) -> Result<Option<LocalStop>, PortError> {
        let mut timer = self
            .find(timer_id)?
            .ok_or_else(|| PortError::not_found("that timer is not on this device"))?;
        if timer.last_rang_due_at != Some(due_at) {
            return Err(PortError::refused("that occurrence is not ringing here"));
        }
        let still_that_occurrence = match timer.timer_state {
            TimerState::Ringing | TimerState::Done => true,
            // Only a repeat waits for its next occurrence after a ring.
            TimerState::Running => !timer.repeat_days.is_empty(),
            TimerState::Paused => false,
        };
        if !still_that_occurrence {
            return Ok(None);
        }
        timer.timer_state = if timer.next_due_at.is_some() {
            TimerState::Running
        } else {
            TimerState::Done
        };
        let stopped = TimerStopped {
            timer_id: heem_protocol::ids::TimerId(timer_id.0.clone()),
            due_at,
            next_due_at: None,
        };
        Ok(Some(LocalStop {
            change: stop_timer_change(change, LogId::Household, timer.version, &stopped),
            timer_after: timer,
        }))
    }

    /// A ring or stop the server logged: the device adopts the server's next
    /// occurrence instead of computing one.
    fn server_occurrence_rung(
        &self,
        timer_id: &str,
        due_at: Timestamp,
        next_due_at: Option<Timestamp>,
        version: Version,
    ) -> Result<(), PortError> {
        let Some(mut timer) = self.find(&TimerId(timer_id.to_string()))? else {
            return Ok(());
        };
        timer.adopt_server_next(due_at, next_due_at);
        timer.version = timer.version.max(version);
        self.store.save_timer(&timer)
    }

    fn occurrence_rung(
        &self,
        timer_id: &str,
        due_at: Timestamp,
        version: Version,
        cal: &dyn LocalCalendar,
    ) -> Result<(), PortError> {
        let Some(mut timer) = self.find(&TimerId(timer_id.to_string()))? else {
            return Ok(());
        };
        timer.mark_rung(due_at, cal);
        timer.version = timer.version.max(version);
        self.store.save_timer(&timer)
    }

    fn find(&self, timer_id: &TimerId) -> Result<Option<DeviceTimer>, PortError> {
        Ok(self
            .store
            .load_timers()?
            .into_iter()
            .find(|timer| &timer.timer_id == timer_id))
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::Seq;
    use heem_protocol::timers::TimerKind as WireKind;

    use super::*;
    use crate::fakes::MemoryDeviceTimerStore;
    use crate::notifications::schedule::FixedOffsetCalendar;

    const CAL: FixedOffsetCalendar = FixedOffsetCalendar { offset_minutes: 0 };

    fn device() -> DeviceId {
        DeviceId("d1".into())
    }

    fn set_event(id: &str) -> LogEvent {
        let set = TimerSet {
            timer_id: heem_protocol::ids::TimerId(id.into()),
            kind: WireKind::Timer,
            label: "eggs".into(),
            set_by: None,
            set_on: device(),
            ring_on: None,
            duration_ms: Some(60_000),
            minute_of_day: None,
            repeat_days: Vec::new(),
            started_at: Some(Timestamp(0)),
            next_due_at: None,
        };
        LogEvent {
            seq: Seq(1),
            kind: TIMER_SET.into(),
            record_key: Some(format!("timer:{id}")),
            by: None,
            at: Timestamp(0),
            data: serde_json::to_value(set).unwrap(),
        }
    }

    #[test]
    fn a_due_timer_rings_once_also_after_a_restart() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        assert!(timers.due(Timestamp(59_999)).unwrap().is_empty());
        assert_eq!(timers.due(Timestamp(60_000)).unwrap().len(), 1);

        let change = timers
            .rang_locally(
                &TimerId("a".into()),
                Timestamp(60_000),
                Timestamp(60_010),
                ChangeId("c1".into()),
                &CAL,
            )
            .unwrap();
        assert_eq!(change.kind, TIMER_RANG_ON_DEVICE);
        assert_eq!(change.record_key.as_deref(), Some("timer:a"));
        assert_eq!(change.based_on, None);
        assert!(timers.due(Timestamp(70_000)).unwrap().is_empty());

        let rebuilt = DeviceTimers::new(store, device());
        assert!(rebuilt.due(Timestamp(70_000)).unwrap().is_empty());
    }

    const DAY_MS: i64 = 86_400_000;
    const EIGHT_MS: i64 = 8 * 3_600_000;

    /// An alarm at 08:00 on every day, first due on day 1.
    fn daily_alarm_event() -> LogEvent {
        let mut event = set_event("a");
        let mut set: TimerSet = serde_json::from_value(event.data).unwrap();
        set.kind = WireKind::Alarm;
        set.duration_ms = None;
        set.started_at = None;
        set.minute_of_day = Some(480);
        set.repeat_days = vec![
            heem_protocol::timers::Weekday::Monday,
            heem_protocol::timers::Weekday::Tuesday,
            heem_protocol::timers::Weekday::Wednesday,
            heem_protocol::timers::Weekday::Thursday,
            heem_protocol::timers::Weekday::Friday,
            heem_protocol::timers::Weekday::Saturday,
            heem_protocol::timers::Weekday::Sunday,
        ];
        set.next_due_at = Some(Timestamp(DAY_MS + EIGHT_MS));
        event.data = serde_json::to_value(set).unwrap();
        event
    }

    #[test]
    fn replaying_a_ring_on_a_later_day_advances_to_the_next_day_only() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        timers
            .apply(&daily_alarm_event(), Timestamp(0), &CAL)
            .unwrap();
        let rang = TimerRang {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            due_at: Timestamp(DAY_MS + EIGHT_MS),
            notification_id: heem_protocol::notifications::NotificationId("n1".into()),
            rang_at: Timestamp(DAY_MS + EIGHT_MS),
            next_due_at: Some(Timestamp(2 * DAY_MS + EIGHT_MS)),
        };
        let event = LogEvent {
            seq: Seq(2),
            kind: TIMER_RANG.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: Timestamp(DAY_MS + EIGHT_MS),
            data: serde_json::to_value(rang).unwrap(),
        };
        // Read three days later.
        timers.apply(&event, Timestamp(4 * DAY_MS), &CAL).unwrap();
        let timer = store.load_timers().unwrap().remove(0);
        assert_eq!(timer.next_due_at, Some(Timestamp(2 * DAY_MS + EIGHT_MS)));
    }

    #[test]
    fn a_server_stop_overrides_the_locally_computed_next_occurrence() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        timers
            .apply(&daily_alarm_event(), Timestamp(0), &CAL)
            .unwrap();
        let first = Timestamp(DAY_MS + EIGHT_MS);
        timers
            .rang_locally(
                &TimerId("a".into()),
                first,
                first,
                ChangeId("c1".into()),
                &CAL,
            )
            .unwrap();
        let local = store.load_timers().unwrap().remove(0);
        assert_eq!(local.next_due_at, Some(Timestamp(2 * DAY_MS + EIGHT_MS)));

        // The household calendar puts the next occurrence an hour later.
        let server_next = Timestamp(2 * DAY_MS + EIGHT_MS + 3_600_000);
        let stopped = TimerStopped {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            due_at: first,
            next_due_at: Some(server_next),
        };
        let event = LogEvent {
            seq: Seq(2),
            kind: TIMER_STOPPED.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: first,
            data: serde_json::to_value(stopped).unwrap(),
        };
        timers.apply(&event, Timestamp(first.0 + 1), &CAL).unwrap();
        let timer = store.load_timers().unwrap().remove(0);
        assert_eq!(timer.next_due_at, Some(server_next));
        assert_eq!(timer.last_rang_due_at, Some(first));
    }

    #[test]
    fn a_late_stop_of_an_old_occurrence_keeps_a_newer_pause() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        timers
            .rang_locally(
                &TimerId("a".into()),
                Timestamp(60_000),
                Timestamp(60_010),
                ChangeId("c1".into()),
                &CAL,
            )
            .unwrap();
        // Another device restarted it and paused the new countdown.
        let event = |seq: u64, kind: &str, data: serde_json::Value| LogEvent {
            seq: Seq(seq),
            kind: kind.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: Timestamp(61_000),
            data,
        };
        let id = || heem_protocol::ids::TimerId("a".into());
        let restarted = TimerRestarted {
            timer_id: id(),
            next_due_at: Timestamp(121_000),
        };
        let paused = TimerPaused {
            timer_id: id(),
            remaining_ms: 50_000,
        };
        let stopped = TimerStopped {
            timer_id: id(),
            due_at: Timestamp(60_000),
            next_due_at: None,
        };
        for (seq, kind, data) in [
            (2, TIMER_RESTARTED, serde_json::to_value(restarted).unwrap()),
            (3, TIMER_PAUSED, serde_json::to_value(paused).unwrap()),
            (4, TIMER_STOPPED, serde_json::to_value(stopped).unwrap()),
        ] {
            timers
                .apply(&event(seq, kind, data), Timestamp(62_000), &CAL)
                .unwrap();
        }
        let timer = store.load_timers().unwrap().remove(0);
        assert_eq!(timer.timer_state, TimerState::Paused);
        assert_eq!(timer.remaining_ms, Some(50_000));
    }

    #[test]
    fn clearing_the_repeat_after_a_server_ring_leaves_no_later_occurrence() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        timers
            .apply(&daily_alarm_event(), Timestamp(0), &CAL)
            .unwrap();
        let first = Timestamp(DAY_MS + EIGHT_MS);
        let rang = TimerRang {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            due_at: first,
            notification_id: heem_protocol::notifications::NotificationId("n1".into()),
            rang_at: first,
            next_due_at: Some(Timestamp(2 * DAY_MS + EIGHT_MS)),
        };
        let changed = TimerChanged {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            label: None,
            duration_ms: None,
            minute_of_day: None,
            repeat_days: Some(Vec::new()),
            ring_on: None,
            // The alarm still rings, so the server holds no next occurrence.
            next_due_at: None,
            remaining_ms: None,
        };
        for (seq, kind, data) in [
            (2, TIMER_RANG, serde_json::to_value(rang).unwrap()),
            (3, TIMER_CHANGED, serde_json::to_value(changed).unwrap()),
        ] {
            let event = LogEvent {
                seq: Seq(seq),
                kind: kind.into(),
                record_key: Some("timer:a".into()),
                by: None,
                at: first,
                data,
            };
            timers.apply(&event, Timestamp(first.0 + 1), &CAL).unwrap();
        }
        let timer = store.load_timers().unwrap().remove(0);
        assert_eq!(timer.next_due_at, None);
        assert_eq!(timer.timer_state, TimerState::Done);
        assert!(timers.due(Timestamp(5 * DAY_MS)).unwrap().is_empty());
    }

    #[test]
    fn a_stale_label_edit_does_not_bring_back_a_deadline_the_device_rang() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        timers
            .apply(&daily_alarm_event(), Timestamp(0), &CAL)
            .unwrap();
        let first = Timestamp(DAY_MS + EIGHT_MS);
        let second = Timestamp(2 * DAY_MS + EIGHT_MS);
        for (due, change) in [(first, "c1"), (second, "c2")] {
            timers
                .rang_locally(
                    &TimerId("a".into()),
                    due,
                    due,
                    ChangeId(change.into()),
                    &CAL,
                )
                .unwrap();
        }
        // The server echoes a label edit made between the two rings: it still
        // holds the first occurrence as the next due time.
        let changed = TimerChanged {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            label: Some("wake up".into()),
            duration_ms: None,
            minute_of_day: None,
            repeat_days: None,
            ring_on: None,
            next_due_at: Some(first),
            remaining_ms: None,
        };
        let event = LogEvent {
            seq: Seq(2),
            kind: TIMER_CHANGED.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: first,
            data: serde_json::to_value(changed).unwrap(),
        };
        timers.apply(&event, Timestamp(second.0 + 1), &CAL).unwrap();
        let timer = store.load_timers().unwrap().remove(0);
        assert_eq!(timer.label, "wake up");
        assert_eq!(timer.next_due_at, Some(Timestamp(3 * DAY_MS + EIGHT_MS)));
        assert!(timers.due(Timestamp(second.0 + 1)).unwrap().is_empty());
    }

    #[test]
    fn an_accepted_length_edit_revives_a_countdown_the_device_rang_offline() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        // Offline, the device rings its old deadline.
        timers
            .rang_locally(
                &TimerId("a".into()),
                Timestamp(60_000),
                Timestamp(60_010),
                ChangeId("c1".into()),
                &CAL,
            )
            .unwrap();
        // On reconnect it gets the edit the server accepted: a longer length.
        let changed = TimerChanged {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            label: None,
            duration_ms: Some(120_000),
            minute_of_day: None,
            repeat_days: None,
            ring_on: None,
            next_due_at: Some(Timestamp(120_000)),
            remaining_ms: None,
        };
        let event = LogEvent {
            seq: Seq(2),
            kind: TIMER_CHANGED.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: Timestamp(1_000),
            data: serde_json::to_value(changed).unwrap(),
        };
        timers.apply(&event, Timestamp(61_000), &CAL).unwrap();
        let timer = store.load_timers().unwrap().remove(0);
        assert_eq!(timer.timer_state, TimerState::Running);
        assert_eq!(timer.next_due_at, Some(Timestamp(120_000)));
        assert_eq!(timers.due(Timestamp(120_000)).unwrap().len(), 1);
    }

    #[test]
    fn planning_a_local_ring_writes_nothing() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        let before = store.load_timers().unwrap();
        let ring = timers
            .plan_local_ring(
                &TimerId("a".into()),
                Timestamp(60_000),
                Timestamp(60_010),
                ChangeId("c1".into()),
                &CAL,
            )
            .unwrap();
        assert_eq!(store.load_timers().unwrap(), before);
        assert_eq!(ring.timer_after.timer_state, TimerState::Done);
        assert_eq!(ring.timer_after.next_due_at, None);
        assert_eq!(ring.timer_after.last_rang_due_at, Some(Timestamp(60_000)));
        assert_eq!(ring.change.kind, TIMER_RANG_ON_DEVICE);
        assert_eq!(ring.change.record_key.as_deref(), Some("timer:a"));
    }

    #[test]
    fn a_local_ring_of_a_stale_occurrence_is_refused() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store, device());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        let refused = timers.rang_locally(
            &TimerId("a".into()),
            Timestamp(1_000),
            Timestamp(60_010),
            ChangeId("c1".into()),
            &CAL,
        );
        assert!(refused.is_err());
        assert_eq!(timers.due(Timestamp(70_000)).unwrap().len(), 1);
    }

    #[test]
    fn an_incoming_ring_of_the_same_occurrence_makes_it_not_due() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store, device());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        let rang = TimerRang {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            due_at: Timestamp(60_000),
            notification_id: heem_protocol::notifications::NotificationId("n1".into()),
            rang_at: Timestamp(60_001),
            next_due_at: None,
        };
        let event = LogEvent {
            seq: Seq(2),
            kind: TIMER_RANG.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: Timestamp(60_001),
            data: serde_json::to_value(rang).unwrap(),
        };
        timers.apply(&event, Timestamp(60_002), &CAL).unwrap();
        assert!(timers.due(Timestamp(70_000)).unwrap().is_empty());
    }
}
