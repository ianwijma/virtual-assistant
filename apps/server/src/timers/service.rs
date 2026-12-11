//! The timer service: the book, joined to the clock, the directory and the notifications.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use heem_core::notifications::{
    Directory, LocalCalendar, NotificationSender, SendRequest, SendTarget,
};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::ports::permission::Actor;
use heem_core::timers::book::next_repeat_after;
use heem_core::timers::events::{
    TimerEvent, cancelled_event, log_of, rang_event, set_payload, stopped_event, timer_key,
};
use heem_core::timers::{
    NewTimer, RingPlan, RingRecord, Timer, TimerBook, TimerError, TimerId, TimerKind, Timers,
    plan_ring,
};
use heem_protocol::Envelope;
use heem_protocol::ids::{DeviceId, LogId, PersonId, Timestamp};
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationId, NotificationKind, TimerRing,
};
use heem_protocol::timers::{TimerExtended, TimerRestarted, TimerStopped};

use super::store::{RecordContext, SqliteTimerStore};
use crate::db::Database;
use crate::identity::secrets::new_id;

/// Timers for the server: one book, and the glue around it.
///
/// The book is locked only for short steps, never across a send.
pub struct TimerService {
    book: Mutex<TimerBook>,
    store: SqliteTimerStore,
    clock: Arc<dyn Clock>,
    directory: Arc<dyn Directory>,
    calendar: Arc<dyn LocalCalendar>,
    notifications: Arc<dyn NotificationSender>,
    ticking: AtomicBool,
}

impl TimerService {
    /// A service with the timers saved in the database.
    ///
    /// Nobody is connected yet: call `device_connected` for each device that is.
    pub fn new(
        db: Database,
        clock: Arc<dyn Clock>,
        directory: Arc<dyn Directory>,
        calendar: Arc<dyn LocalCalendar>,
        notifications: Arc<dyn NotificationSender>,
    ) -> Result<Self, PortError> {
        let store = SqliteTimerStore::new(db);
        let records = store.load()?;
        Ok(Self {
            book: Mutex::new(TimerBook::restore(Box::new(new_id), records)),
            store,
            clock,
            directory,
            calendar,
            notifications,
            ticking: AtomicBool::new(false),
        })
    }

    /// Read the book again from the tables. The tables are the truth: this runs after
    /// every change, committed or refused. A failure is logged: the server goes on with
    /// what it has in memory.
    fn refresh(&self) {
        match self.store.load() {
            Ok(records) => self.book.lock().unwrap().reload(records),
            Err(error) => tracing::error!("cannot read the timers: {error}"),
        }
    }

    fn context(&self) -> (Timestamp, &dyn LocalCalendar) {
        (self.clock.now(), self.calendar.as_ref())
    }

    /// Write events of one log with the table changes they make, in one transaction,
    /// then bring the book up to date.
    fn write(
        &self,
        log: &LogId,
        events: Vec<NewEvent>,
        rings: &[RingRecord],
    ) -> Result<Appended, PortError> {
        let (now, calendar) = self.context();
        let result = self
            .store
            .record_all(log, events, rings, &RecordContext { now, calendar });
        self.refresh();
        result
    }

    /// A change a device pushed: write it, as the event log asks.
    pub fn record(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        self.write(log, vec![event], &[])
    }

