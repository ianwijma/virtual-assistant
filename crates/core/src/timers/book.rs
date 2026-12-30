//! The timers that are set, and what happens to them. No input or output.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::NotificationId;

use crate::notifications::schedule::LocalCalendar;
use crate::ports::permission::Actor;

use super::device::SNOOZE_MS;
use super::model::{
    DeviceRingRecord, DeviceSnoozeRecord, NewTimer, RingRecord, Timer, TimerEdit, TimerId,
    TimerKind, TimerState,
};
use super::records::TimerRecords;
use super::schedule::{first_due, kept_date, next_repeat, repeat_after_ring};

/// How long the server keeps a finished timer, alarm or reminder, and the
/// settled rings of one that repeats, in milliseconds: 7 days.
pub const FINISHED_KEPT_MS: i64 = 7 * 86_400_000;

/// Why a request about a timer was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimerError {
    /// There is no such timer.
    NotFound,
    /// The request does not make sense. The text says why.
    Invalid(String),
}

impl std::fmt::Display for TimerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TimerError::NotFound => f.write_str("no such timer"),
            TimerError::Invalid(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for TimerError {}

/// Whether `person` may see and cancel the timer.
fn can_see(timer: &Timer, person: Option<&PersonId>) -> bool {
    match (timer.kind, &timer.set_by) {
        (TimerKind::Reminder, Some(owner)) => person == Some(owner),
        _ => true,
    }
}

/// Makes a fresh id. Shared by the copies of a book.
type IdSource = Arc<Mutex<Box<dyn FnMut() -> String + Send>>>;

/// Every timer, alarm and reminder. The server feeds it what happens and saves it.
///
/// A clone is a draft: change it, and keep it only when the change was saved.
#[derive(Clone)]
pub struct TimerBook {
    next_id: IdSource,
    timers: Vec<Timer>,
    rings: Vec<RingRecord>,
    device_rings: Vec<DeviceRingRecord>,
    device_snoozes: Vec<DeviceSnoozeRecord>,
    connected: HashSet<DeviceId>,
}

/// What the book did when a device reported that it rang an occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceRang {
    /// The notifications the server sent for that occurrence. They are settled now.
    pub notifications: Vec<NotificationId>,
    /// The server had rung the occurrence, and its timer or alarm stopped with the device's ring.
    pub stopped: bool,
}

/// What the book did when a ring notification was acknowledged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Acknowledged {
    /// The timer the notification rang for.
    pub timer_id: TimerId,
    /// The occurrence that was stopped.
    pub due_at: Timestamp,
    /// The ring of a timer or alarm, which a `timer.stopped` event records. A reminder's does not.
    pub stops: bool,
}

/// What [`TimerBook::forget_finished`] took out of the book.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Forgotten {
    /// The finished timers that were removed.
    pub timers: Vec<Timer>,
    /// How many settled rings of the timers that stay were removed.
    pub rings: usize,
}

/// Move a timer past the occurrence due at `due_at`, which was settled without
/// the server ringing it: done, or waiting for its next repeat after `now`.
fn move_on(timer: &mut Timer, due_at: Timestamp, now: Timestamp, cal: &dyn LocalCalendar) {
    // A device rang it, or somebody stopped it: that day is dealt with.
    timer.last_rang_date = Some(cal.local_date(due_at));
    match (timer.repeat_days.is_empty(), timer.minute_of_day) {
        (false, Some(minute)) => {
            timer.state = TimerState::Running;
            timer.next_due_at = Some(repeat_after_ring(
                minute,
                &timer.repeat_days,
                due_at,
                now,
                cal,
            ));
        }
        _ => {
            timer.state = TimerState::Done;
            timer.next_due_at = None;
        }
    }
}

impl TimerBook {
    /// An empty book.
    pub fn new(next_id: Box<dyn FnMut() -> String + Send>) -> Self {
        Self::restore(next_id, TimerRecords::default())
    }

    /// A book with what was saved.
    pub fn restore(next_id: Box<dyn FnMut() -> String + Send>, records: TimerRecords) -> Self {
        Self {
            next_id: Arc::new(Mutex::new(next_id)),
            timers: records.timers,
            rings: records.rings,
            device_rings: records.device_rings,
            device_snoozes: records.device_snoozes,
            connected: HashSet::new(),
        }
    }

    /// Everything, to save.
    pub fn export(&self) -> TimerRecords {
        TimerRecords {
            timers: self.timers.clone(),
            rings: self.rings.clone(),
            device_rings: self.device_rings.clone(),
            device_snoozes: self.device_snoozes.clone(),
        }
    }

    /// The timer with this id, whatever state it is in.
    pub fn get(&self, id: &TimerId) -> Option<&Timer> {
        self.timers.iter().find(|timer| &timer.id == id)
    }

    /// Add a timer a device made, with the id the device gave it. Refused when
    /// the id is taken.
    pub fn add(&mut self, timer: Timer) -> Result<(), TimerError> {
        if self.get(&timer.id).is_some() {
            return Err(TimerError::Invalid("that timer exists".into()));
        }
        self.timers.push(timer);
        Ok(())
    }

    /// Whether the server knows this occurrence of the timer: the server rang
    /// it (a ring record, settled or not, is kept), or it is the one due next
    /// and its time has come.
    pub fn knows_occurrence(&self, id: &TimerId, due_at: Timestamp, now: Timestamp) -> bool {
        self.rings_of(id, due_at).next().is_some()
            || (due_at <= now
                && self
                    .get(id)
                    .is_some_and(|timer| timer.next_due_at == Some(due_at)))
    }

    /// Whether the server takes a device's report that it rang this occurrence:
    /// the server rang it, or it is the one due next, whatever the server's
    /// clock says. The device is the one that rang, so for an alarm that waits
    /// two more are taken:
    ///
    /// - any occurrence of one that repeats. The server may have skipped it while
    ///   the device was away, or have heard of the alarm only after it rang.
    /// - a later one than the server waits for. The device was away when the
    ///   household's time zone changed, and rang at the time it had.
    pub fn knows_reported_occurrence(&self, id: &TimerId, due_at: Timestamp) -> bool {
        self.rings_of(id, due_at).next().is_some()
            || self.get(id).is_some_and(|timer| {
                timer.next_due_at.is_some_and(|next| {
                    next == due_at
                        || (timer.minute_of_day.is_some()
                            && (!timer.repeat_days.is_empty() || due_at > next))
                })
            })
    }

    /// The notifications of the timer's ring records that are not settled yet.
    pub fn open_ring_notifications(&self, id: &TimerId) -> Vec<NotificationId> {
        self.rings
            .iter()
            .filter(|ring| &ring.timer_id == id && ring.settled_at.is_none())
            .map(|ring| ring.notification_id.clone())
            .collect()
    }

    /// The notifications of the rings of one occurrence that are not settled yet.
    pub fn open_occurrence_rings(&self, id: &TimerId, due_at: Timestamp) -> Vec<NotificationId> {
        self.rings_of(id, due_at)
            .filter(|ring| ring.settled_at.is_none())
            .map(|ring| ring.notification_id.clone())
            .collect()
    }

    /// Those of them that rang on a device that `counts`.
    pub fn open_occurrence_rings_on(
        &self,
        id: &TimerId,
        due_at: Timestamp,
        counts: impl Fn(&DeviceId) -> bool,
    ) -> Vec<NotificationId> {
        self.rings_of(id, due_at)
            .filter(|ring| ring.settled_at.is_none() && ring.device.as_ref().is_some_and(&counts))
            .map(|ring| ring.notification_id.clone())
            .collect()
    }

