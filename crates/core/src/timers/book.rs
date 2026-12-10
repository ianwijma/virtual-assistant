//! The timers that are set, and what happens to them. No input or output.

use std::collections::HashSet;

use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::NotificationId;

use crate::notifications::schedule::LocalCalendar;
use crate::ports::permission::Actor;

use super::model::{DeviceRingRecord, NewTimer, RingRecord, Timer, TimerId, TimerKind, TimerState};
use super::records::TimerRecords;
use super::schedule::{first_due, next_repeat};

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

/// Makes a fresh id.
type IdSource = Box<dyn FnMut() -> String + Send>;

/// Every timer, alarm and reminder. The server feeds it what happens and saves it.
pub struct TimerBook {
    next_id: IdSource,
    timers: Vec<Timer>,
    rings: Vec<RingRecord>,
    device_rings: Vec<DeviceRingRecord>,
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

impl TimerBook {
    /// An empty book.
    pub fn new(next_id: IdSource) -> Self {
        Self::restore(next_id, TimerRecords::default())
    }

    /// A book with what was saved.
    pub fn restore(next_id: IdSource, records: TimerRecords) -> Self {
        Self {
            next_id,
            timers: records.timers,
            rings: records.rings,
            device_rings: records.device_rings,
            connected: HashSet::new(),
        }
    }

    /// Everything, to save.
    pub fn export(&self) -> TimerRecords {
        TimerRecords {
            timers: self.timers.clone(),
            rings: self.rings.clone(),
            device_rings: self.device_rings.clone(),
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

    /// Whether the server knows this occurrence of the timer: it is the one due
    /// next, or the server rang it and still holds the ring record.
    pub fn knows_occurrence(&self, id: &TimerId, due_at: Timestamp) -> bool {
        self.get(id)
            .is_some_and(|timer| timer.next_due_at == Some(due_at))
            || self
                .rings
                .iter()
                .any(|ring| &ring.timer_id == id && ring.due_at == due_at)
    }

    /// Whether this device already reported ringing this occurrence.
    pub fn device_ring_known(&self, id: &TimerId, due_at: Timestamp, device: &DeviceId) -> bool {
        self.device_rings
            .iter()
            .any(|ring| &ring.timer_id == id && ring.due_at == due_at && &ring.device == device)
    }

    /// The occurrence a ring notification was sent for.
    pub fn ring_due_at(&self, notification: &NotificationId) -> Option<Timestamp> {
        self.rings
            .iter()
            .find(|ring| &ring.notification_id == notification)
            .map(|ring| ring.due_at)
    }

    /// A device rang an occurrence from its own copy. Remembers it, and settles
    /// the occurrence: a timer the server had not rung yet moves on as if it
    /// had (done, or its next time), and a timer or alarm the server had rung
    /// stops. None when there is no such timer.
    pub fn device_rang(
        &mut self,
        record: DeviceRingRecord,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Option<DeviceRang> {
        let timer = self
            .timers
            .iter_mut()
            .find(|timer| timer.id == record.timer_id)?;
        let notifications: Vec<NotificationId> = self
            .rings
            .iter()
            .filter(|ring| ring.timer_id == record.timer_id && ring.due_at == record.due_at)
            .map(|ring| ring.notification_id.clone())
            .collect();
        let mut stopped = false;
        if timer.next_due_at == Some(record.due_at) {
            match (timer.repeat_days.is_empty(), timer.minute_of_day) {
                (false, Some(minute)) => {
                    timer.state = TimerState::Running;
                    timer.next_due_at = Some(next_repeat(minute, &timer.repeat_days, now, cal));
                }
                _ => {
                    timer.state = TimerState::Done;
                    timer.next_due_at = None;
                }
            }
        } else if !notifications.is_empty()
            && timer.state == TimerState::Ringing
            && timer.kind != TimerKind::Reminder
        {
            timer.state = if timer.repeat_days.is_empty() {
                TimerState::Done
            } else {
                TimerState::Running
            };
            stopped = true;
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
        let ring_on = match new.kind {
            TimerKind::Reminder => None,
            _ => Some(new.ring_on.unwrap_or_else(|| actor.device.clone())),
        };
        let timer = Timer {
            id: TimerId((self.next_id)()),
            kind: new.kind,
            label: new.label,
            set_by: actor.person.clone(),
            set_on: actor.device.clone(),
            ring_on,
            duration_ms: new.duration_ms.filter(|_| new.kind == TimerKind::Timer),
            minute_of_day: new.minute_of_day.filter(|_| new.kind != TimerKind::Timer),
            repeat_days: if new.kind == TimerKind::Timer {
                Vec::new()
            } else {
                new.repeat_days
            },
            state: TimerState::Running,
            next_due_at: Some(next_due_at),
            created_at: now,
        };
        self.timers.push(timer.clone());
        Ok(timer)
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
        Ok(())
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

    /// Record that a timer rang, and work out what comes next.
    pub fn rang(
        &mut self,
        id: &TimerId,
        rings: Vec<RingRecord>,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) {
        let Some(timer) = self.timers.iter_mut().find(|timer| &timer.id == id) else {
            return;
        };
        let repeats = !timer.repeat_days.is_empty();
        let is_reminder = timer.kind == TimerKind::Reminder;
        match (repeats, timer.minute_of_day) {
            (true, Some(minute)) => {
                timer.state = if is_reminder {
                    TimerState::Running
                } else {
                    TimerState::Ringing
                };
                timer.next_due_at = Some(next_repeat(minute, &timer.repeat_days, now, cal));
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
        // Only the latest ring of a timer can be stopped.
        self.rings.retain(|ring| &ring.timer_id != id);
        self.rings.extend(rings);
    }

    /// A ring notification was acknowledged. Stops the timer or alarm it
    /// belongs to and returns its id.
    /// Anyone may stop a household timer; the caller has already checked
    /// that the notification hub accepted the acknowledge.
    pub fn acknowledged(&mut self, notification: &NotificationId) -> Option<TimerId> {
        let timer_id = self
            .rings
            .iter()
            .find(|ring| &ring.notification_id == notification)?
            .timer_id
            .clone();
        let timer = self.timers.iter_mut().find(|timer| timer.id == timer_id)?;
        if timer.state != TimerState::Ringing || timer.kind == TimerKind::Reminder {
            return None;
        }
        timer.state = if timer.repeat_days.is_empty() {
            TimerState::Done
        } else {
            TimerState::Running
        };
        Some(timer_id)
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
    use crate::notifications::schedule::FixedOffsetCalendar;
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
        };
        book.rang(&timer.id, vec![ring], Timestamp(60_000), &cal);
        assert!(book.due(Timestamp(120_000)).is_empty());
        // Any device may stop it, not only the one it rang on.
        assert_eq!(
            book.acknowledged(&NotificationId("n1".into())),
            Some(timer.id)
        );
        assert_eq!(book.timers[0].state, TimerState::Done);
        assert!(book.list(None).is_empty());
    }
}