    /// [`Self::record`], then settle the open rings the change makes moot. Called by the
    /// [`TimersEventLog`](super::TimersEventLog) (decision 1381):
    /// - a `timer.rang` the device made: a ring the server queued for that due is settled
    ///   and its queued deliveries are dropped, and no second `timer.rang` is written. When
    ///   the server has no ring for that due yet, the device's one is recorded and the tick
    ///   never rings that due;
    /// - `+1 minute`, a restart and a stop: the open rings of the timer are settled, once,
    ///   when the change is stored. A resend answered as a duplicate settles nothing again.
    ///   Settling a ring does not stop the timer: it stays ringing until a stop arrives.
    pub async fn accept(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        let pushing_device = event.device.clone().filter(|_| event.change.is_some());
        let parsed = TimerEvent::parse(&event.kind, &event.data);
        let result = self.record(log, event)?;
        let stored = matches!(result, Appended::Stored(_));
        let duplicate = matches!(result, Appended::Duplicate(_));
        if let Some(device) = pushing_device {
            match parsed {
                // A duplicate ring still settles: the server may have rung first.
                Some(TimerEvent::Rang(rang)) if stored || duplicate => {
                    self.settle_rings(&device, &rang.timer_id.0, Some(rang.due_at))
                        .await;
                }
                // A resent change answered as a duplicate has settled its rings already.
                Some(
                    TimerEvent::Extended(TimerExtended { timer_id, .. })
                    | TimerEvent::Restarted(TimerRestarted { timer_id, .. })
                    | TimerEvent::Stopped(TimerStopped { timer_id, .. }),
                ) if stored => {
                    self.settle_rings(&device, &timer_id.0, None).await;
                }
                _ => {}
            }
        }
        Ok(result)
    }

    /// Settle the ring notifications of a timer, for one due time or all. `timer_id` may
    /// still be a temporary id `device` made.
    async fn settle_rings(&self, device: &DeviceId, timer_id: &str, due_at: Option<Timestamp>) {
        let id = match self.store.real_id(device, timer_id) {
            Ok(id) => TimerId(id),
            Err(error) => {
                tracing::error!("cannot settle the rings of timer {timer_id}: {error}");
                return;
            }
        };
        let open = self.book.lock().unwrap().ring_notifications(&id, due_at);
        for notification in open {
            if let Err(error) = self.notifications.settle(&notification).await {
                tracing::error!("cannot settle a ring of timer {}: {error}", id.0);
            }
        }
    }

    /// A device connected.
    pub fn device_connected(&self, device: &DeviceId) {
        self.book.lock().unwrap().device_connected(device);
    }

    /// A device disconnected.
    pub fn device_disconnected(&self, device: &DeviceId) {
        self.book.lock().unwrap().device_disconnected(device);
    }

    /// Watch a message from a device. An acknowledged ring stops its timer,
    /// from any device, once the notification hub accepted the acknowledge
    /// (`hub_accepted`). Never consumes the message. Returns whether it wrote the stop, so
    /// the caller can wake the devices.
    pub fn handle(&self, envelope: &Envelope, hub_accepted: bool) -> bool {
        if !hub_accepted {
            return false;
        }
        let Some(Ok(acted)) = envelope.decode::<NotificationActed>() else {
            return false;
        };
        if !matches!(acted.action, NotificationAction::Acknowledge) {
            return false;
        }
        let (now, calendar) = self.context();
        let stopped = {
            let mut book = self.book.lock().unwrap();
            book.acknowledged(&acted.notification_id, now, calendar)
                .and_then(|(id, next)| book.get(&id).map(|timer| (timer, next)))
        };
        let Some((timer, next_due_at)) = stopped else {
            return false;
        };
        let event = server_event(None, &stopped_event(&timer.id, next_due_at), &timer);
        match self.write(&log_of(&timer), vec![event], &[]) {
            Ok(Appended::Stored(_)) => true,
            Ok(_) => false,
            Err(error) => {
                tracing::error!("cannot stop timer {}: {error}", timer.id.0);
                false
            }
        }
    }

