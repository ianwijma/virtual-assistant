//! The timers that are set, and what happens to them. No input or output.

use std::collections::HashSet;

use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::NotificationId;

use crate::notifications::schedule::LocalCalendar;
use crate::ports::permission::Actor;

use super::model::{NewTimer, RingRecord, Timer, TimerEdit, TimerId, TimerKind, TimerState};
use super::records::TimerRecords;
use super::schedule::{first_due, next_repeat};

/// What one more minute adds, in milliseconds.
pub const EXTRA_MINUTE_MS: u64 = 60_000;

fn invalid(reason: &str) -> TimerError {
    TimerError::Invalid(reason.to_owned())
}

/// Pause, resume, one more minute and restart apply to a timer only.
fn need_countdown(timer: &Timer) -> Result<(), TimerError> {
    if timer.kind == TimerKind::Timer {
        Ok(())
    } else {
        Err(invalid(
            "only a timer can be paused, resumed, extended or restarted",
        ))
    }
}

/// `now` plus `ms`.
fn after(now: Timestamp, ms: u64) -> Result<Timestamp, TimerError> {
    i64::try_from(ms)
        .ok()
        .and_then(|ms| now.0.checked_add(ms))
        .map(Timestamp)
        .ok_or_else(|| invalid("that time is too far away"))
}

/// Pause a running timer. `remaining` is the time left when the device that paused it
/// worked it out; None takes it from the due time and `now`.
pub fn pause_timer(
    timer: &mut Timer,
    remaining: Option<u64>,
    now: Timestamp,
) -> Result<(), TimerError> {
    need_countdown(timer)?;
    if timer.state != TimerState::Running {
        return Err(invalid("only a running timer can be paused"));
    }
    let left = remaining.unwrap_or_else(|| {
        timer
            .next_due_at
            .map_or(0, |due| u64::try_from(due.0 - now.0).unwrap_or(0))
    });
    timer.state = TimerState::Paused;
    timer.next_due_at = None;
    timer.remaining_ms = Some(left);
    Ok(())
}

/// Resume a paused timer. `due` is the due time the device worked out; None counts the
/// time left from `now`.
pub fn resume_timer(
    timer: &mut Timer,
    due: Option<Timestamp>,
    now: Timestamp,
) -> Result<(), TimerError> {
    need_countdown(timer)?;
    if timer.state != TimerState::Paused {
        return Err(invalid("only a paused timer can be resumed"));
    }
    let due = match due {
        Some(due) => due,
        None => after(now, timer.remaining_ms.unwrap_or(0))?,
    };
    timer.state = TimerState::Running;
    timer.next_due_at = Some(due);
    timer.remaining_ms = None;
    Ok(())
}

/// Give a timer one more minute. A running timer is due a minute later, a paused one has
/// a minute more left, a ringing one runs again for a minute. `due` and `remaining` are
/// what the device worked out; None works them out from `now`.
pub fn extend_timer(
    timer: &mut Timer,
    due: Option<Timestamp>,
    remaining: Option<u64>,
    now: Timestamp,
) -> Result<(), TimerError> {
    need_countdown(timer)?;
    match timer.state {
        TimerState::Running => {
            let due = match (due, timer.next_due_at) {
                (Some(due), _) => due,
                (None, Some(old)) => after(old, EXTRA_MINUTE_MS)?,
                (None, None) => after(now, EXTRA_MINUTE_MS)?,
            };
            timer.next_due_at = Some(due);
        }
        TimerState::Paused => {
            timer.remaining_ms = Some(remaining.unwrap_or_else(|| {
                timer
                    .remaining_ms
                    .unwrap_or(0)
                    .saturating_add(EXTRA_MINUTE_MS)
            }));
        }
        TimerState::Ringing => {
            timer.state = TimerState::Running;
            timer.next_due_at = Some(match due {
                Some(due) => due,
                None => after(now, EXTRA_MINUTE_MS)?,
            });
            timer.remaining_ms = None;
        }
        TimerState::Done => return Err(invalid("a finished timer cannot be extended")),
    }
    Ok(())
}

