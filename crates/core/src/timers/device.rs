//! A device's own copy of the timers, and what it rings by itself.
//!
//! The device keeps one row per timer, with its repeat days, in its own tables
//! (`timers` and `timer_repeat_days`). It fills them from the events it is sent
//! and rings what is due, also when the server cannot be reached.

use std::sync::Arc;

use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Timestamp, Version};
use heem_protocol::sync::{Change, LogEvent};
use heem_protocol::timers::{
    TIMER_CANCELLED, TIMER_CHANGED, TIMER_EXTENDED, TIMER_PAUSED, TIMER_RANG,
    TIMER_RANG_AFTER_SNOOZE, TIMER_RANG_ON_DEVICE, TIMER_RESTARTED, TIMER_RESUMED, TIMER_SET,
    TIMER_SNOOZED_ON_DEVICE, TIMER_STOPPED, TimerCancelled, TimerChanged, TimerExtended,
    TimerMadeOn, TimerPaused, TimerRang, TimerRangAfterSnooze, TimerRangOnDevice, TimerRestarted,
    TimerResumed, TimerRingPlace, TimerSet, TimerSnoozedOnDevice, TimerStopped,
};

use crate::notifications::schedule::{LocalCalendar, Weekday};
use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

use super::book::TimerError;
use super::events::{
    core_weekday, timer_changed_payload, timer_extended_payload, timer_from_set,
    timer_paused_payload, timer_restarted_payload, timer_resumed_payload, timer_set_payload,
};
use super::model::{NewTimer, Timer, TimerEdit, TimerId, TimerKind, TimerState};
use super::schedule::{first_due, kept_date, repeat_after_ring};
use super::sync::{
    cancel_timer_change, change_timer_change, extend_timer_change, pause_timer_change,
    rang_after_snooze_change, rang_on_device_change, restart_timer_change, resume_timer_change,
    set_timer_change, snoozed_on_device_change, stop_timer_change,
};

/// How long a snooze on the device lasts, in milliseconds: 10 minutes.
pub const SNOOZE_MS: i64 = 10 * 60_000;

/// A snooze the device keeps: the occurrence that was snoozed, and when it
/// rings again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceSnooze {
    /// The occurrence that was snoozed: the time it was due.
    pub due_at: Timestamp,
    /// When it rings again.
    pub snoozed_until: Timestamp,
}

/// An occurrence this device rang and that nobody has stopped, snoozed or
/// moved on from yet: the one that rings on this device now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceRing {
    /// The occurrence that rings: the time it was due, in milliseconds.
    pub due_at: Timestamp,
    /// When this device rang it.
    pub rang_at: Timestamp,
    /// When the person snoozed it, if it rings again after a snooze.
    pub snoozed_at: Option<Timestamp>,
}

impl DeviceSnooze {
    /// When the person pressed Snooze.
    pub fn snoozed_at(&self) -> Timestamp {
        Timestamp(self.snoozed_until.0 - SNOOZE_MS)
    }
}

/// Whether a snooze was made after a stop: a person's stop may arrive late, and
/// is about what rang when it was pressed. False when a moment is not known.
fn snoozed_after(stopped_at: Option<Timestamp>, snoozed_at: Option<Timestamp>) -> bool {
    stopped_at
        .zip(snoozed_at)
        .is_some_and(|(stopped, snoozed)| snoozed > stopped)
}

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
    /// The day an alarm or reminder that rings once is due, or the first day a
    /// repeating one may ring.
    pub due_date: Option<CalendarDate>,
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
    /// True when the timer is done because a device rang it and nobody
    /// stopped it. Only then does a done timer take "+1 minute" or "Restart".
    /// The server's own stop that follows a device's ring does not clear it.
    pub finished_by_device_ring: bool,
    /// False for an alarm that is switched off: it rings nowhere.
    pub switched_on: bool,
    /// The snooze of the occurrence this device rang, if it is snoozed.
    pub snoozed: Option<DeviceSnooze>,
    /// The occurrence that rings on this device now, if there is one.
    pub ringing: Option<DeviceRing>,
    /// The version of the record: the position of the last event about it.
    pub version: Version,
}