    /// Let time pass: ring what is due. The server calls this about once a second.
    /// Returns whether it wrote events, so the caller can wake the devices.
    pub async fn tick(&self) -> bool {
        // A tick that overlaps another would ring the same timers twice.
        if self
            .ticking
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return false;
        }
        let _guard = TickGuard(&self.ticking);
        let now = self.clock.now();
        let plans: Vec<(Timer, RingPlan)> = {
            let book = self.book.lock().unwrap();
            book.due(now)
                .into_iter()
                .map(|timer| {
                    let plan = plan_ring(&timer, book.connected(), self.directory.as_ref());
                    (timer, plan)
                })
                .collect()
        };
        let mut wrote = false;
        for (timer, plan) in plans {
            let actor = Actor {
                device: timer.set_on.clone(),
                person: timer.set_by.clone(),
                role: None,
            };
            let (title, body, kind) = words(&timer);
            let targets: Vec<(SendTarget, Option<DeviceId>)> = match plan {
                RingPlan::Devices(devices) => devices
                    .into_iter()
                    .map(|device| (SendTarget::Device(device.0.clone()), Some(device)))
                    .collect(),
                RingPlan::Person(person) => vec![(SendTarget::Person(person.0), None)],
            };
            if targets.is_empty() {
                continue;
            }
            // The ring is written first, with the ids of the notifications it will send, so
            // the next tick does not ring this due again. If the server stops before the
            // send, the tick after the restart sends it (`resend_unsent_rings`).
            let due_at = timer.next_due_at.unwrap_or(now);
            let rings: Vec<RingRecord> = targets
                .iter()
                .map(|(_, device)| RingRecord {
                    timer_id: timer.id.clone(),
                    notification_id: NotificationId(new_id()),
                    device: device.clone(),
                    rang_at: now,
                    due_at,
                })
                .collect();
            // A reminder is never acknowledged: it is over, or on to its next repeat, as
            // soon as it rang.
            let mut events = vec![server_event(None, &rang_event(&timer, due_at, now), &timer)];
            if timer.kind == TimerKind::Reminder {
                let next = next_repeat_after(&timer, now, self.calendar.as_ref());
                events.push(server_event(None, &stopped_event(&timer.id, next), &timer));
            }
            match self.write(&log_of(&timer), events, &rings) {
                Ok(Appended::Stored(_)) => wrote = true,
                Ok(other) => {
                    // A device rang it meanwhile (decision 1381): nothing is sent.
                    tracing::warn!("timer {} rang, not recorded: {other:?}", timer.id.0);
                    continue;
                }
                Err(error) => {
                    tracing::error!("cannot record timer {}: {error}", timer.id.0);
                    continue;
                }
            }
            for ((target, _), ring) in targets.into_iter().zip(rings) {
                let request = SendRequest {
                    target,
                    title: title.clone(),
                    body: body.clone(),
                    announcement: false,
                    kind,
                    timer_ring: Some(TimerRing {
                        timer_id: heem_protocol::ids::TimerId(timer.id.0.clone()),
                        due_at,
                    }),
                    notification_id: Some(ring.notification_id),
                };
                // The ring stays written when the send fails: it is not rung twice, and the
                // next tick sends it again (`resend_unsent_rings`).
                if let Err(error) = self.notifications.send(&actor, request).await {
                    tracing::error!("cannot send the ring of timer {}: {error}", timer.id.0);
                }
            }
        }
        self.resend_unsent_rings().await;
        wrote
    }

    /// A ring is written before it is sent. When the send failed, or the server stopped
    /// between the two, the timer stays ringing with no notification: send it again, with
    /// the id the ring row holds, so a repeat creates nothing twice (decisions 1176, 1182).
    /// Runs on every tick, so also after a restart.
    async fn resend_unsent_rings(&self) {
        let open = self.book.lock().unwrap().open_rings();
        for (timer, ring) in open {
            if self.notifications.has_notification(&ring.notification_id) {
                continue;
            }
            let Some(device) = &ring.device else {
                continue;
            };
            let actor = Actor {
                device: timer.set_on.clone(),
                person: timer.set_by.clone(),
                role: None,
            };
            let (title, body, kind) = words(&timer);
            let request = SendRequest {
                target: SendTarget::Device(device.0.clone()),
                title,
                body,
                announcement: false,
                kind,
                timer_ring: Some(TimerRing {
                    timer_id: heem_protocol::ids::TimerId(timer.id.0.clone()),
                    due_at: ring.due_at,
                }),
                notification_id: Some(ring.notification_id.clone()),
            };
            if let Err(error) = self.notifications.send(&actor, request).await {
                tracing::error!("cannot send the ring of timer {}: {error}", timer.id.0);
            }
        }
    }
}