/// Start a timer again at its full length, from running, paused or ringing.
pub fn restart_timer(
    timer: &mut Timer,
    due: Option<Timestamp>,
    now: Timestamp,
) -> Result<(), TimerError> {
    need_countdown(timer)?;
    if timer.state == TimerState::Done {
        return Err(invalid("a finished timer cannot be restarted"));
    }
    let due = match (due, timer.duration_ms) {
        (Some(due), _) => due,
        (None, Some(length)) => after(now, length)?,
        (None, None) => return Err(invalid("this timer has no length")),
    };
    timer.state = TimerState::Running;
    timer.next_due_at = Some(due);
    timer.remaining_ms = None;
    Ok(())
}

/// Edit a timer by hand. A new length on a running or paused timer restarts it at that
/// length. A new time of day or new weekdays of a running alarm or reminder work out its
/// next due time again. `due` and `remaining` are what the device worked out.
pub fn edit_timer(
    timer: &mut Timer,
    edit: &TimerEdit,
    due: Option<Timestamp>,
    remaining: Option<u64>,
    now: Timestamp,
    cal: &dyn LocalCalendar,
) -> Result<(), TimerError> {
    if timer.state == TimerState::Done {
        return Err(invalid("a finished timer cannot be edited"));
    }
    match timer.kind {
        TimerKind::Timer => {
            if edit.minute_of_day.is_some() || edit.repeat_days.is_some() {
                return Err(invalid("a timer has no time of day"));
            }
            if edit.duration_ms == Some(0) {
                return Err(invalid("a timer needs a duration"));
            }
        }
        TimerKind::Alarm | TimerKind::Reminder => {
            if edit.duration_ms.is_some() {
                return Err(invalid("only a timer has a length"));
            }
            if edit.minute_of_day.is_some_and(|minute| minute >= 1440) {
                return Err(invalid("an alarm or reminder needs a time of day"));
            }
        }
    }
    if timer.kind == TimerKind::Reminder && edit.ring_on.is_some() {
        return Err(invalid("a reminder does not ring on a device"));
    }
    if let Some(label) = &edit.label {
        timer.label = label.clone();
    }
    if let Some(place) = &edit.ring_on {
        timer.ring_on = place.clone();
    }
    match edit.duration_ms {
        Some(length) => {
            timer.duration_ms = Some(length);
            match timer.state {
                // Decision 1407: a paused timer stays paused, with the new length.
                TimerState::Paused => {
                    timer.remaining_ms = Some(length);
                    timer.next_due_at = None;
                }
                TimerState::Running => {
                    timer.next_due_at = Some(match due {
                        Some(due) => due,
                        None => after(now, length)?,
                    });
                    timer.remaining_ms = None;
                }
                _ => {}
            }
        }
        None => match timer.state {
            TimerState::Running if due.is_some() => timer.next_due_at = due,
            TimerState::Paused if remaining.is_some() => timer.remaining_ms = remaining,
            _ => {}
        },
    }
    if edit.minute_of_day.is_some() || edit.repeat_days.is_some() {
        if let Some(minute) = edit.minute_of_day {
            timer.minute_of_day = Some(minute);
        }
        if let Some(days) = &edit.repeat_days {
            timer.repeat_days = days.clone();
        }
        // A ringing repeat has a next due too, so it is recomputed as well.
        if timer.state == TimerState::Running
            || (timer.state == TimerState::Ringing && timer.next_due_at.is_some())
        {
            timer.next_due_at = Some(match due {
                Some(due) => due,
                None => first_due(
                    &NewTimer {
                        kind: timer.kind,
                        label: String::new(),
                        duration_ms: None,
                        minute_of_day: timer.minute_of_day,
                        repeat_days: timer.repeat_days.clone(),
                        ring_on: None,
                    },
                    now,
                    cal,
                )?,
            });
        }
    }
    Ok(())
}

/// The timer rang for the due time `due_at`: a running timer that was due then, or a
/// ringing repeat that nobody stopped. `next_repeat` is when it rings again: None when it
/// does not repeat.
pub fn rang_timer(
    timer: &mut Timer,
    due_at: Timestamp,
    next_repeat: Option<Timestamp>,
) -> Result<(), TimerError> {
    if !matches!(timer.state, TimerState::Running | TimerState::Ringing)
        || timer.next_due_at != Some(due_at)
    {
        return Err(invalid("the timer was not due then"));
    }
    timer.state = TimerState::Ringing;
    timer.next_due_at = next_repeat;
    Ok(())
}