    /// The ring records of one occurrence, settled or not.
    fn rings_of<'a>(
        &'a self,
        id: &'a TimerId,
        due_at: Timestamp,
    ) -> impl Iterator<Item = &'a RingRecord> + 'a {
        self.rings
            .iter()
            .filter(move |ring| &ring.timer_id == id && ring.due_at == due_at)
    }

    /// Whether a ring record carries this notification, settled or not.
    pub fn has_ring(&self, notification: &NotificationId) -> bool {
        self.rings
            .iter()
            .any(|ring| &ring.notification_id == notification)
    }

    /// The other open rings of the occurrence that `notification` rang for.
    /// Empty when it is not a ring of the book.
    pub fn open_sibling_rings(&self, notification: &NotificationId) -> Vec<NotificationId> {
        let Some(ring) = self
            .rings
            .iter()
            .find(|ring| &ring.notification_id == notification)
        else {
            return Vec::new();
        };
        self.rings_of(&ring.timer_id, ring.due_at)
            .filter(|other| &other.notification_id != notification && other.settled_at.is_none())
            .map(|other| other.notification_id.clone())
            .collect()
    }

    /// Mark every open ring record of the occurrence settled at `now`.
    /// Returns their notifications, for the notification service to settle.
    pub fn settle_occurrence(
        &mut self,
        id: &TimerId,
        due_at: Timestamp,
        now: Timestamp,
    ) -> Vec<NotificationId> {
        self.settle_occurrence_but(id, due_at, &[], now)
    }

    /// The same, but for the rings in `kept`.
    pub fn settle_occurrence_but(
        &mut self,
        id: &TimerId,
        due_at: Timestamp,
        kept: &[NotificationId],
        now: Timestamp,
    ) -> Vec<NotificationId> {
        self.rings
            .iter_mut()
            .filter(|ring| {
                &ring.timer_id == id
                    && ring.due_at == due_at
                    && ring.settled_at.is_none()
                    && !kept.contains(&ring.notification_id)
            })
            .map(|ring| {
                ring.settled_at = Some(now);
                ring.notification_id.clone()
            })
            .collect()
    }

    /// Keep ring records without touching their timer: rings of an occurrence
    /// that was settled while they were sent. Nothing is kept when the timer
    /// is gone.
    pub fn keep_rings(&mut self, rings: Vec<RingRecord>) {
        let Some(first) = rings.first() else {
            return;
        };
        if self.get(&first.timer_id).is_some() {
            self.rings.extend(rings);
        }
    }

    /// Whether this device already reported ringing this occurrence.
    pub fn device_ring_known(&self, id: &TimerId, due_at: Timestamp, device: &DeviceId) -> bool {
        self.device_rings
            .iter()
            .any(|ring| &ring.timer_id == id && ring.due_at == due_at && &ring.device == device)
    }

    /// Whether any device reported ringing this occurrence.
    pub fn device_ring_reported(&self, id: &TimerId, due_at: Timestamp) -> bool {
        self.device_rings
            .iter()
            .any(|ring| &ring.timer_id == id && ring.due_at == due_at)
    }

    /// Whether a ring of a later occurrence than `due_at` is still unsettled.
    fn later_ring_waits(&self, id: &TimerId, due_at: Timestamp) -> bool {
        self.rings
            .iter()
            .any(|ring| &ring.timer_id == id && ring.due_at > due_at && ring.settled_at.is_none())
    }

    /// A device rang an occurrence from its own copy. Remembers it, and settles
    /// the occurrence: a timer the server had not rung yet moves on as if it
    /// had (done, or its next time after the occurrence), and a timer or alarm
    /// the server had rung stops, unless a later occurrence rang since. Every
    /// open ring record of the occurrence is marked settled. None when there
    /// is no such timer.
    pub fn device_rang(
        &mut self,
        record: DeviceRingRecord,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Option<DeviceRang> {
        self.device_rang_beside(record, &[], now, cal)
    }

    /// Like [`TimerBook::device_rang`], for an occurrence that a person snoozed
    /// on another device: the rings in `snoozed` stay open, and while there is
    /// one the timer goes on ringing. A report that comes late never takes a
    /// snooze away.
    pub fn device_rang_beside(
        &mut self,
        record: DeviceRingRecord,
        snoozed: &[NotificationId],
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Option<DeviceRang> {
        let snooze_waits = self
            .rings_of(&record.timer_id, record.due_at)
            .any(|ring| ring.settled_at.is_none() && snoozed.contains(&ring.notification_id));
        let later_waits = snooze_waits || self.later_ring_waits(&record.timer_id, record.due_at);
        self.get(&record.timer_id)?;
        let notifications =
            self.settle_occurrence_but(&record.timer_id, record.due_at, snoozed, now);
        let timer = self
            .timers
            .iter_mut()
            .find(|timer| timer.id == record.timer_id)?;
        let mut stopped = false;
        let mut moved_on = false;
        // Also when an alarm rang later than the server waited for: it is that
        // ring, at the time the device had.
        let is_next = timer.next_due_at.is_some_and(|next| {
            next == record.due_at || (timer.minute_of_day.is_some() && next < record.due_at)
        });
        if is_next {
            move_on(timer, record.due_at, now, cal);
            moved_on = true;
            // A new occurrence ends the snooze of an earlier one.
            self.device_snoozes.retain(|snooze| {
                snooze.timer_id != record.timer_id || snooze.due_at >= record.due_at
            });
        } else if !notifications.is_empty()
            && timer.state == TimerState::Ringing
            && timer.kind != TimerKind::Reminder
            && !later_waits
        {
            timer.state = if timer.repeat_days.is_empty() {
                TimerState::Done
            } else {
                TimerState::Running
            };
            stopped = true;
        }
        // Done by this ring, and nobody has stopped it yet.
        if (moved_on || stopped) && timer.state == TimerState::Done {
            timer.finished_by_device_ring = true;
        }
        let known = self.device_rings.iter().any(|ring| {
            ring.timer_id == record.timer_id
                && ring.due_at == record.due_at
                && ring.device == record.device
        });
        if !known {
            self.device_rings.push(record);
        }
        Some(DeviceRang {
            notifications,
            stopped,
        })
    }

    /// A device rang an occurrence again after the snooze it kept. That snooze is
    /// over, and what the server rang for it meanwhile is settled, as for
    /// [`TimerBook::device_rang_beside`].
    pub fn device_rang_after_snooze(
        &mut self,
        record: DeviceRingRecord,
        snoozed: &[NotificationId],
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Option<DeviceRang> {
        // Both times are of the device's clock. A later snooze is not over.
        self.device_snoozes.retain(|snooze| {
            snooze.timer_id != record.timer_id
                || snooze.due_at != record.due_at
                || snooze.device != record.device
                || snooze.snoozed_until > record.rang_at
        });
        self.device_rang_beside(record, snoozed, now, cal)
    }

    /// A device snoozed an occurrence itself, and the server watches the end of
    /// that snooze. A later snooze of the same occurrence replaces it. Nothing is
    /// kept when the timer moved on since: it was paused, restarted or switched
    /// off, or a later occurrence rang.
    pub fn device_snoozed(&mut self, record: DeviceSnoozeRecord) {
        let rang_later =
            |id: &TimerId, due_at: Timestamp| id == &record.timer_id && due_at > record.due_at;
        let current = self.get(&record.timer_id).is_some_and(|timer| {
            timer.switched_on
                && match timer.state {
                    TimerState::Ringing | TimerState::Done => true,
                    TimerState::Running => !timer.repeat_days.is_empty(),
                    TimerState::Paused => false,
                }
        });
        if !current
            || self
                .rings
                .iter()
                .any(|ring| rang_later(&ring.timer_id, ring.due_at))
            || self
                .device_rings
                .iter()
                .any(|ring| rang_later(&ring.timer_id, ring.due_at))
        {
            return;
        }
        self.device_snoozes.retain(|snooze| {
            snooze.timer_id != record.timer_id
                || snooze.device != record.device
                || snooze.due_at > record.due_at
        });
        self.device_snoozes.push(record);
    }

    /// Until when a device keeps this occurrence snoozed. None when the server
    /// watches no snooze of it.
    pub fn device_snoozed_until(&self, id: &TimerId, due_at: Timestamp) -> Option<Timestamp> {
        self.device_snoozes
            .iter()
            .filter(|snooze| &snooze.timer_id == id && snooze.due_at == due_at)
            .map(|snooze| snooze.snoozed_until)
            .max()
    }

    /// The snoozes of devices that have ended, and of which no ring is known yet.
    pub fn ended_device_snoozes(&self, now: Timestamp) -> Vec<DeviceSnoozeRecord> {
        self.device_snoozes
            .iter()
            .filter(|snooze| snooze.snoozed_until <= now)
            .cloned()
            .collect()
    }

    /// A person stopped this occurrence: that ends a device's snooze of it, but not
    /// one made after `stopped_at`. None: it was stopped just now.
    pub fn stop_device_snooze(
        &mut self,
        id: &TimerId,
        due_at: Timestamp,
        stopped_at: Option<Timestamp>,
    ) {
        self.device_snoozes.retain(|snooze| {
            &snooze.timer_id != id
                || snooze.due_at != due_at
                || stopped_at.is_some_and(|at| snooze.snoozed_until.0 - SNOOZE_MS > at.0)
        });
    }

    /// A hand edit was made on `made_on` to a timer that was `before`: end the
    /// snoozes that it ends on the devices that keep them. That is one of when it
    /// rings, and of where. A device ends its snooze too when its own edit leaves
    /// no next time; it keeps it when another device made that edit.
    pub fn end_device_snoozes_after_edit(&mut self, before: &Timer, made_on: &DeviceId) {
        let Some(after) = self.get(&before.id).cloned() else {
            return;
        };
        let moved = after.next_due_at != before.next_due_at;
        let over = !after.switched_on
            || after.state == TimerState::Paused
            || (moved && after.next_due_at.is_some());
        self.device_snoozes.retain(|snooze| {
            snooze.timer_id != after.id
                || !(over
                    || &snooze.device != after.rings_on()
                    || (moved && &snooze.device == made_on))
        });
    }

    /// The server rang the other devices, because a device stayed silent at the
    /// end of the snooze it kept until `snoozed_until`. The timer rings until it is
    /// stopped, and its next occurrence stays as it is. False, with only the ring
    /// records kept, when that snooze is not there any more.
    pub fn rang_after_device_snooze(
        &mut self,
        id: &TimerId,
        due_at: Timestamp,
        snoozed_until: Timestamp,
        rings: Vec<RingRecord>,
    ) -> bool {
        let waited = self.device_snoozed_until(id, due_at) == Some(snoozed_until);
        let Some(timer) = self.timers.iter_mut().find(|timer| &timer.id == id) else {
            return false;
        };
        self.rings.extend(rings);
        if waited {
            timer.state = TimerState::Ringing;
            timer.finished_by_device_ring = false;
            self.device_snoozes
                .retain(|snooze| &snooze.timer_id != id || snooze.due_at != due_at);
        }
        waited
    }

    /// Set a timer, alarm or reminder.
    pub fn set(
        &mut self,
        actor: &Actor,
        new: NewTimer,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<Timer, TimerError> {
        match new.kind {
            TimerKind::Timer => {
                if new.duration_ms.is_none_or(|ms| ms == 0) {
                    return Err(TimerError::Invalid("a timer needs a duration".into()));
                }
            }
            TimerKind::Alarm | TimerKind::Reminder => {
                if new.minute_of_day.is_none_or(|minute| minute >= 1440) {
                    return Err(TimerError::Invalid(
                        "an alarm or reminder needs a time of day".into(),
                    ));
                }
            }
        }
        let next_due_at = first_due(&new, now, cal)?;
        let due_date = kept_date(&new, next_due_at, cal);
        let ring_on = match new.kind {
            TimerKind::Reminder => None,
            _ => Some(new.ring_on.unwrap_or_else(|| actor.device.clone())),
        };
        let timer = Timer {
            id: TimerId((self.next_id.lock().unwrap())()),
            kind: new.kind,
            label: new.label,
            set_by: actor.person.clone(),
            set_on: actor.device.clone(),
            ring_on,
            duration_ms: new.duration_ms.filter(|_| new.kind == TimerKind::Timer),
            minute_of_day: new.minute_of_day.filter(|_| new.kind != TimerKind::Timer),
            due_date,
            repeat_days: if new.kind == TimerKind::Timer {
                Vec::new()
            } else {
                new.repeat_days
            },
            state: TimerState::Running,
            next_due_at: Some(next_due_at),
            remaining_ms: None,
            finished_by_device_ring: false,
            switched_on: true,
            created_at: now,
            finished_at: None,
            last_rang_date: None,
        };
        self.timers.push(timer.clone());
        Ok(timer)
    }

    /// Change one timer with `change`. The ring records that are still open are
    /// settled when the change takes the timer out of ringing. Returns their
    /// notifications, for the notification service to settle.
    fn change_timer(
        &mut self,
        id: &TimerId,
        now: Timestamp,
        change: impl FnOnce(&mut Timer) -> Result<(), TimerError>,
    ) -> Result<Vec<NotificationId>, TimerError> {
        let timer = self
            .timers
            .iter_mut()
            .find(|timer| &timer.id == id)
            .ok_or(TimerError::NotFound)?;
        let before = timer.state;
        change(timer)?;
        // One that is over and is set again leaves its ring behind too, such as
        // the notification of a reminder nobody answered.
        if matches!(before, TimerState::Ringing | TimerState::Done) && timer.state != before {
            let settled = self
                .rings
                .iter_mut()
                .filter(|ring| &ring.timer_id == id && ring.settled_at.is_none())
                .map(|ring| {
                    ring.settled_at = Some(now);
                    ring.notification_id.clone()
                })
                .collect();
            return Ok(settled);
        }
        Ok(Vec::new())
    }

    /// Pause a running timer. See [`Timer::pause`].
    pub fn pause(
        &mut self,
        id: &TimerId,
        remaining: Option<u64>,
        now: Timestamp,
    ) -> Result<(), TimerError> {
        self.change_timer(id, now, |timer| timer.pause(remaining, now))
            .map(|_| ())
    }

    /// Resume a paused timer. See [`Timer::resume`].
    pub fn resume(
        &mut self,
        id: &TimerId,
        due: Option<Timestamp>,
        now: Timestamp,
    ) -> Result<(), TimerError> {
        self.change_timer(id, now, |timer| timer.resume(due, now))
            .map(|_| ())
    }

    /// Give a timer one more minute. See [`Timer::extend`]. Returns the
    /// notifications of the rings it settled when it was ringing.
    pub fn extend(
        &mut self,
        id: &TimerId,
        due: Option<Timestamp>,
        remaining: Option<u64>,
        now: Timestamp,
    ) -> Result<Vec<NotificationId>, TimerError> {
        self.change_timer(id, now, |timer| timer.extend(due, remaining, now))
    }

    /// Restart a timer at its full length. See [`Timer::restart`]. Returns the
    /// notifications of the rings it settled when it was ringing.
    pub fn restart(
        &mut self,
        id: &TimerId,
        due: Option<Timestamp>,
        now: Timestamp,
    ) -> Result<Vec<NotificationId>, TimerError> {
        self.change_timer(id, now, |timer| timer.restart(due, now))
    }

    /// Edit a timer by hand. See [`Timer::edit`]. Switching an alarm off settles
    /// every ring of it that is still open or snoozed: the returned notifications
    /// are those, for the notification service to settle.
    pub fn edit(
        &mut self,
        id: &TimerId,
        edit: &TimerEdit,
        due: Option<Timestamp>,
        remaining: Option<u64>,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<Vec<NotificationId>, TimerError> {
        let mut settled =
            self.change_timer(id, now, |timer| timer.edit(edit, due, remaining, now, cal))?;
        if edit.switched_on == Some(false) {
            for ring in self
                .rings
                .iter_mut()
                .filter(|ring| &ring.timer_id == id && ring.settled_at.is_none())
            {
                ring.settled_at = Some(now);
                settled.push(ring.notification_id.clone());
            }
        }
        Ok(settled)
    }

    /// Every timer that is running or ringing and that `person` may see,
    /// soonest first. Timers and alarms are the household's. A reminder is
    /// private to the person who set it, unless nobody was recognised.
    pub fn list(&self, person: Option<&PersonId>) -> Vec<Timer> {
        let mut timers: Vec<Timer> = self
            .timers
            .iter()
            .filter(|timer| timer.state != TimerState::Done && can_see(timer, person))
            .cloned()
            .collect();
        timers.sort_by(|a, b| {
            // None (not due again) sorts last.
            let key = |t: &Timer| (t.next_due_at.is_none(), t.next_due_at, t.id.clone());
            key(a).cmp(&key(b))
        });
        timers
    }

    /// Remove a timer and its rings.
    pub fn cancel(&mut self, id: &TimerId, person: Option<&PersonId>) -> Result<(), TimerError> {
        let before = self.timers.len();
        self.timers
            .retain(|timer| !(&timer.id == id && can_see(timer, person)));
        if self.timers.len() == before {
            return Err(TimerError::NotFound);
        }
        self.rings.retain(|ring| &ring.timer_id != id);
        self.device_rings.retain(|ring| &ring.timer_id != id);
        self.device_snoozes.retain(|snooze| &snooze.timer_id != id);
        Ok(())
    }

    /// Note when each timer finished: `now` for one that is Done since the last
    /// time, nothing for one that runs again. The server calls it before it
    /// saves.
    pub fn note_finished(&mut self, now: Timestamp) {
        for timer in &mut self.timers {
            timer.finished_at =
                (timer.state == TimerState::Done).then(|| timer.finished_at.unwrap_or(now));
        }
    }

    /// Remove what finished [`FINISHED_KEPT_MS`] ago or longer: the timers, with
    /// their rings, and the settled rings of the timers that stay. A timer with
    /// a ring nobody answered yet, such as a due reminder that still waits or an
    /// alarm a device rang and nobody stopped, is not removed.
    pub fn forget_finished(&mut self, now: Timestamp) -> Forgotten {
        let old = |at: Timestamp| at.0.saturating_add(FINISHED_KEPT_MS) <= now.0;
        let open: HashSet<TimerId> = self
            .rings
            .iter()
            .filter(|ring| ring.settled_at.is_none())
            .map(|ring| ring.timer_id.clone())
            .collect();
        let (gone, kept): (Vec<Timer>, Vec<Timer>) = std::mem::take(&mut self.timers)
            .into_iter()
            .partition(|timer| {
                timer.state == TimerState::Done
                    && timer.finished_at.is_some_and(old)
                    && !timer.finished_by_device_ring
                    && !open.contains(&timer.id)
            });
        self.timers = kept;
        let is_gone = |id: &TimerId| gone.iter().any(|timer| &timer.id == id);
        self.rings.retain(|ring| !is_gone(&ring.timer_id));
        self.device_rings.retain(|ring| !is_gone(&ring.timer_id));
        self.device_snoozes
            .retain(|snooze| !is_gone(&snooze.timer_id));
        // A finished timer that stays keeps its rings: its last device ring says
        // whether somebody stopped it.
        let finished: HashSet<TimerId> = self
            .timers
            .iter()
            .filter(|timer| timer.state == TimerState::Done)
            .map(|timer| timer.id.clone())
            .collect();
        let before = self.rings.len() + self.device_rings.len();
        self.rings
            .retain(|ring| finished.contains(&ring.timer_id) || !ring.settled_at.is_some_and(old));
        self.device_rings
            .retain(|ring| finished.contains(&ring.timer_id) || !old(ring.rang_at));
        Forgotten {
            rings: before - self.rings.len() - self.device_rings.len(),
            timers: gone,
        }
    }

    /// The household's time zone changed: work out again when the alarms and
    /// reminders that wait are due, at the same day and time on the wall. One
    /// that is due already is left alone. One that repeats does not ring again on a day
    /// it rang on already. Returns those that moved.
    pub fn follow_new_zone(&mut self, now: Timestamp, cal: &dyn LocalCalendar) -> Vec<Timer> {
        let mut moved = Vec::new();
        for timer in &mut self.timers {
            let (Some(minute), Some(due)) = (timer.minute_of_day, timer.next_due_at) else {
                continue;
            };
            if due <= now {
                continue;
            }
            let new_due = match (timer.due_date, timer.repeat_days.is_empty()) {
                // Its time may have passed in the new zone: then it rings now.
                (Some(date), true) => cal.moment_at(date, minute),
                // Set before it had a day: it waits for the time of day.
                (None, true) => continue,
                (date, false) => {
                    let start = date.map_or(now, |date| Timestamp(cal.moment_at(date, 0).0 - 1));
                    let next = next_repeat(minute, &timer.repeat_days, now.max(start), cal);
                    // Only the very day it rang on is held back: a missed alarm is
                    // worse than one that rings twice.
                    if timer.last_rang_date == Some(cal.local_date(next)) {
                        next_repeat(minute, &timer.repeat_days, next, cal)
                    } else {
                        next
                    }
                }
            };
            if new_due != due {
                timer.next_due_at = Some(new_due);
                moved.push(timer.clone());
            }
        }
        moved
    }

    /// The timers that are due. Those that fell due while the server was
    /// down are among them, and ring once.
    pub fn due(&self, now: Timestamp) -> Vec<Timer> {
        self.timers
            .iter()
            .filter(|timer| timer.next_due_at.is_some_and(|at| at <= now))
            .cloned()
            .collect()
    }

    /// Record that a timer rang the occurrence due at `due_at`, and work out
    /// what comes next, counting from when it rang: the repeats that were missed
    /// in between are skipped, so an alarm rings once after the server was off.
    ///
    /// The schedule moves only when `due_at` is still the one the timer waits
    /// for; the ring records are kept either way, so each can be settled later.
    /// Records stay until their timer is cancelled, or [`Self::forget_finished`]
    /// removes them.
    /// Returns whether the schedule moved. False too when there is no such timer.
    pub fn rang(
        &mut self,
        id: &TimerId,
        due_at: Timestamp,
        rings: Vec<RingRecord>,
        cal: &dyn LocalCalendar,
    ) -> bool {
        let Some(timer) = self.timers.iter_mut().find(|timer| &timer.id == id) else {
            return false;
        };
        let rang_at = rings.iter().map(|ring| ring.rang_at).max();
        self.rings.extend(rings);
        if timer.next_due_at != Some(due_at) {
            return false;
        }
        timer.last_rang_date = Some(cal.local_date(due_at));
        // A new occurrence ends the snooze of an earlier one.
        self.device_snoozes
            .retain(|snooze| &snooze.timer_id != id || snooze.due_at >= due_at);
        let repeats = !timer.repeat_days.is_empty();
        let is_reminder = timer.kind == TimerKind::Reminder;
        match (repeats, timer.minute_of_day) {
            (true, Some(minute)) => {
                timer.state = if is_reminder {
                    TimerState::Running
                } else {
                    TimerState::Ringing
                };
                timer.next_due_at = Some(repeat_after_ring(
                    minute,
                    &timer.repeat_days,
                    due_at,
                    rang_at.unwrap_or(due_at),
                    cal,
                ));
            }
            _ => {
                timer.state = if is_reminder {
                    TimerState::Done
                } else {
                    TimerState::Ringing
                };
                timer.next_due_at = None;
            }
        }
        true
    }

    /// A ring notification was acknowledged. Marks only that ring record
    /// settled; the other notifications of the occurrence stay open until they
    /// are settled themselves. The timer or alarm stops only when that is its
    /// latest ring. None when the notification is not an open ring of the
    /// book. Anyone may stop a household timer; the caller has already checked
    /// that the notification hub accepted the acknowledge.
    pub fn acknowledged(
        &mut self,
        notification: &NotificationId,
        now: Timestamp,
    ) -> Option<Acknowledged> {
        let ring = self
            .rings
            .iter()
            .find(|ring| &ring.notification_id == notification && ring.settled_at.is_none())?
            .clone();
        let later_waits = self.later_ring_waits(&ring.timer_id, ring.due_at);
        // The first settled ring of the occurrence stops it; later ones were stopped already.
        // One from before a snooze, which the device's report settled, stopped nothing.
        let first_settled = self
            .rings_of(&ring.timer_id, ring.due_at)
            .filter(|other| other.rang_at >= ring.rang_at)
            .all(|other| other.settled_at.is_none());
        for other in &mut self.rings {
            if &other.notification_id == notification {
                other.settled_at = Some(now);
            }
        }
        let timer = self
            .timers
            .iter_mut()
            .find(|timer| timer.id == ring.timer_id)?;
        if timer.kind == TimerKind::Reminder {
            return Some(Acknowledged {
                timer_id: ring.timer_id,
                due_at: ring.due_at,
                stops: false,
            });
        }
        if timer.state == TimerState::Ringing && !later_waits {
            timer.state = if timer.repeat_days.is_empty() {
                TimerState::Done
            } else {
                TimerState::Running
            };
        }
        timer.finished_by_device_ring = false;
        Some(Acknowledged {
            timer_id: ring.timer_id,
            due_at: ring.due_at,
            stops: first_settled,
        })
    }

    /// Someone stopped one occurrence of a timer, alarm or reminder. The
    /// occurrence is one the server rang (it has ring records, settled or
    /// not), or the one that is due now and not rung yet. Its open rings are
    /// settled as an acknowledgment settles them; an occurrence not rung yet
    /// moves on as if it had rung. Returns the notifications of the occurrence
    /// that are to be settled. None when there is no such timer or the server
    /// knows no such occurrence.
    ///
    /// The rings in `snoozed` were snoozed after the stop was pressed: they stay
    /// open, and while there is one the timer goes on ringing.
    pub fn stop_occurrence(
        &mut self,
        id: &TimerId,
        due_at: Timestamp,
        snoozed: &[NotificationId],
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Option<Vec<NotificationId>> {
        let rung = self.rings_of(id, due_at).next().is_some();
        self.get(id)?;
        let notifications = self.settle_occurrence_but(id, due_at, snoozed, now);
        let later_waits =
            self.later_ring_waits(id, due_at) || !self.open_occurrence_rings(id, due_at).is_empty();
        let timer = self.timers.iter_mut().find(|timer| &timer.id == id)?;
        timer.finished_by_device_ring = false;
        if rung {
            if !notifications.is_empty()
                && timer.kind != TimerKind::Reminder
                && timer.state == TimerState::Ringing
                && !later_waits
            {
                timer.state = if timer.repeat_days.is_empty() {
                    TimerState::Done
                } else {
                    TimerState::Running
                };
            }
        } else if timer.next_due_at == Some(due_at) && due_at <= now {
            move_on(timer, due_at, now, cal);
        } else {
            return None;
        }
        Some(notifications)
    }

    /// Someone stopped an occurrence a device had rung and reported: the stop
    /// changes nothing else, but the finished timer is no longer one that nobody
    /// stopped. Only the latest reported occurrence counts. True when the timer
    /// changed.
    pub fn stopped_after_device_ring(&mut self, id: &TimerId, due_at: Timestamp) -> bool {
        let latest = self
            .device_rings
            .iter()
            .filter(|ring| &ring.timer_id == id)
            .map(|ring| ring.due_at)
            .max();
        match self.timers.iter_mut().find(|timer| &timer.id == id) {
            Some(timer) if timer.finished_by_device_ring && latest == Some(due_at) => {
                timer.finished_by_device_ring = false;
                true
            }
            _ => false,
        }
    }

    /// A device connected.
    pub fn device_connected(&mut self, device: &DeviceId) {
        self.connected.insert(device.clone());
    }

    /// A device disconnected.
    pub fn device_disconnected(&mut self, device: &DeviceId) {
        self.connected.remove(device);
    }

    /// The devices that are connected now.
    pub fn connected(&self) -> &HashSet<DeviceId> {
        &self.connected
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::schedule::{FixedOffsetCalendar, Weekday};
    use heem_protocol::ids::PersonId;

    fn book() -> TimerBook {
        let mut n = 0;
        TimerBook::new(Box::new(move || {
            n += 1;
            format!("t{n}")
        }))
    }

    fn actor() -> Actor {
        Actor {
            device: DeviceId("kitchen".into()),
            person: Some(PersonId("ann".into())),
            role: None,
        }
    }

    #[test]
    fn a_timer_rings_once_and_stops_on_acknowledge() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let new = NewTimer {
            kind: TimerKind::Timer,
            label: String::new(),
            duration_ms: Some(60_000),
            minute_of_day: None,
            repeat_days: Vec::new(),
            ring_on: None,
            due_date: None,
        };
        let timer = book.set(&actor(), new, Timestamp(0), &cal).unwrap();
        assert!(book.due(Timestamp(59_999)).is_empty());
        assert_eq!(book.due(Timestamp(60_000)).len(), 1);
        let ring = RingRecord {
            timer_id: timer.id.clone(),
            notification_id: NotificationId("n1".into()),
            device: Some(DeviceId("kitchen".into())),
            due_at: Timestamp(60_000),
            rang_at: Timestamp(60_000),
            settled_at: None,
        };
        assert!(book.rang(&timer.id, Timestamp(60_000), vec![ring], &cal));
        assert!(book.due(Timestamp(120_000)).is_empty());
        // Any device may stop it, not only the one it rang on.
        let stopped = book
            .acknowledged(&NotificationId("n1".into()), Timestamp(61_000))
            .unwrap();
        assert_eq!(stopped.timer_id, timer.id);
        assert_eq!(book.timers[0].state, TimerState::Done);
        assert!(book.list(None).is_empty());
    }

    #[test]
    fn a_repeat_counts_from_its_occurrence_and_keeps_the_rings_of_earlier_ones() {
        const DAY: i64 = 86_400_000;
        const SEVEN: i64 = 7 * 3_600_000;
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let new = NewTimer {
            kind: TimerKind::Alarm,
            label: String::new(),
            duration_ms: None,
            minute_of_day: Some(7 * 60),
            repeat_days: vec![
                crate::notifications::schedule::Weekday::Monday,
                crate::notifications::schedule::Weekday::Tuesday,
                crate::notifications::schedule::Weekday::Wednesday,
                crate::notifications::schedule::Weekday::Thursday,
                crate::notifications::schedule::Weekday::Friday,
                crate::notifications::schedule::Weekday::Saturday,
                crate::notifications::schedule::Weekday::Sunday,
            ],
            ring_on: None,
            due_date: None,
        };
        let timer = book.set(&actor(), new, Timestamp(0), &cal).unwrap();
        let ring = |notification: &str, due_at: i64| RingRecord {
            timer_id: timer.id.clone(),
            notification_id: NotificationId(notification.into()),
            device: None,
            due_at: Timestamp(due_at),
            rang_at: Timestamp(due_at),
            settled_at: None,
        };
        // The first occurrence rings, and the next one is a day on from it.
        let first = SEVEN;
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(first)));
        assert!(book.rang(&timer.id, Timestamp(first), vec![ring("n1", first)], &cal));
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(first + DAY)));
        // The second rings; the first one's record stays.
        assert!(book.rang(
            &timer.id,
            Timestamp(first + DAY),
            vec![ring("n2", first + DAY)],
            &cal
        ));
        // A ring for an occurrence that is no longer the next one leaves the schedule alone.
        assert!(!book.rang(&timer.id, Timestamp(first), vec![], &cal));
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(first + 2 * DAY)));
        // A device reporting the first occurrence settles its notification only.
        let report = DeviceRingRecord {
            timer_id: timer.id.clone(),
            due_at: Timestamp(first),
            device: DeviceId("kitchen".into()),
            rang_at: Timestamp(first),
        };
        let now = Timestamp(first + DAY + 1);
        let outcome = book.device_rang(report, now, &cal).unwrap();
        assert_eq!(outcome.notifications, vec![NotificationId("n1".into())]);
        assert!(!outcome.stopped);
        assert_eq!(book.timers[0].state, TimerState::Ringing);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(first + 2 * DAY)));
        // Both records stay: the first settled, so its occurrence stays known.
        assert_eq!(book.rings.len(), 2);
        assert_eq!(book.rings[0].settled_at, Some(now));
        assert_eq!(book.rings[1].settled_at, None);
        assert!(book.knows_occurrence(&timer.id, Timestamp(first), now));
    }

    #[test]
    fn pause_plus_a_minute_restart_and_edit_follow_the_state_rules() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let new = |kind, minute_of_day, duration_ms| NewTimer {
            kind,
            label: String::new(),
            duration_ms,
            minute_of_day,
            repeat_days: Vec::new(),
            ring_on: None,
            due_date: None,
        };
        let timer = book
            .set(
                &actor(),
                new(TimerKind::Timer, None, Some(60_000)),
                Timestamp(0),
                &cal,
            )
            .unwrap();
        let id = timer.id;

        // Running: pause keeps what is left and no longer falls due.
        book.pause(&id, None, Timestamp(10_000)).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Paused);
        assert_eq!(book.timers[0].remaining_ms, Some(50_000));
        assert_eq!(book.timers[0].next_due_at, None);
        assert!(book.due(Timestamp(1_000_000)).is_empty());
        assert!(book.pause(&id, None, Timestamp(11_000)).is_err());
        // Paused: a minute adds to what is left, resume counts it from now.
        book.extend(&id, None, None, Timestamp(20_000)).unwrap();
        assert_eq!(book.timers[0].remaining_ms, Some(110_000));
        book.resume(&id, None, Timestamp(30_000)).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(140_000)));
        assert_eq!(book.timers[0].remaining_ms, None);
        assert!(book.resume(&id, None, Timestamp(31_000)).is_err());
        // Running: a minute moves the due time, a new length restarts at that length.
        book.extend(&id, None, None, Timestamp(31_000)).unwrap();
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(200_000)));
        let length = |ms| TimerEdit {
            duration_ms: Some(ms),
            ..TimerEdit::default()
        };
        book.edit(&id, &length(30_000), None, None, Timestamp(40_000), &cal)
            .unwrap();
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(70_000)));
        // Paused: a new length leaves it paused, with that length left.
        book.pause(&id, None, Timestamp(50_000)).unwrap();
        book.edit(&id, &length(45_000), None, None, Timestamp(60_000), &cal)
            .unwrap();
        assert_eq!(book.timers[0].state, TimerState::Paused);
        assert_eq!(book.timers[0].remaining_ms, Some(45_000));
        assert_eq!(book.timers[0].next_due_at, None);
        // Restart works from paused too, at the new full length.
        book.restart(&id, None, Timestamp(70_000)).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(115_000)));

        // Ringing: a minute and restart run it again, and settle its open rings.
        let ring = |notification: &str| RingRecord {
            timer_id: id.clone(),
            notification_id: NotificationId(notification.into()),
            device: None,
            due_at: Timestamp(115_000),
            rang_at: Timestamp(115_000),
            settled_at: None,
        };
        assert!(book.rang(&id, Timestamp(115_000), vec![ring("n1")], &cal));
        assert_eq!(book.timers[0].state, TimerState::Ringing);
        assert!(book.pause(&id, None, Timestamp(116_000)).is_err());
        let settled = book.extend(&id, None, None, Timestamp(120_000)).unwrap();
        assert_eq!(settled, vec![NotificationId("n1".into())]);
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(180_000)));
        assert!(book.rang(&id, Timestamp(180_000), vec![ring("n2")], &cal));
        let settled = book.restart(&id, None, Timestamp(190_000)).unwrap();
        assert_eq!(settled, vec![NotificationId("n2".into())]);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(235_000)));

        // A timer that rang from a device's own copy and that nobody stopped is
        // Done, and still takes a minute or a restart (decision 619).
        let device_ring = |due_at| DeviceRingRecord {
            timer_id: id.clone(),
            due_at: Timestamp(due_at),
            device: DeviceId("kitchen".into()),
            rang_at: Timestamp(due_at),
        };
        book.device_rang(device_ring(235_000), Timestamp(235_500), &cal)
            .unwrap();
        assert_eq!(book.timers[0].state, TimerState::Done);
        book.extend(&id, Some(Timestamp(300_000)), None, Timestamp(240_000))
            .unwrap();
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(300_000)));
        book.device_rang(device_ring(300_000), Timestamp(300_500), &cal)
            .unwrap();
        book.restart(&id, None, Timestamp(310_000)).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(355_000)));

        // A timer that was stopped takes neither (a reading).
        assert!(book.rang(&id, Timestamp(355_000), vec![ring("n3")], &cal));
        book.acknowledged(&NotificationId("n3".into()), Timestamp(356_000))
            .unwrap();
        assert_eq!(book.timers[0].state, TimerState::Done);
        assert!(book.extend(&id, None, None, Timestamp(357_000)).is_err());
        assert!(book.restart(&id, None, Timestamp(357_000)).is_err());
        // A device ring that a person then stops counts as stopped too.
        let mut book2 = self::book();
        let timer = book2
            .set(
                &actor(),
                new(TimerKind::Timer, None, Some(45_000)),
                Timestamp(0),
                &cal,
            )
            .unwrap();
        let ringing = DeviceRingRecord {
            timer_id: timer.id.clone(),
            due_at: Timestamp(45_000),
            device: DeviceId("kitchen".into()),
            rang_at: Timestamp(45_000),
        };
        book2.device_rang(ringing, Timestamp(45_500), &cal).unwrap();
        assert!(book2.stopped_after_device_ring(&timer.id, Timestamp(45_000)));
        assert!(
            book2
                .extend(&timer.id, None, None, Timestamp(46_000))
                .is_err()
        );

        // Clearing the weekdays of a repeating alarm that rings leaves no later
        // occurrence: the stop makes it Done, and it never rings again.
        let repeating = book
            .set(
                &actor(),
                NewTimer {
                    repeat_days: vec![crate::notifications::schedule::Weekday::Thursday],
                    ..new(TimerKind::Alarm, Some(480), None)
                },
                Timestamp(0),
                &cal,
            )
            .unwrap();
        let due = repeating.next_due_at.unwrap();
        let alarm_ring = RingRecord {
            timer_id: repeating.id.clone(),
            due_at: due,
            ..ring("n9")
        };
        assert!(book.rang(&repeating.id, due, vec![alarm_ring], &cal));
        assert_eq!(book.get(&repeating.id).unwrap().state, TimerState::Ringing);
        let clear = TimerEdit {
            repeat_days: Some(Vec::new()),
            ..TimerEdit::default()
        };
        book.edit(&repeating.id, &clear, None, None, due, &cal)
            .unwrap();
        assert_eq!(book.get(&repeating.id).unwrap().next_due_at, None);
        book.stop_occurrence(&repeating.id, due, &[], due, &cal)
            .unwrap();
        let stopped = book.get(&repeating.id).unwrap();
        assert_eq!(stopped.state, TimerState::Done);
        assert_eq!(stopped.next_due_at, None);
        assert!(
            book.due(Timestamp(100 * 86_400_000))
                .iter()
                .all(|timer| timer.id != repeating.id)
        );

        // An alarm has none of these, but a new time of day works out its next due again.
        let alarm = book
            .set(
                &actor(),
                new(TimerKind::Alarm, Some(480), None),
                Timestamp(0),
                &cal,
            )
            .unwrap();
        assert!(book.pause(&alarm.id, None, Timestamp(1)).is_err());
        assert!(book.extend(&alarm.id, None, None, Timestamp(1)).is_err());
        assert!(book.restart(&alarm.id, None, Timestamp(1)).is_err());
        let edit = TimerEdit {
            minute_of_day: Some(540),
            ..TimerEdit::default()
        };
        book.edit(&alarm.id, &edit, None, None, Timestamp(0), &cal)
            .unwrap();
        assert_eq!(
            book.get(&alarm.id).unwrap().next_due_at,
            Some(Timestamp(540 * 60_000))
        );
    }

    #[test]
    fn an_alarm_switched_off_does_not_ring_and_switching_on_counts_from_now() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let alarm = book
            .set(
                &actor(),
                NewTimer {
                    kind: TimerKind::Alarm,
                    label: String::new(),
                    duration_ms: None,
                    minute_of_day: Some(480),
                    repeat_days: Vec::new(),
                    ring_on: None,
                    due_date: None,
                },
                Timestamp(0),
                &cal,
            )
            .unwrap();
        let off = TimerEdit {
            switched_on: Some(false),
            ..TimerEdit::default()
        };
        book.edit(&alarm.id, &off, None, None, Timestamp(1), &cal)
            .unwrap();
        let held = book.get(&alarm.id).unwrap();
        assert!(!held.switched_on);
        assert_eq!(held.next_due_at, None);
        assert!(book.due(Timestamp(100 * 86_400_000)).is_empty());

        // A new time while it is off does not switch it on.
        let later = TimerEdit {
            minute_of_day: Some(540),
            ..TimerEdit::default()
        };
        book.edit(&alarm.id, &later, None, None, Timestamp(2), &cal)
            .unwrap();
        assert_eq!(book.get(&alarm.id).unwrap().next_due_at, None);

        // Switched on again, the next occurrence counts from now.
        let on = TimerEdit {
            switched_on: Some(true),
            ..TimerEdit::default()
        };
        let now = Timestamp(86_400_000 + 600 * 60_000);
        book.edit(&alarm.id, &on, None, None, now, &cal).unwrap();
        let held = book.get(&alarm.id).unwrap();
        assert!(held.switched_on);
        assert_eq!(
            held.next_due_at,
            Some(Timestamp(2 * 86_400_000 + 540 * 60_000))
        );

        // Only an alarm has a switch.
        let timer = book
            .set(
                &actor(),
                NewTimer {
                    kind: TimerKind::Timer,
                    label: String::new(),
                    duration_ms: Some(60_000),
                    minute_of_day: None,
                    repeat_days: Vec::new(),
                    ring_on: None,
                    due_date: None,
                },
                Timestamp(0),
                &cal,
            )
            .unwrap();
        assert!(
            book.edit(&timer.id, &off, None, None, Timestamp(1), &cal)
                .is_err()
        );
    }

    fn one_shot_alarm(book: &mut TimerBook, cal: &FixedOffsetCalendar) -> Timer {
        book.set(
            &actor(),
            NewTimer {
                kind: TimerKind::Alarm,
                label: String::new(),
                duration_ms: None,
                minute_of_day: Some(480),
                repeat_days: Vec::new(),
                ring_on: None,
                due_date: None,
            },
            Timestamp(0),
            cal,
        )
        .unwrap()
    }

    fn ring_of(timer: &Timer, notification: &str, due_at: Timestamp) -> RingRecord {
        RingRecord {
            timer_id: timer.id.clone(),
            notification_id: NotificationId(notification.into()),
            device: None,
            due_at,
            rang_at: due_at,
            settled_at: None,
        }
    }

    #[test]
    fn a_finished_one_shot_alarm_switched_off_and_on_waits_for_the_next_occurrence() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let alarm = one_shot_alarm(&mut book, &cal);
        let due = Timestamp(480 * 60_000);
        assert!(book.rang(&alarm.id, due, vec![ring_of(&alarm, "n1", due)], &cal));
        book.acknowledged(&NotificationId("n1".into()), Timestamp(due.0 + 1_000))
            .unwrap();
        assert_eq!(book.get(&alarm.id).unwrap().state, TimerState::Done);

        let off = TimerEdit {
            switched_on: Some(false),
            ..TimerEdit::default()
        };
        book.edit(&alarm.id, &off, None, None, Timestamp(due.0 + 2_000), &cal)
            .unwrap();
        assert!(!book.get(&alarm.id).unwrap().switched_on);

        let on = TimerEdit {
            switched_on: Some(true),
            ..TimerEdit::default()
        };
        let now = Timestamp(86_400_000 + 600 * 60_000);
        book.edit(&alarm.id, &on, None, None, now, &cal).unwrap();
        let held = book.get(&alarm.id).unwrap();
        assert!(held.switched_on);
        assert_eq!(held.state, TimerState::Running);
        assert_eq!(
            held.next_due_at,
            Some(Timestamp(2 * 86_400_000 + 480 * 60_000))
        );
    }

    #[test]
    fn switching_an_alarm_off_settles_its_open_and_snoozed_fallback_rings() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let alarm = one_shot_alarm(&mut book, &cal);
        let due = Timestamp(480 * 60_000);
        assert!(book.rang(
            &alarm.id,
            due,
            vec![ring_of(&alarm, "n1", due), ring_of(&alarm, "n2", due)],
            &cal
        ));
        assert_eq!(book.get(&alarm.id).unwrap().state, TimerState::Ringing);

        let off = TimerEdit {
            switched_on: Some(false),
            ..TimerEdit::default()
        };
        let settled = book
            .edit(&alarm.id, &off, None, None, Timestamp(due.0 + 1_000), &cal)
            .unwrap();
        assert_eq!(
            settled,
            vec![NotificationId("n1".into()), NotificationId("n2".into())]
        );
        assert!(book.open_ring_notifications(&alarm.id).is_empty());
        assert_ne!(book.get(&alarm.id).unwrap().state, TimerState::Ringing);
    }

    #[test]
    fn an_edit_and_a_switch_keep_a_day_ahead_and_let_a_past_one_go() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let date = |text: &str| text.parse().unwrap();
        let at = |text: &str, minute| cal.moment_at(date(text), minute);
        let now = at("2026-12-26", 600);
        let alarm = book
            .set(
                &actor(),
                NewTimer {
                    kind: TimerKind::Alarm,
                    label: "airport".into(),
                    duration_ms: None,
                    minute_of_day: Some(420),
                    due_date: Some(date("2027-01-15")),
                    repeat_days: Vec::new(),
                    ring_on: None,
                },
                now,
                &cal,
            )
            .unwrap();
        assert_eq!(alarm.next_due_at, Some(at("2027-01-15", 420)));
        let mut edit = |edit: TimerEdit, now| {
            book.edit(&alarm.id, &edit, None, None, now, &cal)?;
            Ok::<Timer, TimerError>(book.get(&alarm.id).unwrap().clone())
        };
        let switch = |on| TimerEdit {
            switched_on: Some(on),
            ..TimerEdit::default()
        };

        // A new time stays on its day. So does switching it off and on.
        let earlier = TimerEdit {
            minute_of_day: Some(360),
            ..TimerEdit::default()
        };
        assert_eq!(
            edit(earlier, now).unwrap().next_due_at,
            Some(at("2027-01-15", 360))
        );
        let off = edit(switch(false), now).unwrap();
        assert_eq!(off.next_due_at, None);
        assert_eq!(off.due_date, Some(date("2027-01-15")));
        assert_eq!(
            edit(switch(true), now).unwrap().next_due_at,
            Some(at("2027-01-15", 360))
        );

        // A new day must be ahead; a refused one changes nothing.
        let move_to = |day: &str| TimerEdit {
            due_date: Some(date(day)),
            ..TimerEdit::default()
        };
        assert!(edit(move_to("2026-12-25"), now).is_err());
        let moved = edit(move_to("2027-01-20"), now).unwrap();
        assert_eq!(moved.next_due_at, Some(at("2027-01-20", 360)));

        // Switched on after its day has passed, it rings at the next 06:00.
        edit(switch(false), now).unwrap();
        let on = edit(switch(true), at("2027-02-01", 600)).unwrap();
        assert_eq!(on.next_due_at, Some(at("2027-02-02", 360)));
        assert_eq!(on.due_date, Some(date("2027-02-02")));

        // Once it has rung, a new day sets it again. A new name does not.
        let due = at("2027-02-02", 360);
        assert!(book.rang(&alarm.id, due, vec![ring_of(&alarm, "n1", due)], &cal));
        book.acknowledged(&NotificationId("n1".into()), due)
            .unwrap();
        let rename = TimerEdit {
            label: Some("plane".into()),
            due_date: Some(date("2027-02-02")),
            ..TimerEdit::default()
        };
        book.edit(&alarm.id, &rename, None, None, due, &cal)
            .unwrap();
        let renamed = book.get(&alarm.id).unwrap();
        assert_eq!(renamed.label, "plane");
        assert_eq!(renamed.state, TimerState::Done);
        assert_eq!(renamed.next_due_at, None);
        book.edit(&alarm.id, &move_to("2027-03-01"), None, None, due, &cal)
            .unwrap();
        let again = book.get(&alarm.id).unwrap();
        assert_eq!(again.state, TimerState::Running);
        assert_eq!(again.next_due_at, Some(at("2027-03-01", 360)));
    }

    #[test]
    fn a_daily_alarm_missed_for_days_rings_once() {
        const DAY: i64 = 86_400_000;
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let alarm = one_shot_alarm(&mut book, &cal);
        let every_day = TimerEdit {
            repeat_days: Some(
                (0..7)
                    .map(|day| {
                        crate::notifications::schedule::Weekday::of(
                            heem_protocol::calendar_date::CalendarDate::from_days_since_1970(day),
                        )
                    })
                    .collect(),
            ),
            ..TimerEdit::default()
        };
        book.edit(&alarm.id, &every_day, None, None, Timestamp(0), &cal)
            .unwrap();
        let first = Timestamp(480 * 60_000);
        // The server was off for three days and rings on the fourth, at noon.
        let noon = Timestamp(3 * DAY + 720 * 60_000);
        let mut ring = ring_of(&alarm, "n1", first);
        ring.rang_at = noon;
        assert!(book.rang(&alarm.id, first, vec![ring], &cal));
        assert_eq!(
            book.get(&alarm.id).unwrap().next_due_at,
            Some(Timestamp(first.0 + 4 * DAY))
        );
        assert!(book.due(noon).is_empty());
        // A device that rang a skipped day itself may still report it, also when
        // it was set offline and the server heard of it later.
        book.timers[0].created_at = noon;
        assert!(book.knows_reported_occurrence(&alarm.id, Timestamp(first.0 + DAY)));
    }

    /// A web app without sound missed Monday, and no other device could ring. It
    /// is heard there on Tuesday, while the server still waits for Monday.
    #[test]
    fn a_report_of_the_day_after_a_missed_one_is_taken_and_ends_both() {
        const DAY: i64 = 86_400_000;
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let alarm = one_shot_alarm(&mut book, &cal);
        let first = alarm.next_due_at.unwrap();
        let days = [
            first,
            Timestamp(first.0 + DAY),
            Timestamp(first.0 + 2 * DAY),
        ];
        let repeats = TimerEdit {
            repeat_days: Some(
                days.map(|day| crate::notifications::schedule::Weekday::of(cal.local_date(day)))
                    .to_vec(),
            ),
            ..TimerEdit::default()
        };
        book.edit(&alarm.id, &repeats, None, None, Timestamp(0), &cal)
            .unwrap();
        let heard_at = Timestamp(days[1].0 + 1_000);
        assert_eq!(book.due(heard_at)[0].next_due_at, Some(days[0]));

        assert!(book.knows_reported_occurrence(&alarm.id, days[1]));
        let report = DeviceRingRecord {
            timer_id: alarm.id.clone(),
            due_at: days[1],
            device: DeviceId("kitchen".into()),
            rang_at: heard_at,
        };
        book.device_rang(report, heard_at, &cal).unwrap();
        assert_eq!(book.get(&alarm.id).unwrap().next_due_at, Some(days[2]));
        assert!(book.due(heard_at).is_empty());
    }

    #[test]
    fn a_device_that_missed_a_new_time_zone_reports_its_later_ring() {
        const HOUR: i64 = 3_600_000;
        let old = FixedOffsetCalendar { offset_minutes: 0 };
        let new = FixedOffsetCalendar { offset_minutes: 60 };
        let mut book = book();
        let alarm = one_shot_alarm(&mut book, &old);
        let old_due = alarm.next_due_at.unwrap();
        book.follow_new_zone(Timestamp(0), &new);
        let waits = book.get(&alarm.id).unwrap().next_due_at.unwrap();
        assert_eq!(waits, Timestamp(old_due.0 - HOUR));

        // The device was offline and rang an hour later than the server waits for.
        assert!(book.knows_reported_occurrence(&alarm.id, old_due));
        let report = DeviceRingRecord {
            timer_id: alarm.id.clone(),
            due_at: old_due,
            device: DeviceId("kitchen".into()),
            rang_at: old_due,
        };
        book.device_rang(report, old_due, &new).unwrap();
        let held = book.get(&alarm.id).unwrap();
        assert_eq!(held.state, TimerState::Done);
        assert!(held.finished_by_device_ring);
        assert!(book.due(Timestamp(old_due.0 + HOUR)).is_empty());
    }

    #[test]
    fn a_finished_timer_is_forgotten_after_seven_days_but_not_while_its_ring_is_open() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let answered = one_shot_alarm(&mut book, &cal);
        let waiting = book
            .set(
                &actor(),
                NewTimer {
                    kind: TimerKind::Reminder,
                    label: "bins".into(),
                    duration_ms: None,
                    minute_of_day: Some(480),
                    due_date: None,
                    repeat_days: Vec::new(),
                    ring_on: None,
                },
                Timestamp(0),
                &cal,
            )
            .unwrap();
        let due = Timestamp(480 * 60_000);
        for (timer, notification) in [(&answered, "n1"), (&waiting, "n2")] {
            assert!(book.rang(
                &timer.id,
                due,
                vec![ring_of(timer, notification, due)],
                &cal
            ));
        }
        book.acknowledged(&NotificationId("n1".into()), due)
            .unwrap();
        book.note_finished(due);
        // A later save does not move the time it finished.
        book.note_finished(Timestamp(due.0 + 5_000));

        let week_on = Timestamp(due.0 + FINISHED_KEPT_MS);
        assert_eq!(
            book.forget_finished(Timestamp(week_on.0 - 1)),
            Forgotten::default()
        );
        let gone = book.forget_finished(week_on);
        assert_eq!(gone.timers.len(), 1);
        assert_eq!(gone.timers[0].id, answered.id);
        assert!(!book.has_ring(&NotificationId("n1".into())));
        // The reminder nobody answered stays, and goes once it is answered.
        assert!(book.get(&waiting.id).is_some());
        book.acknowledged(&NotificationId("n2".into()), week_on)
            .unwrap();
        assert_eq!(book.forget_finished(week_on).timers.len(), 1);

        // Neither does an alarm go that a device rang and nobody stopped.
        let rung = one_shot_alarm(&mut book, &cal);
        let report = DeviceRingRecord {
            timer_id: rung.id.clone(),
            due_at: due,
            device: DeviceId("kitchen".into()),
            rang_at: due,
        };
        book.device_rang(report, due, &cal).unwrap();
        book.note_finished(due);
        assert!(book.forget_finished(week_on).timers.is_empty());
        assert!(book.stopped_after_device_ring(&rung.id, due));
        assert_eq!(book.forget_finished(week_on).timers.len(), 1);
    }

    #[test]
    fn a_new_time_zone_keeps_the_day_and_the_time_on_the_wall() {
        let old = FixedOffsetCalendar { offset_minutes: 0 };
        let new = FixedOffsetCalendar {
            offset_minutes: 120,
        };
        let mut book = book();
        let alarm = one_shot_alarm(&mut book, &old);
        let moved = book.follow_new_zone(Timestamp(0), &new);
        assert_eq!(moved.len(), 1);
        assert_eq!(
            book.get(&alarm.id).unwrap().next_due_at,
            Some(new.moment_at(alarm.due_date.unwrap(), 480))
        );
        assert!(book.follow_new_zone(Timestamp(0), &new).is_empty());
    }

    /// A book with an alarm for every day at this minute, that just rang once in UTC.
    fn daily_alarm_that_rang(minute_of_day: u16) -> (TimerBook, TimerId, Timestamp) {
        let old = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let daily = NewTimer {
            kind: TimerKind::Alarm,
            label: String::new(),
            duration_ms: None,
            minute_of_day: Some(minute_of_day),
            due_date: None,
            repeat_days: (0..7)
                .map(|day| Weekday::of(old.local_date(Timestamp(day * 86_400_000))))
                .collect(),
            ring_on: None,
        };
        let alarm = book.set(&actor(), daily, Timestamp(0), &old).unwrap();
        let rang_at = alarm.next_due_at.unwrap();
        let ring = ring_of(&alarm, "n1", rang_at);
        assert!(book.rang(&alarm.id, rang_at, vec![ring], &old));
        (book, alarm.id, rang_at)
    }

    #[test]
    fn a_daily_alarm_does_not_ring_twice_on_a_day_after_a_move_west() {
        let west = FixedOffsetCalendar {
            offset_minutes: -180,
        };
        let (mut book, id, rang_at) = daily_alarm_that_rang(480);
        // 08:00 comes again three hours later in the west, on the same day.
        let now = Timestamp(rang_at.0 + 60_000);
        book.follow_new_zone(now, &west);
        let today = west.local_date(rang_at);
        assert_eq!(
            book.get(&id).unwrap().next_due_at,
            Some(west.moment_at(today.next_day(), 480))
        );

        // With another time it is another alarm: it rings today.
        let edit = TimerEdit {
            minute_of_day: Some(540),
            ..TimerEdit::default()
        };
        book.edit(&id, &edit, None, None, now, &west).unwrap();
        book.follow_new_zone(now, &west);
        assert_eq!(
            book.get(&id).unwrap().next_due_at,
            Some(west.moment_at(today, 540))
        );
    }

    #[test]
    fn a_daily_alarm_skips_no_day_after_a_move_east_and_back() {
        let utc = FixedOffsetCalendar { offset_minutes: 0 };
        let tokyo = FixedOffsetCalendar {
            offset_minutes: 540,
        };
        let (mut book, id, rang_at) = daily_alarm_that_rang(23 * 60);
        // In Tokyo it is the next morning already.
        let now = Timestamp(rang_at.0 + 60_000);
        book.follow_new_zone(now, &tokyo);
        book.follow_new_zone(now, &utc);
        let tomorrow = utc.local_date(rang_at).next_day();
        assert_eq!(
            book.get(&id).unwrap().next_due_at,
            Some(utc.moment_at(tomorrow, 23 * 60))
        );
    }

    #[test]
    fn acknowledging_one_fallback_keeps_the_other_open_until_a_report() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let new = NewTimer {
            kind: TimerKind::Timer,
            label: String::new(),
            duration_ms: Some(60_000),
            minute_of_day: None,
            repeat_days: Vec::new(),
            ring_on: None,
            due_date: None,
        };
        let timer = book.set(&actor(), new, Timestamp(0), &cal).unwrap();
        let ring = |notification: &str| RingRecord {
            timer_id: timer.id.clone(),
            notification_id: NotificationId(notification.into()),
            device: None,
            due_at: Timestamp(60_000),
            rang_at: Timestamp(60_000),
            settled_at: None,
        };
        assert!(book.rang(
            &timer.id,
            Timestamp(60_000),
            vec![ring("n1"), ring("n2")],
            &cal
        ));
        let first = book
            .acknowledged(&NotificationId("n1".into()), Timestamp(61_000))
            .unwrap();
        assert!(first.stops);
        assert_eq!(book.timers[0].state, TimerState::Done);
        // The settled one is not acknowledged twice.
        assert!(
            book.acknowledged(&NotificationId("n1".into()), Timestamp(61_000))
                .is_none()
        );
        let report = DeviceRingRecord {
            timer_id: timer.id.clone(),
            due_at: Timestamp(60_000),
            device: DeviceId("kitchen".into()),
            rang_at: Timestamp(60_000),
        };
        assert!(book.knows_occurrence(&timer.id, Timestamp(60_000), Timestamp(62_000)));
        let outcome = book.device_rang(report, Timestamp(62_000), &cal).unwrap();
        assert_eq!(outcome.notifications, vec![NotificationId("n2".into())]);
    }
}
