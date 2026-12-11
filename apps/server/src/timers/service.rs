//! The timer service: the book, joined to the clock, the directory and the notifications.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use heem_core::notifications::{
    Directory, LocalCalendar, NotificationSender, SendRequest, SendTarget,
};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::Actor;
use heem_core::timers::{
    NewTimer, RingPlan, RingRecord, Timer, TimerBook, TimerError, TimerId, TimerKind, Timers,
    plan_ring,
};
use heem_protocol::Envelope;
use heem_protocol::ids::DeviceId;
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationKind, TimerRing,
};

use super::store::SqliteTimerStore;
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

    /// Save the book. Called with the book locked, after a change. A failure is
    /// logged: the server goes on with what it has in memory.
    fn save(&self, book: &TimerBook) {
        if let Err(error) = self.store.save(&book.export()) {
            tracing::error!("cannot save the timers: {error}");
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
    /// (`hub_accepted`). Never consumes the message.
    pub fn handle(&self, envelope: &Envelope, hub_accepted: bool) {
        if !hub_accepted {
            return;
        }
        let Some(Ok(acted)) = envelope.decode::<NotificationActed>() else {
            return;
        };
        if !matches!(acted.action, NotificationAction::Acknowledge) {
            return;
        }
        let mut book = self.book.lock().unwrap();
        if book.acknowledged(&acted.notification_id).is_some() {
            self.save(&book);
        }
    }

    /// Let time pass: ring what is due. The server calls this about once a second.
    pub async fn tick(&self) {
        // A tick that overlaps another would ring the same timers twice.
        if self
            .ticking
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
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
            let mut rings = Vec::new();
            for (target, device) in targets {
                let request = SendRequest {
                    target,
                    title: title.clone(),
                    body: body.clone(),
                    announcement: false,
                    kind,
                    timer_ring: Some(TimerRing {
                        timer_id: heem_protocol::ids::TimerId(timer.id.0.clone()),
                        due_at: timer.next_due_at.unwrap_or(now),
                    }),
                };
                match self.notifications.send(&actor, request).await {
                    Ok(notification_id) => rings.push(RingRecord {
                        timer_id: timer.id.clone(),
                        notification_id,
                        device,
                        rang_at: now,
                    }),
                    Err(error) => tracing::error!("cannot ring timer {}: {error}", timer.id.0),
                }
            }
            if rings.is_empty() {
                // Nothing was sent: it stays due and the next tick tries again.
                continue;
            }
            let mut book = self.book.lock().unwrap();
            book.rang(&timer.id, rings, now, self.calendar.as_ref());
            self.save(&book);
        }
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
        let mut book = self.book.lock().unwrap();
        let timer = book
            .set(actor, new, now, self.calendar.as_ref())
            .map_err(port_error)?;
        self.save(&book);
        Ok(timer)
    }

    async fn list(&self, actor: &Actor) -> Result<Vec<Timer>, PortError> {
        Ok(self.book.lock().unwrap().list(actor.person.as_ref()))
    }

    async fn cancel(&self, actor: &Actor, id: &TimerId) -> Result<(), PortError> {
        let mut book = self.book.lock().unwrap();
        book.cancel(id, actor.person.as_ref()).map_err(port_error)?;
        self.save(&book);
        Ok(())
    }
}