/// An event made on the server: no change id, no version.
fn server_event(by: Option<PersonId>, event: &TimerEvent, timer: &Timer) -> NewEvent {
    NewEvent {
        change: None,
        kind: event.kind().to_owned(),
        record_key: Some(timer_key(&timer.id.0)),
        based_on: None,
        by,
        device: None,
        data: event.data(),
    }
}

/// Clears the ticking flag when a tick ends, however it ends.
struct TickGuard<'a>(&'a AtomicBool);

impl Drop for TickGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// The title, the body and the notification kind of a ring.
fn words(timer: &Timer) -> (String, String, NotificationKind) {
    let (name, kind) = match timer.kind {
        TimerKind::Timer => ("Timer", NotificationKind::Timer),
        TimerKind::Alarm => ("Alarm", NotificationKind::Timer),
        TimerKind::Reminder => ("Reminder", NotificationKind::Reminder),
    };
    let title = if timer.label.is_empty() {
        name.to_owned()
    } else {
        timer.label.clone()
    };
    let body = match (timer.kind, timer.minute_of_day) {
        (TimerKind::Timer, _) => "Time is up".to_owned(),
        (TimerKind::Alarm, Some(minute)) => format!("{:02}:{:02}", minute / 60, minute % 60),
        _ => timer.label.clone(),
    };
    (title, body, kind)
}

fn port_error(error: TimerError) -> PortError {
    match error {
        TimerError::NotFound => PortError::not_found(error.to_string()),
        TimerError::Invalid(_) => PortError::refused(error.to_string()),
    }
}

#[async_trait::async_trait]
impl Timers for TimerService {
    async fn set(&self, actor: &Actor, mut new: NewTimer) -> Result<Timer, PortError> {
        if let Some(name) = new.ring_on.take() {
            let device = self.directory.find_device(&name.0).ok_or_else(|| {
                PortError::not_found(format!("there is no device called {}", name.0))
            })?;
            new.ring_on = Some(device);
        }
        let now = self.clock.now();
        let timer = self
            .book
            .lock()
            .unwrap()
            .set(actor, new, now, self.calendar.as_ref())
            .map_err(port_error)?;
        let event = server_event(
            actor.person.clone(),
            &TimerEvent::Set(set_payload(&timer, None)),
            &timer,
        );
        match self.write(&log_of(&timer), vec![event], &[])? {
            Appended::Stored(_) | Appended::Duplicate(_) => Ok(timer),
            Appended::Refused { .. } => Err(PortError::refused("the timer could not be saved")),
        }
    }

    async fn list(&self, actor: &Actor) -> Result<Vec<Timer>, PortError> {
        Ok(self.book.lock().unwrap().list(actor.person.as_ref()))
    }

    async fn cancel(&self, actor: &Actor, id: &TimerId) -> Result<(), PortError> {
        let timer = {
            let mut book = self.book.lock().unwrap();
            let timer = book.get(id);
            book.cancel(id, actor.person.as_ref()).map_err(port_error)?;
            timer.ok_or_else(|| PortError::not_found("no such timer"))?
        };
        let event = server_event(actor.person.clone(), &cancelled_event(id), &timer);
        match self.write(&log_of(&timer), vec![event], &[])? {
            Appended::Stored(_) | Appended::Duplicate(_) => Ok(()),
            Appended::Refused { .. } => Err(PortError::refused("the timer could not be cancelled")),
        }
    }
}