impl DeviceTimer {
    fn from_timer(timer: Timer, started_at: Option<Timestamp>, version: Version) -> Self {
        Self {
            finished_by_device_ring: timer.finished_by_device_ring,
            switched_on: timer.switched_on,
            snoozed: None,
            ringing: None,
            timer_id: timer.id,
            timer_kind: timer.kind,
            label: timer.label,
            set_by_person_id: timer.set_by,
            set_on_device_id: timer.set_on,
            ring_on_device_id: timer.ring_on,
            duration_ms: timer.duration_ms,
            minute_of_day: timer.minute_of_day,
            due_date: timer.due_date,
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
    /// `cal`: the first one after `now`, so the repeats missed while the device
    /// was off do not ring one after the other.
    ///
    /// A desktop in another time zone than the household's can compute a
    /// different repeat than the server while it is offline. The server's
    /// `timer.rang` or `timer.stopped` for the occurrence then replaces it, see
    /// [`DeviceTimer::adopt_server_next`].
    fn mark_rung(&mut self, due_at: Timestamp, now: Timestamp, cal: &dyn LocalCalendar) {
        self.note_rung(due_at);
        if self.next_due_at != Some(due_at) {
            return;
        }
        // A new occurrence ends the snooze of an earlier one. The report of
        // the occurrence that is snoozed (this device's own ring, echoed back)
        // leaves its snooze alone.
        if self.snoozed.is_some_and(|snooze| snooze.due_at != due_at) {
            self.snoozed = None;
        }
        if self.ringing.is_some_and(|ring| ring.due_at != due_at) {
            self.ringing = None;
        }
        match (self.repeat_days.is_empty(), self.minute_of_day) {
            (false, Some(minute)) => {
                self.timer_state = TimerState::Running;
                self.next_due_at = Some(repeat_after_ring(
                    minute,
                    &self.repeat_days,
                    due_at,
                    now,
                    cal,
                ));
                self.finished_by_device_ring = false;
            }
            _ => {
                self.timer_state = TimerState::Done;
                self.next_due_at = None;
                self.finished_by_device_ring = true;
            }
        }
    }

    /// The timer as the rules of the server's timer model see it.
    fn to_timer(&self) -> Timer {
        Timer {
            id: self.timer_id.clone(),
            kind: self.timer_kind,
            label: self.label.clone(),
            set_by: self.set_by_person_id.clone(),
            set_on: self.set_on_device_id.clone(),
            ring_on: self.ring_on_device_id.clone(),
            duration_ms: self.duration_ms,
            minute_of_day: self.minute_of_day,
            due_date: self.due_date,
            repeat_days: self.repeat_days.clone(),
            state: self.timer_state,
            next_due_at: self.next_due_at,
            remaining_ms: self.remaining_ms,
            finished_by_device_ring: self.finished_by_device_ring,
            switched_on: self.switched_on,
            created_at: self.started_at.unwrap_or(Timestamp(0)),
            // The server deletes finished timers and follows a new time zone; the
            // device only follows the server.
            finished_at: None,
            last_rang_date: None,
        }
    }

    /// Take over what a rule changed in the timer. A change of the due time, the
    /// time left or the state ends a snooze.
    fn take_edit(&mut self, timer: Timer) {
        if self.next_due_at != timer.next_due_at
            || self.remaining_ms != timer.remaining_ms
            || self.timer_state != timer.state
            || self.switched_on != timer.switched_on
        {
            self.snoozed = None;
            self.ringing = None;
        }
        self.label = timer.label;
        self.ring_on_device_id = timer.ring_on;
        self.duration_ms = timer.duration_ms;
        self.minute_of_day = timer.minute_of_day;
        self.due_date = timer.due_date;
        self.repeat_days = timer.repeat_days;
        self.timer_state = timer.state;
        self.next_due_at = timer.next_due_at;
        self.remaining_ms = timer.remaining_ms;
        self.finished_by_device_ring = timer.finished_by_device_ring;
        self.switched_on = timer.switched_on;
    }

    /// When this device last rang or snoozed this timer, on its own clock. A
    /// snooze has no time of its own: it is made `SNOOZE_MS` before it ends.
    fn local_activity_at(&self) -> Option<Timestamp> {
        let rang = self.ringing.map(|ring| ring.rang_at);
        let snoozed = self
            .snoozed
            .map(|snooze| Timestamp(snooze.snoozed_until.0.saturating_sub(SNOOZE_MS)));
        rang.into_iter().chain(snoozed).max()
    }

    /// Take over what only this device knows from the row this one replaces: what
    /// it rang, rings now and snoozed. So an occurrence it rang does not ring
    /// again, also when the refused change had given that occurrence a later time.
    pub fn keep_local_ring(&mut self, held: &DeviceTimer, now: Timestamp) {
        let Some(rang) = held.last_rang_due_at else {
            return;
        };
        if self
            .next_due_at
            .is_some_and(|due| due <= rang && due <= now)
        {
            self.last_rang_due_at = self.next_due_at;
        } else {
            self.note_rung(rang);
        }
        let same_occurrence =
            |due_at: Timestamp| self.last_rang_due_at == Some(due_at) && self.switched_on;
        if self.timer_state == TimerState::Paused || self.snoozed.is_some() {
            return;
        }
        self.snoozed = held.snoozed.filter(|snooze| same_occurrence(snooze.due_at));
        self.ringing = held
            .ringing
            .filter(|ring| self.snoozed.is_none() && same_occurrence(ring.due_at));
    }

    /// Whether this device must ring the occurrence due now, for the first time.
    fn due_to_ring(&self, device: &DeviceId, now: Timestamp) -> bool {
        self.timer_kind != TimerKind::Reminder
            && self.switched_on
            && !matches!(self.timer_state, TimerState::Done | TimerState::Paused)
            && self.rings_on() == device
            && self.next_due_at.is_some_and(|due| due <= now)
            && self.last_rang_due_at != self.next_due_at
    }

    /// Whether this device must ring a snoozed occurrence again now.
    fn snooze_returns(&self, device: &DeviceId, now: Timestamp) -> bool {
        self.timer_kind != TimerKind::Reminder
            && self.switched_on
            && self.timer_state != TimerState::Paused
            && self.rings_on() == device
            && self
                .snoozed
                .is_some_and(|snooze| snooze.snoozed_until <= now)
    }
}

impl DeviceTimer {
    /// Whether `device` must ring this timer now: an occurrence that is due and
    /// did not ring yet, or one whose snooze has ended.
    pub fn is_due_on(&self, device: &DeviceId, now: Timestamp) -> bool {
        self.due_to_ring(device, now) || self.snooze_returns(device, now)
    }

    /// The timer counts down to `due`.
    fn run_until(&mut self, due: Timestamp) {
        // A new due time ends a snooze or ring of an earlier one. This device's
        // own echoes of changes older than its ring or snooze never get here:
        // see `fold_edit`.
        if self.next_due_at != Some(due) || self.timer_state != TimerState::Running {
            self.snoozed = None;
            self.ringing = None;
        }
        self.timer_state = TimerState::Running;
        self.next_due_at = Some(due);
        self.remaining_ms = None;
        self.finished_by_device_ring = false;
    }

    /// Take a hand edit in. The next due time and the time left are the ones
    /// the editing device worked out.
    fn change(&mut self, changed: TimerChanged) {
        // An edit of when it rings. Without one the due time moved by itself,
        // because the household's time zone changed: that ends no ring.
        let new_schedule = changed.duration_ms.is_some()
            || changed.minute_of_day.is_some()
            || changed.repeat_days.is_some()
            || changed.switched_on.is_some()
            || changed.due_date != self.due_date;
        if let Some(label) = changed.label {
            self.label = label;
        }
        if let Some(length) = changed.duration_ms {
            self.duration_ms = Some(length);
        }
        if let Some(minute) = changed.minute_of_day {
            self.minute_of_day = Some(minute);
        }
        // The event always says which day it has after the edit.
        self.due_date = changed.due_date;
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
        if let Some(on) = changed.switched_on {
            self.switched_on = on;
        }
        if changed.switched_on == Some(false) {
            // An alarm that is off rings nowhere: what rings or is snoozed here
            // ends, whatever state it was in.
            self.snoozed = None;
            self.ringing = None;
            self.finished_by_device_ring = false;
        }
        match self.timer_state {
            TimerState::Paused => {
                if changed.remaining_ms.is_some() {
                    self.remaining_ms = changed.remaining_ms;
                }
            }
            TimerState::Running | TimerState::Ringing => {
                if changed.switched_on == Some(false) {
                    // An alarm that is off has no next occurrence; its ring ends
                    // as a stop ends it.
                    self.next_due_at = None;
                    if self.timer_state == TimerState::Ringing {
                        self.timer_state = if self.repeat_days.is_empty() {
                            TimerState::Done
                        } else {
                            TimerState::Running
                        };
                    }
                } else if let Some(due) = changed.next_due_at {
                    // A stale edit may carry an occurrence this device already
                    // rang: it does not bring that deadline back.
                    if self.last_rang_due_at.is_none_or(|last| due > last) {
                        if new_schedule && self.next_due_at != Some(due) {
                            // A new due time ends the snooze of the one before.
                            self.snoozed = None;
                            self.ringing = None;
                        }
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
                // A finished alarm switched on again is the same: the server counted
                // its next occurrence from the switch.
                // A deadline this device already rang is not a new one.
                if let Some(due) = changed.next_due_at
                    && self.last_rang_due_at.is_none_or(|last| due > last)
                    && (changed.switched_on == Some(true) || self.last_rang_due_at.is_some())
                {
                    self.next_due_at = Some(due);
                    self.timer_state = TimerState::Running;
                    self.finished_by_device_ring = false;
                    self.snoozed = None;
                    self.ringing = None;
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
        if next_due_at.is_some() {
            self.timer_state = TimerState::Running;
            self.finished_by_device_ring = false;
        } else {
            // A timer already done keeps what it was: the server's own stop
            // after a device's ring is not a person's stop.
            if self.timer_state != TimerState::Done {
                self.finished_by_device_ring = true;
            }
            self.timer_state = TimerState::Done;
        }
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

/// A local change that is worked out but not yet written: a new timer, an
/// edit, a snooze, or the ring after one.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalEdit {
    /// The timer as it must be saved after the change.
    pub timer_after: DeviceTimer,
    /// The change for the outbox.
    pub change: Change,
}

/// A local cancel that is worked out but not yet written.
#[derive(Clone, Debug, PartialEq)]
pub struct LocalCancel {
    /// The timer to remove from the device's copy.
    pub timer_id: TimerId,
    /// The `timer.cancelled` change for the outbox.
    pub change: Change,
}

/// A timer a person makes by hand on this device.
#[derive(Clone, Debug, PartialEq)]
pub struct NewLocalTimer {
    /// The new timer's id, a UUID made by the device.
    pub timer_id: TimerId,
    /// The person at the device, when someone was recognised.
    pub set_by: Option<PersonId>,
    /// What to set.
    pub new: NewTimer,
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
                )?;
                // The server's own ring ends no snooze, but for one: that of a web
                // app that stayed silent, for which the server rang the others.
                if rang.in_place_of.as_ref() != Some(&self.device) {
                    return Ok(());
                }
                self.fold(&rang.timer_id.0, version, |timer| {
                    timer.snoozed = timer.snoozed.filter(|snooze| {
                        snooze.due_at != rang.due_at || snooze.snoozed_until > rang.rang_at
                    });
                })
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
                )?;
                self.fold(&stopped.timer_id.0, version, |timer| {
                    // The ring and the snooze on this device end only on a
                    // person's stop: the server logs its own stop of an
                    // occurrence right after the device's report of that ring,
                    // and that stop is not a person's. A person's stop from
                    // another device or client ends both here, and the timer is
                    // no longer one that nobody stopped. It leaves a snooze that
                    // was made after it, also once that rings again. Otherwise a
                    // ring ends by this device's stop or snooze, a cancel, or an
                    // edit that moves the occurrence.
                    if stopped.stopped_by_person {
                        if timer.snoozed.is_some_and(|snooze| {
                            snooze.due_at == stopped.due_at
                                && !snoozed_after(stopped.stopped_at, Some(snooze.snoozed_at()))
                        }) {
                            timer.snoozed = None;
                        }
                        if timer.ringing.is_some_and(|ring| {
                            ring.due_at == stopped.due_at
                                && !snoozed_after(stopped.stopped_at, ring.snoozed_at)
                        }) {
                            timer.ringing = None;
                        }
                        if timer.last_rang_due_at == Some(stopped.due_at) {
                            timer.finished_by_device_ring = false;
                        }
                    }
                })
            }
            TIMER_SNOOZED_ON_DEVICE => {
                let Ok(snoozed) =
                    serde_json::from_value::<TimerSnoozedOnDevice>(event.data.clone())
                else {
                    return Ok(());
                };
                // This device's own snooze, echoed back: it is applied when an
                // earlier echo took it away, and is already there otherwise.
                // One that has run out has rung again, and does not come back.
                if snoozed.device != self.device || snoozed.snoozed_until <= now {
                    return Ok(());
                }
                self.fold(&snoozed.timer_id.0, version, |timer| {
                    let current = timer.last_rang_due_at == Some(snoozed.due_at)
                        && timer.timer_state != TimerState::Paused
                        && timer.snoozed.is_none_or(|held| {
                            held.due_at != snoozed.due_at
                                || held.snoozed_until < snoozed.snoozed_until
                        });
                    if current {
                        timer.snoozed = Some(DeviceSnooze {
                            due_at: snoozed.due_at,
                            snoozed_until: snoozed.snoozed_until,
                        });
                        timer.ringing = None;
                    }
                })
            }
            // The occurrence rang before: only the version moves on.
            TIMER_RANG_AFTER_SNOOZE => {
                let Ok(rang) = serde_json::from_value::<TimerRangAfterSnooze>(event.data.clone())
                else {
                    return Ok(());
                };
                self.fold(&rang.timer_id.0, version, |_| ())
            }
            TIMER_RANG_ON_DEVICE => {
                let Ok(rang) = serde_json::from_value::<TimerRangOnDevice>(event.data.clone())
                else {
                    return Ok(());
                };
                self.occurrence_rung(&rang.timer_id.0, rang.due_at, version, now, cal)
            }
            TIMER_PAUSED => {
                let Ok(paused) = serde_json::from_value::<TimerPaused>(event.data.clone()) else {
                    return Ok(());
                };
                self.fold_edit(&paused.timer_id.0, version, &paused.made_on, |timer| {
                    timer.timer_state = TimerState::Paused;
                    timer.next_due_at = None;
                    timer.remaining_ms = Some(paused.remaining_ms);
                })
            }
            TIMER_RESUMED => {
                let Ok(resumed) = serde_json::from_value::<TimerResumed>(event.data.clone()) else {
                    return Ok(());
                };
                self.fold_edit(&resumed.timer_id.0, version, &resumed.made_on, |timer| {
                    timer.run_until(resumed.next_due_at);
                })
            }
            TIMER_RESTARTED => {
                let Ok(restarted) = serde_json::from_value::<TimerRestarted>(event.data.clone())
                else {
                    return Ok(());
                };
                self.fold_edit(
                    &restarted.timer_id.0,
                    version,
                    &restarted.made_on,
                    |timer| timer.run_until(restarted.next_due_at),
                )
            }
            TIMER_EXTENDED => {
                let Ok(extended) = serde_json::from_value::<TimerExtended>(event.data.clone())
                else {
                    return Ok(());
                };
                self.fold_edit(
                    &extended.timer_id.0,
                    version,
                    &extended.made_on,
                    |timer| match (extended.next_due_at, extended.remaining_ms) {
                        (Some(due), _) => timer.run_until(due),
                        (None, Some(left)) => timer.remaining_ms = Some(left),
                        (None, None) => {}
                    },
                )
            }
            TIMER_CHANGED => {
                let Ok(changed) = serde_json::from_value::<TimerChanged>(event.data.clone()) else {
                    return Ok(());
                };
                let (timer_id, made_on) = (changed.timer_id.0.clone(), changed.made_on.clone());
                self.fold_edit(&timer_id, version, &made_on, |timer| {
                    timer.change(changed);
                })
            }
            _ => Ok(()),
        }
    }

    /// Fold an event of a hand edit. An event this device made itself, before
    /// a ring or snooze it holds, only moves the version on: its effect is in
    /// the local row already, and it must not undo the newer state. Both times
    /// are this device's own clock, so skew between devices does not matter.
    fn fold_edit(
        &self,
        timer_id: &str,
        version: Version,
        made_on: &Option<TimerMadeOn>,
        change: impl FnOnce(&mut DeviceTimer),
    ) -> Result<(), PortError> {
        let Some(mut timer) = self.find(&TimerId(timer_id.to_string()))? else {
            return Ok(());
        };
        let older_own = made_on.as_ref().is_some_and(|made| {
            made.device == self.device
                && timer
                    .local_activity_at()
                    .is_some_and(|activity| made.at < activity)
        });
        if !older_own {
            change(&mut timer);
        }
        timer.version = timer.version.max(version);
        self.store.save_timer(&timer)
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

    /// The timers this device must ring now: those due that it has not rung
    /// yet, and those whose snooze has ended. A snoozed timer is returned once:
    /// [`Self::plan_snooze_return`] ends the snooze.
    pub fn due(&self, now: Timestamp) -> Result<Vec<DeviceTimer>, PortError> {
        Ok(self
            .store
            .load_timers()?
            .into_iter()
            .filter(|timer| timer.is_due_on(&self.device, now))
            .collect())
    }

    /// Work out what ringing a snoozed occurrence again does, and write nothing.
    /// The snooze ends, so it rings once. The occurrence stays the one the
    /// device rang (`last_rang_due_at`), so a stop still works. No change goes
    /// to the server: it knows the snooze. A web app says that it rang, with
    /// [`Self::plan_reported_snooze_return`].
    pub fn plan_snooze_return(
        &self,
        timer_id: &TimerId,
        now: Timestamp,
    ) -> Result<DeviceTimer, PortError> {
        let mut timer = self.held(timer_id)?;
        if !timer.snooze_returns(&self.device, now) {
            return Err(PortError::refused("that timer is not snoozed until now"));
        }
        // The snoozed occurrence rings again: it is the one a stop names.
        timer.ringing = timer.snoozed.map(|snooze| DeviceRing {
            due_at: snooze.due_at,
            rang_at: now,
            snoozed_at: Some(snooze.snoozed_at()),
        });
        timer.snoozed = None;
        Ok(timer)
    }

    /// [`Self::plan_snooze_return`], with the change that tells the server that it
    /// rang again. For a web app: without that change the server rings the other
    /// devices.
    pub fn plan_reported_snooze_return(
        &self,
        timer_id: &TimerId,
        now: Timestamp,
        change: ChangeId,
    ) -> Result<LocalEdit, PortError> {
        let timer_after = self.plan_snooze_return(timer_id, now)?;
        let ring = timer_after
            .ringing
            .ok_or_else(|| PortError::refused("that timer does not ring"))?;
        let rang = TimerRangAfterSnooze {
            timer_id: heem_protocol::ids::TimerId(timer_id.0.clone()),
            due_at: ring.due_at,
            device: self.device.clone(),
            rang_at: ring.rang_at,
        };
        Ok(LocalEdit {
            change: rang_after_snooze_change(change, LogId::Household, &rang),
            timer_after,
        })
    }

    /// Work out a snooze of the occurrence due at `due_at`, which this device
    /// rang, and write nothing. It rings again after [`SNOOZE_MS`]. The change
    /// is a fact, like a ring, and is based on no version. A later snooze of the
    /// same occurrence replaces this one.
    pub fn plan_local_snooze(
        &self,
        timer_id: &TimerId,
        due_at: Timestamp,
        now: Timestamp,
        change: ChangeId,
    ) -> Result<LocalEdit, PortError> {
        let mut timer = self.held(timer_id)?;
        if timer.timer_kind == TimerKind::Reminder
            || timer.timer_state == TimerState::Paused
            || timer.last_rang_due_at != Some(due_at)
            || timer.rings_on() != &self.device
        {
            return Err(PortError::refused("that occurrence is not ringing here"));
        }
        let snoozed_until = Timestamp(now.0.saturating_add(SNOOZE_MS));
        timer.snoozed = Some(DeviceSnooze {
            due_at,
            snoozed_until,
        });
        timer.ringing = None;
        let snoozed = TimerSnoozedOnDevice {
            timer_id: heem_protocol::ids::TimerId(timer_id.0.clone()),
            due_at,
            device: self.device.clone(),
            snoozed_until,
        };
        Ok(LocalEdit {
            change: snoozed_on_device_change(change, LogId::Household, &snoozed),
            timer_after: timer,
        })
    }

    /// Work out a new timer, alarm or reminder made by hand on this device, and
    /// write nothing. The change is based on no version. The due time is
    /// worked out here, so the server's echo changes nothing.
    pub fn plan_local_set(
        &self,
        request: &NewLocalTimer,
        now: Timestamp,
        change: ChangeId,
        cal: &dyn LocalCalendar,
    ) -> Result<LocalEdit, PortError> {
        if self.find(&request.timer_id)?.is_some() {
            return Err(PortError::refused("that timer is already on this device"));
        }
        let refuse = |error: TimerError| PortError::refused(error.to_string());
        let new = &request.new;
        let next_due_at = first_due(new, now, cal).map_err(refuse)?;
        let ring_on = (new.kind != TimerKind::Reminder)
            .then(|| new.ring_on.clone().unwrap_or_else(|| self.device.clone()));
        let draft = Timer {
            id: request.timer_id.clone(),
            kind: new.kind,
            label: new.label.clone(),
            set_by: request.set_by.clone(),
            set_on: self.device.clone(),
            ring_on,
            duration_ms: new.duration_ms,
            minute_of_day: new.minute_of_day,
            due_date: kept_date(new, next_due_at, cal),
            repeat_days: new.repeat_days.clone(),
            state: TimerState::Running,
            next_due_at: Some(next_due_at),
            remaining_ms: None,
            finished_by_device_ring: false,
            switched_on: true,
            created_at: now,
            finished_at: None,
            last_rang_date: None,
        };
        let set = timer_set_payload(&draft);
        // The server reads the payload the same way, so the device holds what it
        // will accept.
        let timer = timer_from_set(&set, now, cal).map_err(refuse)?;
        let log = timer.log();
        let timer_after = DeviceTimer::from_timer(timer, set.started_at, Version(0));
        Ok(LocalEdit {
            change: set_timer_change(change, log, &set),
            timer_after,
        })
    }

    /// Work out pausing a running timer, and write nothing.
    pub fn plan_local_pause(
        &self,
        timer_id: &TimerId,
        now: Timestamp,
        change: ChangeId,
    ) -> Result<LocalEdit, PortError> {
        let (timer_after, timer) = self.edited(timer_id, |timer| timer.pause(None, now))?;
        let mut paused = timer_paused_payload(&timer)
            .ok_or_else(|| PortError::refused("that timer is not paused"))?;
        paused.made_on = Some(self.made_on(now));
        Ok(LocalEdit {
            change: pause_timer_change(change, timer.log(), timer_after.version, &paused),
            timer_after,
        })
    }

    /// Work out resuming a paused timer, and write nothing.
    pub fn plan_local_resume(
        &self,
        timer_id: &TimerId,
        now: Timestamp,
        change: ChangeId,
    ) -> Result<LocalEdit, PortError> {
        let (timer_after, timer) = self.edited(timer_id, |timer| timer.resume(None, now))?;
        let mut resumed = timer_resumed_payload(&timer)
            .ok_or_else(|| PortError::refused("that timer is not running"))?;
        resumed.made_on = Some(self.made_on(now));
        Ok(LocalEdit {
            change: resume_timer_change(change, timer.log(), timer_after.version, &resumed),
            timer_after,
        })
    }

    /// Work out giving a timer `added_ms` more time, and write nothing. A
    /// running timer is due that much later, a paused one has that much more
    /// left, and a finished one that nobody stopped runs again for that long.
    pub fn plan_local_extend(
        &self,
        timer_id: &TimerId,
        added_ms: u64,
        now: Timestamp,
        change: ChangeId,
    ) -> Result<LocalEdit, PortError> {
        let later = |from: Timestamp| {
            i64::try_from(added_ms)
                .ok()
                .and_then(|ms| from.0.checked_add(ms))
                .map(Timestamp)
                .ok_or_else(|| TimerError::Invalid("that time is too far away".into()))
        };
        let (timer_after, timer) = self.edited(timer_id, |timer| match timer.state {
            TimerState::Paused => {
                let left = timer.remaining_ms.unwrap_or(0).saturating_add(added_ms);
                timer.extend(None, Some(left), now)
            }
            TimerState::Running => {
                let due = later(timer.next_due_at.unwrap_or(now))?;
                timer.extend(Some(due), None, now)
            }
            TimerState::Ringing | TimerState::Done => timer.extend(Some(later(now)?), None, now),
        })?;
        let mut extended = timer_extended_payload(&timer, added_ms);
        extended.made_on = Some(self.made_on(now));
        Ok(LocalEdit {
            change: extend_timer_change(change, timer.log(), timer_after.version, &extended),
            timer_after,
        })
    }

    /// Work out starting a timer again at its full length, and write nothing.
    pub fn plan_local_restart(
        &self,
        timer_id: &TimerId,
        now: Timestamp,
        change: ChangeId,
    ) -> Result<LocalEdit, PortError> {
        let (timer_after, timer) = self.edited(timer_id, |timer| timer.restart(None, now))?;
        let mut restarted = timer_restarted_payload(&timer)
            .ok_or_else(|| PortError::refused("that timer is not running"))?;
        restarted.made_on = Some(self.made_on(now));
        Ok(LocalEdit {
            change: restart_timer_change(change, timer.log(), timer_after.version, &restarted),
            timer_after,
        })
    }

    /// Work out editing a timer by hand, and write nothing. The due time and the
    /// time left are worked out here and carried in the change.
    pub fn plan_local_change(
        &self,
        timer_id: &TimerId,
        edit: &TimerEdit,
        now: Timestamp,
        change: ChangeId,
        cal: &dyn LocalCalendar,
    ) -> Result<LocalEdit, PortError> {
        // An alarm that is over and gets a new day or time is switched on by it:
        // the change says so, for the devices that follow.
        let mut edit = edit.clone();
        let before = self.held(timer_id)?.to_timer();
        if before.kind == TimerKind::Alarm && before.is_set_again(&edit) {
            edit.switched_on = Some(true);
        }
        let (timer_after, timer) =
            self.edited(timer_id, |timer| timer.edit(&edit, None, None, now, cal))?;
        let mut changed = timer_changed_payload(&timer, &edit);
        changed.made_on = Some(self.made_on(now));
        Ok(LocalEdit {
            change: change_timer_change(change, timer.log(), timer_after.version, &changed),
            timer_after,
        })
    }

    /// Work out cancelling a timer, and write nothing. The caller removes the
    /// timer from the device's copy and queues the change.
    pub fn plan_local_cancel(
        &self,
        timer_id: &TimerId,
        change: ChangeId,
    ) -> Result<LocalCancel, PortError> {
        let timer = self.held(timer_id)?;
        Ok(LocalCancel {
            change: cancel_timer_change(change, timer.to_timer().log(), timer_id, timer.version),
            timer_id: timer_id.clone(),
        })
    }

    /// This device and `now`, as a change carries them.
    fn made_on(&self, now: Timestamp) -> TimerMadeOn {
        TimerMadeOn {
            device: self.device.clone(),
            at: now,
        }
    }

    /// A timer this device holds, or `NotFound`.
    fn held(&self, timer_id: &TimerId) -> Result<DeviceTimer, PortError> {
        self.find(timer_id)?
            .ok_or_else(|| PortError::not_found("that timer is not on this device"))
    }

    /// The timer as it is after `edit`, for the device's row and for the
    /// payload. A refusal of the rules leaves nothing changed.
    fn edited(
        &self,
        timer_id: &TimerId,
        edit: impl FnOnce(&mut Timer) -> Result<(), TimerError>,
    ) -> Result<(DeviceTimer, Timer), PortError> {
        let mut held = self.held(timer_id)?;
        let mut timer = held.to_timer();
        edit(&mut timer).map_err(|error| PortError::refused(error.to_string()))?;
        held.take_edit(timer.clone());
        Ok((held, timer))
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
        self.plan_later_ring(timer_id, expected_due_at, expected_due_at, now, change, cal)
    }

    /// [`Self::plan_local_ring`] for the occurrence due at `due_at`, of a timer
    /// that still waits for the one at `expected_due_at`. That one, and those in
    /// between, were missed and are over.
    pub fn plan_later_ring(
        &self,
        timer_id: &TimerId,
        expected_due_at: Timestamp,
        due_at: Timestamp,
        now: Timestamp,
        change: ChangeId,
        cal: &dyn LocalCalendar,
    ) -> Result<LocalRing, PortError> {
        let mut timer = self
            .find(timer_id)?
            .ok_or_else(|| PortError::not_found("that timer is not on this device"))?;
        if timer.timer_kind == TimerKind::Reminder {
            return Err(PortError::refused("a reminder is not rung by a device"));
        }
        if timer.timer_state == TimerState::Paused {
            return Err(PortError::refused("a paused timer does not ring"));
        }
        if timer.next_due_at != Some(expected_due_at) {
            return Err(PortError::refused(
                "that occurrence is not the one the timer waits for",
            ));
        }
        timer.next_due_at = Some(due_at);
        timer.mark_rung(due_at, now, cal);
        timer.ringing = Some(DeviceRing {
            due_at,
            rang_at: now,
            snoozed_at: None,
        });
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
    /// waiting for a new due time. `stopped_at` is when the person pressed Stop.
    pub fn plan_local_stop(
        &self,
        timer_id: &TimerId,
        due_at: Timestamp,
        stopped_at: Timestamp,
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
        // A stopped timer is no longer one nobody stopped, and it does not
        // ring again.
        timer.finished_by_device_ring = false;
        timer.snoozed = None;
        timer.ringing = None;
        let stopped = TimerStopped {
            timer_id: heem_protocol::ids::TimerId(timer_id.0.clone()),
            due_at,
            next_due_at: None,
            stopped_by_person: true,
            stopped_at: Some(stopped_at),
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
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<(), PortError> {
        let Some(mut timer) = self.find(&TimerId(timer_id.to_string()))? else {
            return Ok(());
        };
        timer.mark_rung(due_at, now, cal);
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
    use heem_protocol::timers::{TIMER_SNOOZED_ON_DEVICE, TimerKind as WireKind};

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
            due_date: None,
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
            in_place_of: None,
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
            stopped_by_person: false,
            stopped_at: None,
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
            made_on: None,
        };
        let paused = TimerPaused {
            timer_id: id(),
            remaining_ms: 50_000,
            made_on: None,
        };
        let stopped = TimerStopped {
            timer_id: id(),
            due_at: Timestamp(60_000),
            next_due_at: None,
            stopped_by_person: false,
            stopped_at: None,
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
            in_place_of: None,
        };
        let changed = TimerChanged {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            label: None,
            duration_ms: None,
            minute_of_day: None,
            due_date: None,
            repeat_days: Some(Vec::new()),
            ring_on: None,
            // The alarm still rings, so the server holds no next occurrence.
            next_due_at: None,
            remaining_ms: None,
            switched_on: None,
            made_on: None,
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
            due_date: None,
            repeat_days: None,
            ring_on: None,
            next_due_at: Some(first),
            remaining_ms: None,
            switched_on: None,
            made_on: None,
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
            due_date: None,
            repeat_days: None,
            ring_on: None,
            next_due_at: Some(Timestamp(120_000)),
            remaining_ms: None,
            switched_on: None,
            made_on: None,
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
    fn a_snoozed_timer_rings_again_once_and_a_stop_still_works() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        timers
            .rang_locally(
                &id,
                Timestamp(60_000),
                Timestamp(60_010),
                ChangeId("c1".into()),
                &CAL,
            )
            .unwrap();
        let snooze = timers
            .plan_local_snooze(
                &id,
                Timestamp(60_000),
                Timestamp(61_000),
                ChangeId("s1".into()),
            )
            .unwrap();
        assert_eq!(snooze.change.kind, TIMER_SNOOZED_ON_DEVICE);
        assert_eq!(snooze.change.based_on, None);
        store.save_timer(&snooze.timer_after).unwrap();

        let back = Timestamp(61_000 + SNOOZE_MS);
        assert!(timers.due(Timestamp(back.0 - 1)).unwrap().is_empty());
        assert_eq!(timers.due(back).unwrap().len(), 1);

        let again = timers.plan_snooze_return(&id, back).unwrap();
        store.save_timer(&again).unwrap();
        assert!(timers.due(Timestamp(back.0 + 60_000)).unwrap().is_empty());
        assert!(timers.plan_snooze_return(&id, back).is_err());

        // The occurrence is still the one this device rang, so Stop works.
        let stop = timers
            .plan_local_stop(&id, Timestamp(60_000), back, ChangeId("x1".into()))
            .unwrap()
            .unwrap();
        assert_eq!(stop.timer_after.timer_state, TimerState::Done);
        assert_eq!(stop.timer_after.snoozed, None);
    }

    #[test]
    fn a_repeating_alarm_is_ringing_until_snoozed_rings_again_and_is_stopped() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        let due = Timestamp(DAY_MS + EIGHT_MS);
        timers
            .apply(&daily_alarm_event(), Timestamp(0), &CAL)
            .unwrap();
        let held = || store.load_timers().unwrap().remove(0);
        assert_eq!(held().ringing, None);

        timers
            .rang_locally(&id, due, Timestamp(due.0 + 10), ChangeId("c1".into()), &CAL)
            .unwrap();
        // The repeat has moved on, and the occurrence that rang is the one ringing.
        assert_ne!(held().next_due_at, Some(due));
        assert_eq!(held().ringing.map(|ring| ring.due_at), Some(due));

        let snooze = timers
            .plan_local_snooze(&id, due, Timestamp(due.0 + 1_000), ChangeId("s1".into()))
            .unwrap();
        store.save_timer(&snooze.timer_after).unwrap();
        assert_eq!(held().ringing, None);
        assert!(held().snoozed.is_some());

        let back = Timestamp(due.0 + 1_000 + SNOOZE_MS);
        store
            .save_timer(&timers.plan_snooze_return(&id, back).unwrap())
            .unwrap();
        assert_eq!(held().ringing.map(|ring| ring.due_at), Some(due));
        assert_eq!(held().snoozed, None);

        let stop = timers
            .plan_local_stop(&id, due, back, ChangeId("x1".into()))
            .unwrap()
            .unwrap();
        store.save_timer(&stop.timer_after).unwrap();
        assert_eq!(held().ringing, None);
    }

    #[test]
    fn the_servers_events_after_the_devices_report_leave_the_ring_ringing() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        let due = Timestamp(60_000);
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        timers
            .rang_locally(&id, due, Timestamp(60_010), ChangeId("c1".into()), &CAL)
            .unwrap();

        let event = |seq: u64, kind: &str, data: serde_json::Value| LogEvent {
            seq: Seq(seq),
            kind: kind.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: Timestamp(70_000),
            data,
        };
        let wire_id = heem_protocol::ids::TimerId("a".into());
        let rang = TimerRangOnDevice {
            timer_id: wire_id.clone(),
            due_at: due,
            device: device(),
            rang_at: Timestamp(60_010),
        };
        let stopped = TimerStopped {
            timer_id: wire_id,
            due_at: due,
            next_due_at: None,
            stopped_by_person: false,
            stopped_at: None,
        };
        for event in [
            event(2, TIMER_RANG_ON_DEVICE, serde_json::to_value(rang).unwrap()),
            event(3, TIMER_STOPPED, serde_json::to_value(stopped).unwrap()),
        ] {
            timers.apply(&event, Timestamp(70_000), &CAL).unwrap();
        }
        let held = store.load_timers().unwrap().remove(0);
        assert_eq!(held.ringing.map(|ring| ring.due_at), Some(due));
        assert!(held.finished_by_device_ring);

        // A person's stop of that occurrence, from another device, ends the ring.
        let person_stop = TimerStopped {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            due_at: due,
            next_due_at: None,
            stopped_by_person: true,
            stopped_at: Some(Timestamp(70_500)),
        };
        timers
            .apply(
                &event(4, TIMER_STOPPED, serde_json::to_value(person_stop).unwrap()),
                Timestamp(71_000),
                &CAL,
            )
            .unwrap();
        let held = store.load_timers().unwrap().remove(0);
        assert_eq!(held.ringing, None);
        assert!(!held.finished_by_device_ring);
    }

    #[test]
    fn only_a_persons_stop_from_after_the_snooze_ends_the_snooze() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        let due = Timestamp(60_000);
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        timers
            .rang_locally(&id, due, Timestamp(60_010), ChangeId("c1".into()), &CAL)
            .unwrap();
        let snooze = timers
            .plan_local_snooze(&id, due, Timestamp(70_000), ChangeId("s1".into()))
            .unwrap();
        store.save_timer(&snooze.timer_after).unwrap();
        let held = || store.load_timers().unwrap().remove(0);
        let stop = |seq, stopped_at: Option<i64>| {
            let stopped = TimerStopped {
                timer_id: heem_protocol::ids::TimerId("a".into()),
                due_at: due,
                next_due_at: None,
                stopped_by_person: stopped_at.is_some(),
                stopped_at: stopped_at.map(Timestamp),
            };
            let event = LogEvent {
                seq: Seq(seq),
                kind: TIMER_STOPPED.into(),
                record_key: Some("timer:a".into()),
                by: None,
                at: Timestamp(80_000),
                data: serde_json::to_value(stopped).unwrap(),
            };
            timers.apply(&event, Timestamp(80_000), &CAL).unwrap();
        };
        // The server's own, after the report of the ring, before the snooze
        // reached it. Then one pressed on another phone before the snooze.
        for (seq, stopped_at) in [(2, None), (3, Some(65_000))] {
            stop(seq, stopped_at);
            assert!(held().snoozed.is_some(), "event {seq}");
        }
        // It rings again, and that old stop comes once more.
        let back = Timestamp(70_000 + SNOOZE_MS);
        assert_eq!(timers.due(back).unwrap().len(), 1);
        store
            .save_timer(&timers.plan_snooze_return(&id, back).unwrap())
            .unwrap();
        stop(4, Some(65_000));
        assert!(held().ringing.is_some());

        store.save_timer(&snooze.timer_after).unwrap();
        stop(5, Some(75_000));
        assert_eq!(held().snoozed, None);
    }

    #[test]
    fn the_echo_of_an_offline_enable_keeps_the_ring_of_that_occurrence() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        let mut event = daily_alarm_event();
        let mut set: TimerSet = serde_json::from_value(event.data).unwrap();
        set.repeat_days = Vec::new();
        event.data = serde_json::to_value(set).unwrap();
        timers.apply(&event, Timestamp(0), &CAL).unwrap();
        // Offline: switch off, switch on, and let the one-shot ring.
        let off = TimerEdit {
            switched_on: Some(false),
            ..TimerEdit::default()
        };
        let off_edit = timers
            .plan_local_change(&id, &off, Timestamp(0), ChangeId("off".into()), &CAL)
            .unwrap();
        store.save_timer(&off_edit.timer_after).unwrap();
        let on = TimerEdit {
            switched_on: Some(true),
            ..TimerEdit::default()
        };
        let edit = timers
            .plan_local_change(&id, &on, Timestamp(1), ChangeId("on".into()), &CAL)
            .unwrap();
        store.save_timer(&edit.timer_after).unwrap();
        let due = edit.timer_after.next_due_at.unwrap();
        let ring = timers
            .plan_local_ring(&id, due, due, ChangeId("g".into()), &CAL)
            .unwrap();
        store.save_timer(&ring.timer_after).unwrap();

        // The server echoes the off and the on, in order: both are older than
        // the ring, so the live ring stays.
        for (seq, change) in [(2, off_edit.change), (3, edit.change)] {
            let echo = LogEvent {
                seq: Seq(seq),
                kind: change.kind,
                record_key: change.record_key,
                by: None,
                at: Timestamp(0),
                data: change.data,
            };
            timers.apply(&echo, Timestamp(due.0 + 1), &CAL).unwrap();
        }
        let held = store.load_timers().unwrap().remove(0);
        assert_eq!(held.ringing.map(|ring| ring.due_at), Some(due));
        assert_eq!(held.timer_state, TimerState::Done);
        assert_eq!(held.version, Version(3));

        // Another device's switch-off ends the ring: it carries no made-on of
        // this device. Switching the rung one-shot off leaves no stop to offer.
        let off = TimerChanged {
            timer_id: heem_protocol::ids::TimerId("a".into()),
            label: None,
            duration_ms: None,
            minute_of_day: None,
            due_date: None,
            repeat_days: None,
            ring_on: None,
            next_due_at: None,
            remaining_ms: None,
            switched_on: Some(false),
            made_on: None,
        };
        let echo = LogEvent {
            seq: Seq(4),
            kind: TIMER_CHANGED.into(),
            record_key: Some("timer:a".into()),
            by: None,
            at: due,
            data: serde_json::to_value(off).unwrap(),
        };
        timers.apply(&echo, Timestamp(due.0 + 2), &CAL).unwrap();
        let held = store.load_timers().unwrap().remove(0);
        assert!(!held.finished_by_device_ring);
        assert_eq!(held.ringing, None);
    }

    #[test]
    fn a_mixed_chain_of_own_echoes_settles_to_the_local_state() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        timers
            .apply(&daily_alarm_event(), Timestamp(0), &CAL)
            .unwrap();
        let due = Timestamp(DAY_MS + EIGHT_MS);
        // Offline: ring, snooze it, switch off and on, then ring and switch off
        // after that ring.
        let mut changes = Vec::new();
        let ring = timers
            .plan_local_ring(&id, due, due, ChangeId("g".into()), &CAL)
            .unwrap();
        store.save_timer(&ring.timer_after).unwrap();
        changes.push(ring.change);
        let snooze = timers
            .plan_local_snooze(&id, due, Timestamp(due.0 + 1_000), ChangeId("s".into()))
            .unwrap();
        store.save_timer(&snooze.timer_after).unwrap();
        changes.push(snooze.change);
        let switch = |on: bool, at: i64, name: &str| {
            let edit = TimerEdit {
                switched_on: Some(on),
                ..TimerEdit::default()
            };
            timers
                .plan_local_change(&id, &edit, Timestamp(at), ChangeId(name.into()), &CAL)
                .unwrap()
        };
        let off = switch(false, due.0 + 2_000, "off");
        store.save_timer(&off.timer_after).unwrap();
        changes.push(off.change);
        let on = switch(true, due.0 + 3_000, "on");
        store.save_timer(&on.timer_after).unwrap();
        changes.push(on.change);
        let local = store.load_timers().unwrap().remove(0);

        for (seq, change) in changes.into_iter().enumerate() {
            let echo = LogEvent {
                seq: Seq(seq as u64 + 2),
                kind: change.kind,
                record_key: change.record_key,
                by: None,
                at: Timestamp(0),
                data: change.data,
            };
            timers.apply(&echo, Timestamp(due.0 + 4_000), &CAL).unwrap();
        }
        let after = store.load_timers().unwrap().remove(0);
        assert_eq!(after.snoozed, local.snoozed);
        assert_eq!(after.ringing, local.ringing);
        assert_eq!(after.next_due_at, local.next_due_at);
        assert_eq!(after.timer_state, local.timer_state);
        assert_eq!(after.switched_on, local.switched_on);
    }

    #[test]
    fn an_own_switch_off_made_after_the_ring_ends_it_as_another_devices_does() {
        for (name, made_on) in [
            (
                "own",
                Some(TimerMadeOn {
                    device: device(),
                    at: Timestamp(DAY_MS + EIGHT_MS + 5_000),
                }),
            ),
            (
                "other",
                Some(TimerMadeOn {
                    device: DeviceId("d2".into()),
                    at: Timestamp(0),
                }),
            ),
        ] {
            let store = Arc::new(MemoryDeviceTimerStore::new());
            let timers = DeviceTimers::new(store.clone(), device());
            let id = TimerId("a".into());
            timers
                .apply(&daily_alarm_event(), Timestamp(0), &CAL)
                .unwrap();
            let due = Timestamp(DAY_MS + EIGHT_MS);
            let ring = timers
                .plan_local_ring(&id, due, due, ChangeId("g".into()), &CAL)
                .unwrap();
            store.save_timer(&ring.timer_after).unwrap();
            assert!(store.load_timers().unwrap()[0].ringing.is_some());

            let off = TimerChanged {
                timer_id: heem_protocol::ids::TimerId("a".into()),
                label: None,
                duration_ms: None,
                minute_of_day: None,
                due_date: None,
                repeat_days: None,
                ring_on: None,
                next_due_at: None,
                remaining_ms: None,
                switched_on: Some(false),
                made_on,
            };
            let echo = LogEvent {
                seq: Seq(2),
                kind: TIMER_CHANGED.into(),
                record_key: Some("timer:a".into()),
                by: None,
                at: due,
                data: serde_json::to_value(off).unwrap(),
            };
            timers.apply(&echo, Timestamp(due.0 + 6_000), &CAL).unwrap();
            let held = store.load_timers().unwrap().remove(0);
            assert_eq!(held.ringing, None, "{name}");
            assert!(!held.switched_on, "{name}");
        }
    }

    #[test]
    fn an_alarm_switched_off_does_not_ring_on_the_device() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        timers
            .apply(&daily_alarm_event(), Timestamp(0), &CAL)
            .unwrap();
        let due = Timestamp(DAY_MS + EIGHT_MS);
        assert_eq!(timers.due(due).unwrap().len(), 1);
        let off = TimerEdit {
            switched_on: Some(false),
            ..TimerEdit::default()
        };
        let edit = timers
            .plan_local_change(&id, &off, Timestamp(0), ChangeId("off".into()), &CAL)
            .unwrap();
        store.save_timer(&edit.timer_after).unwrap();
        assert_eq!(edit.timer_after.next_due_at, None);
        assert!(timers.due(due).unwrap().is_empty());

        let on = TimerEdit {
            switched_on: Some(true),
            ..TimerEdit::default()
        };
        let edit = timers
            .plan_local_change(&id, &on, Timestamp(0), ChangeId("on".into()), &CAL)
            .unwrap();
        store.save_timer(&edit.timer_after).unwrap();
        assert_eq!(timers.due(due).unwrap().len(), 1);
    }

    #[test]
    fn the_echo_of_an_earlier_pause_and_resume_keeps_a_later_snooze() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        // Offline: pause, resume, let it ring, snooze it.
        let pause = timers
            .plan_local_pause(&id, Timestamp(10_000), ChangeId("p".into()))
            .unwrap();
        store.save_timer(&pause.timer_after).unwrap();
        let resume = timers
            .plan_local_resume(&id, Timestamp(20_000), ChangeId("r".into()))
            .unwrap();
        store.save_timer(&resume.timer_after).unwrap();
        let ring = timers
            .plan_local_ring(
                &id,
                Timestamp(70_000),
                Timestamp(70_010),
                ChangeId("g".into()),
                &CAL,
            )
            .unwrap();
        store.save_timer(&ring.timer_after).unwrap();
        let snooze = timers
            .plan_local_snooze(
                &id,
                Timestamp(70_000),
                Timestamp(71_000),
                ChangeId("s".into()),
            )
            .unwrap();
        store.save_timer(&snooze.timer_after).unwrap();
        let held = store.load_timers().unwrap();

        // The server echoes the four changes back, in order.
        for (seq, change) in [
            (2, pause.change),
            (3, resume.change),
            (4, ring.change),
            (5, snooze.change),
        ] {
            let echo = LogEvent {
                seq: Seq(seq),
                kind: change.kind,
                record_key: change.record_key,
                by: None,
                at: Timestamp(0),
                data: change.data,
            };
            timers.apply(&echo, Timestamp(72_000), &CAL).unwrap();
        }
        let after = store.load_timers().unwrap();
        assert_eq!(after[0].snoozed, held[0].snoozed);
        assert!(after[0].snoozed.is_some());
        let back = Timestamp(71_000 + SNOOZE_MS);
        assert_eq!(timers.due(back).unwrap().len(), 1);
    }