/// Stop a ringing timer: it is done, or runs on to `next_due_at` when it repeats.
pub fn stop_timer(timer: &mut Timer, next_due_at: Option<Timestamp>) -> Result<(), TimerError> {
    if timer.state != TimerState::Ringing {
        return Err(invalid("only a ringing timer can be stopped"));
    }
    match next_due_at {
        Some(due) => {
            timer.state = TimerState::Running;
            timer.next_due_at = Some(due);
        }
        None => {
            timer.state = TimerState::Done;
            timer.next_due_at = None;
        }
    }
    timer.remaining_ms = None;
    Ok(())
}

/// When a timer that repeats is due next after `now`. None when it does not repeat.
pub fn next_repeat_after(
    timer: &Timer,
    now: Timestamp,
    cal: &dyn LocalCalendar,
) -> Option<Timestamp> {
    match (timer.repeat_days.is_empty(), timer.minute_of_day) {
        (false, Some(minute)) => Some(next_repeat(minute, &timer.repeat_days, now, cal)),
        _ => None,
    }
}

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
    connected: HashSet<DeviceId>,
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
            connected: HashSet::new(),
        }
    }

    /// Everything, to save.
    pub fn export(&self) -> TimerRecords {
        TimerRecords {
            timers: self.timers.clone(),
            rings: self.rings.clone(),
        }
    }

    /// Take what is saved as the book's content, keeping who is connected. The saved
    /// timers are the truth: the server calls this after each committed change.
    pub fn reload(&mut self, records: TimerRecords) {
        self.timers = records.timers;
        self.rings = records.rings;
    }

    /// The timer with this id, whoever may see it.
    pub fn get(&self, id: &TimerId) -> Option<Timer> {
        self.timers.iter().find(|timer| &timer.id == id).cloned()
    }

    fn timer_mut(&mut self, id: &TimerId) -> Result<&mut Timer, TimerError> {
        self.timers
            .iter_mut()
            .find(|timer| &timer.id == id)
            .ok_or(TimerError::NotFound)
    }

    /// Pause a running timer.
    pub fn pause(&mut self, id: &TimerId, now: Timestamp) -> Result<(), TimerError> {
        pause_timer(self.timer_mut(id)?, None, now)
    }

    /// Resume a paused timer.
    pub fn resume(&mut self, id: &TimerId, now: Timestamp) -> Result<(), TimerError> {
        resume_timer(self.timer_mut(id)?, None, now)
    }

    /// Give a timer one more minute.
    pub fn extend(&mut self, id: &TimerId, now: Timestamp) -> Result<(), TimerError> {
        extend_timer(self.timer_mut(id)?, None, None, now)
    }

    /// Start a timer again at its full length.
    pub fn restart(&mut self, id: &TimerId, now: Timestamp) -> Result<(), TimerError> {
        restart_timer(self.timer_mut(id)?, None, now)
    }

    /// Edit a timer, alarm or reminder by hand.
    pub fn edit(
        &mut self,
        id: &TimerId,
        edit: &TimerEdit,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<(), TimerError> {
        edit_timer(self.timer_mut(id)?, edit, None, None, now, cal)
    }

    /// Stop a ringing timer or alarm. It is done, or runs on to its next repeat.
    pub fn stop(
        &mut self,
        id: &TimerId,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Result<Option<Timestamp>, TimerError> {
        let timer = self.timer_mut(id)?;
        let next = next_repeat_after(timer, now, cal);
        stop_timer(timer, next)?;
        Ok(next)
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
            remaining_ms: None,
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
        Ok(())
    }

    /// The timers that are due. Those that fell due while the server was
    /// down are among them, and ring once. A repeat that is still ringing from its last
    /// ring is due again at its next repeat.
    pub fn due(&self, now: Timestamp) -> Vec<Timer> {
        self.timers
            .iter()
            .filter(|timer| {
                matches!(timer.state, TimerState::Running | TimerState::Ringing)
                    && timer.next_due_at.is_some_and(|at| at <= now)
            })
            .cloned()
            .collect()
    }

    /// A ring notification was acknowledged. Stops the timer or alarm it belongs to and
    /// returns its id with the next due time, when it repeats.
    /// Anyone may stop a household timer; the caller has already checked
    /// that the notification hub accepted the acknowledge.
    pub fn acknowledged(
        &mut self,
        notification: &NotificationId,
        now: Timestamp,
        cal: &dyn LocalCalendar,
    ) -> Option<(TimerId, Option<Timestamp>)> {
        let timer_id = self
            .rings
            .iter()
            .find(|ring| &ring.notification_id == notification)?
            .timer_id
            .clone();
        let timer = self.timers.iter().find(|timer| timer.id == timer_id)?;
        if timer.state != TimerState::Ringing || timer.kind == TimerKind::Reminder {
            return None;
        }
        let next = self.stop(&timer_id, now, cal).ok()?;
        Some((timer_id, next))
    }

    /// The notifications of the rings of a timer: those for `due_at`, or all of them when
    /// it is None.
    pub fn ring_notifications(
        &self,
        id: &TimerId,
        due_at: Option<Timestamp>,
    ) -> Vec<NotificationId> {
        self.rings
            .iter()
            .filter(|ring| &ring.timer_id == id && due_at.is_none_or(|due| ring.due_at == due))
            .map(|ring| ring.notification_id.clone())
            .collect()
    }

    /// The rings of timers that are ringing now (not reminders, which are over as they
    /// ring), each with its timer.
    pub fn open_rings(&self) -> Vec<(Timer, RingRecord)> {
        self.rings
            .iter()
            .filter_map(|ring| {
                let timer = self.timers.iter().find(|timer| timer.id == ring.timer_id)?;
                (timer.state == TimerState::Ringing && timer.kind != TimerKind::Reminder)
                    .then(|| (timer.clone(), ring.clone()))
            })
            .collect()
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
            rang_at: Timestamp(60_000),
            due_at: Timestamp(60_000),
        };
        rang_timer(&mut book.timers[0], Timestamp(60_000), None).unwrap();
        let mut records = book.export();
        records.rings.push(ring);
        book.reload(records);
        assert!(book.due(Timestamp(120_000)).is_empty());
        // Any device may stop it, not only the one it rang on.
        assert_eq!(
            book.acknowledged(&NotificationId("n1".into()), Timestamp(61_000), &cal),
            Some((timer.id, None))
        );
        assert_eq!(book.timers[0].state, TimerState::Done);
        assert!(book.list(None).is_empty());
    }

    #[test]
    fn pause_plus_a_minute_and_restart_follow_the_state_rules() {
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let new = |kind, minute_of_day, duration_ms| NewTimer {
            kind,
            label: String::new(),
            duration_ms,
            minute_of_day,
            repeat_days: Vec::new(),
            ring_on: None,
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

        // Running: pause keeps what is left, resume counts it from now, a minute moves the due time.
        book.pause(&id, Timestamp(10_000)).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Paused);
        assert_eq!(book.timers[0].remaining_ms, Some(50_000));
        assert_eq!(book.timers[0].next_due_at, None);
        assert!(book.due(Timestamp(1_000_000)).is_empty());
        assert!(book.pause(&id, Timestamp(11_000)).is_err());
        // Paused: a minute adds to what is left, restart starts at the full length.
        book.extend(&id, Timestamp(20_000)).unwrap();
        assert_eq!(book.timers[0].remaining_ms, Some(110_000));
        book.resume(&id, Timestamp(30_000)).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(140_000)));
        assert_eq!(book.timers[0].remaining_ms, None);
        assert!(book.resume(&id, Timestamp(31_000)).is_err());
        book.extend(&id, Timestamp(31_000)).unwrap();
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(200_000)));
        book.pause(&id, Timestamp(40_000)).unwrap();
        book.restart(&id, Timestamp(50_000)).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(110_000)));

        // Ringing: a minute and restart both run it again.
        rang_timer(&mut book.timers[0], Timestamp(110_000), None).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Ringing);
        assert!(book.pause(&id, Timestamp(111_000)).is_err());
        book.extend(&id, Timestamp(120_000)).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(180_000)));
        rang_timer(&mut book.timers[0], Timestamp(180_000), None).unwrap();
        book.restart(&id, Timestamp(190_000)).unwrap();
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(250_000)));

        // A new length restarts a running timer at that length.
        let edit = TimerEdit {
            duration_ms: Some(30_000),
            ..TimerEdit::default()
        };
        book.edit(&id, &edit, Timestamp(200_000), &cal).unwrap();
        assert_eq!(book.timers[0].next_due_at, Some(Timestamp(230_000)));
        // A new length on a paused timer keeps it paused, with that length (decision 1407).
        book.pause(&id, Timestamp(210_000)).unwrap();
        let edit = TimerEdit {
            duration_ms: Some(45_000),
            ..TimerEdit::default()
        };
        book.edit(&id, &edit, Timestamp(220_000), &cal).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Paused);
        assert_eq!(book.timers[0].remaining_ms, Some(45_000));
        assert_eq!(book.timers[0].next_due_at, None);

        // An alarm and a reminder have none of these.
        let alarm = book
            .set(
                &actor(),
                new(TimerKind::Alarm, Some(480), None),
                Timestamp(0),
                &cal,
            )
            .unwrap();
        assert!(book.pause(&alarm.id, Timestamp(1)).is_err());
        assert!(book.extend(&alarm.id, Timestamp(1)).is_err());
        assert!(book.restart(&alarm.id, Timestamp(1)).is_err());
        // A new time of day works out the next due time again.
        let edit = TimerEdit {
            minute_of_day: Some(540),
            ..TimerEdit::default()
        };
        book.edit(&alarm.id, &edit, Timestamp(0), &cal).unwrap();
        let alarm_now = book.timers.iter().find(|t| t.id == alarm.id).unwrap();
        assert_eq!(alarm_now.next_due_at, Some(Timestamp(540 * 60_000)));
    }

    #[test]
    fn a_repeating_alarm_left_ringing_rings_again_at_its_next_due() {
        use crate::notifications::schedule::Weekday::*;
        let cal = FixedOffsetCalendar { offset_minutes: 0 };
        let mut book = book();
        let new = NewTimer {
            kind: TimerKind::Alarm,
            label: String::new(),
            duration_ms: None,
            minute_of_day: Some(480),
            repeat_days: vec![
                Monday, Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday,
            ],
            ring_on: None,
        };
        let id = book.set(&actor(), new, Timestamp(0), &cal).unwrap().id;
        let first = Timestamp(480 * 60_000);
        let second = Timestamp(first.0 + 86_400_000);
        let third = Timestamp(second.0 + 86_400_000);
        assert_eq!(book.due(first).len(), 1);
        // It rings, and its next repeat is set at once.
        let next = next_repeat_after(&book.timers[0], first, &cal);
        assert_eq!(next, Some(second));
        rang_timer(&mut book.timers[0], first, next).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Ringing);
        assert_eq!(book.timers[0].next_due_at, Some(second));
        // Nobody stops it: a day later it is due, and rings again.
        assert!(book.due(Timestamp(second.0 - 1)).is_empty());
        assert_eq!(book.due(second).len(), 1);
        let next = next_repeat_after(&book.timers[0], second, &cal);
        rang_timer(&mut book.timers[0], second, next).unwrap();
        assert_eq!(book.timers[0].next_due_at, Some(third));
        // A hand edit of the time while it rings works out its next due again.
        let edit = TimerEdit {
            minute_of_day: Some(420),
            ..TimerEdit::default()
        };
        book.edit(&id, &edit, Timestamp(second.0 + 1_000), &cal)
            .unwrap();
        let moved = Timestamp(second.0 + 23 * 3_600_000);
        assert_eq!(book.timers[0].state, TimerState::Ringing);
        assert_eq!(book.timers[0].next_due_at, Some(moved));
        // Stopping it keeps the next repeat.
        book.stop(&id, Timestamp(second.0 + 2_000), &cal).unwrap();
        assert_eq!(book.timers[0].state, TimerState::Running);
        assert_eq!(book.timers[0].next_due_at, Some(moved));
    }
}