    #[test]
    fn the_echo_of_an_offline_pause_and_resume_keeps_the_ring_that_is_active() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        // Offline: pause, resume, let it ring, and do not stop it.
        let pause = timers
            .plan_local_pause(&id, Timestamp(10_000), ChangeId("p".into()))
            .unwrap();
        store.save_timer(&pause.timer_after).unwrap();
        let resume = timers
            .plan_local_resume(&id, Timestamp(20_000), ChangeId("r".into()))
            .unwrap();
        store.save_timer(&resume.timer_after).unwrap();
        let ring = timers
            .plan_local_ring(
                &id,
                Timestamp(70_000),
                Timestamp(70_010),
                ChangeId("g".into()),
                &CAL,
            )
            .unwrap();
        store.save_timer(&ring.timer_after).unwrap();
        let held = store.load_timers().unwrap();
        assert!(held[0].ringing.is_some());

        // Back online: the server echoes the three changes, in order.
        for (seq, change) in [(2, pause.change), (3, resume.change), (4, ring.change)] {
            let echo = LogEvent {
                seq: Seq(seq),
                kind: change.kind,
                record_key: change.record_key,
                by: None,
                at: Timestamp(0),
                data: change.data,
            };
            timers.apply(&echo, Timestamp(72_000), &CAL).unwrap();
        }
        let after = store.load_timers().unwrap();
        assert_eq!(after[0].ringing, held[0].ringing);
    }

    #[test]
    fn a_daily_alarm_set_for_a_later_day_starts_then_and_rings_once_after_days_off() {
        const DAY: i64 = 86_400_000;
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        let date = |text: &str| text.parse().unwrap();
        let every_day = (0..7)
            .map(|day| Weekday::of(CalendarDate::from_days_since_1970(day)))
            .collect();
        let request = |due_date, repeat_days| NewLocalTimer {
            timer_id: id.clone(),
            set_by: None,
            new: NewTimer {
                kind: TimerKind::Alarm,
                label: "holiday".into(),
                duration_ms: None,
                minute_of_day: Some(420),
                due_date: Some(date(due_date)),
                repeat_days,
                ring_on: None,
            },
        };
        let now = CAL.moment_at(date("2026-12-26"), 600);
        let change = || ChangeId("c".into());
        // A day that has passed is refused.
        assert!(
            timers
                .plan_local_set(&request("2026-12-25", Vec::new()), now, change(), &CAL)
                .is_err()
        );
        let set = timers
            .plan_local_set(&request("2027-01-15", every_day), now, change(), &CAL)
            .unwrap();
        let first = CAL.moment_at(date("2027-01-15"), 420);
        assert_eq!(set.timer_after.next_due_at, Some(first));
        assert_eq!(set.timer_after.due_date, Some(date("2027-01-15")));
        assert_eq!(set.change.data["due_date"], "2027-01-15");
        store.save_timer(&set.timer_after).unwrap();

        // The device was off for three days: one ring, then tomorrow's.
        let back = Timestamp(first.0 + 3 * DAY + 1);
        timers
            .rang_locally(&id, first, back, change(), &CAL)
            .unwrap();
        assert!(timers.due(back).unwrap().is_empty());
        assert_eq!(
            store.load_timers().unwrap()[0].next_due_at,
            Some(Timestamp(first.0 + 4 * DAY))
        );
    }

    #[test]
    fn a_timer_set_paused_and_extended_on_the_device_carries_absolute_times() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        let request = NewLocalTimer {
            timer_id: id.clone(),
            set_by: None,
            new: NewTimer {
                kind: TimerKind::Timer,
                label: "eggs".into(),
                duration_ms: Some(60_000),
                minute_of_day: None,
                due_date: None,
                repeat_days: Vec::new(),
                ring_on: None,
            },
        };
        let set = timers
            .plan_local_set(&request, Timestamp(0), ChangeId("c1".into()), &CAL)
            .unwrap();
        assert_eq!(set.change.kind, TIMER_SET);
        assert_eq!(set.change.based_on, None);
        assert_eq!(set.timer_after.next_due_at, Some(Timestamp(60_000)));
        store.save_timer(&set.timer_after).unwrap();

        let pause = timers
            .plan_local_pause(&id, Timestamp(10_000), ChangeId("c2".into()))
            .unwrap();
        assert_eq!(pause.change.kind, TIMER_PAUSED);
        assert_eq!(pause.change.based_on, Some(Version(0)));
        assert_eq!(pause.timer_after.remaining_ms, Some(50_000));
        store.save_timer(&pause.timer_after).unwrap();

        let extend = timers
            .plan_local_extend(&id, 60_000, Timestamp(11_000), ChangeId("c3".into()))
            .unwrap();
        assert_eq!(extend.timer_after.remaining_ms, Some(110_000));
        let data: TimerExtended = serde_json::from_value(extend.change.data).unwrap();
        assert_eq!(data.remaining_ms, Some(110_000));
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
            in_place_of: None,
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

    #[test]
    fn a_ring_in_place_of_this_device_ends_its_snooze_and_no_other_ring_does() {
        let store = Arc::new(MemoryDeviceTimerStore::new());
        let timers = DeviceTimers::new(store.clone(), device());
        let id = TimerId("a".into());
        let due = Timestamp(60_000);
        let change = || ChangeId("c".into());
        timers.apply(&set_event("a"), Timestamp(0), &CAL).unwrap();
        timers.rang_locally(&id, due, due, change(), &CAL).unwrap();
        let snooze = timers.plan_local_snooze(&id, due, due, change()).unwrap();
        store.save_timer(&snooze.timer_after).unwrap();
        let end = due.0 + SNOOZE_MS;

        // When it can sound, it tells the server that it rang again.
        let returned = timers
            .plan_reported_snooze_return(&id, Timestamp(end), change())
            .unwrap();
        assert_eq!(returned.change.kind, TIMER_RANG_AFTER_SNOOZE);
        assert_eq!(returned.change.data["rang_at"], end);
        assert_eq!(returned.timer_after.snoozed, None);

        let snoozed_after = |rang_at: i64, in_place_of: Option<DeviceId>| {
            let rang = TimerRang {
                timer_id: heem_protocol::ids::TimerId("a".into()),
                due_at: due,
                notification_id: heem_protocol::notifications::NotificationId("n1".into()),
                rang_at: Timestamp(rang_at),
                next_due_at: None,
                in_place_of,
            };
            let event = LogEvent {
                seq: Seq(2),
                kind: TIMER_RANG.into(),
                record_key: Some("timer:a".into()),
                by: None,
                at: Timestamp(rang_at),
                data: serde_json::to_value(rang).unwrap(),
            };
            timers.apply(&event, Timestamp(rang_at), &CAL).unwrap();
            store.load_timers().unwrap()[0].snoozed.is_some()
        };
        // The first ring, from before the snooze ended, and any ring of the
        // server on a phone, tablet or desktop.
        assert!(snoozed_after(end - 1, Some(device())));
        assert!(snoozed_after(end + 10_000, None));
        assert!(!snoozed_after(end + 10_000, Some(device())));
        assert!(timers.due(Timestamp(end + 20_000)).unwrap().is_empty());
    }
}
