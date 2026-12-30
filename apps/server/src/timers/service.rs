//! The timer service: the book, joined to the clock, the directory and the notifications.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use heem_core::notifications::{
    Directory, LocalCalendar, NotificationSender, SendRequest, SendTarget, device_meant,
};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::ports::permission::Actor;
use heem_core::timers::{
    DeviceRingRecord, DeviceSnoozeRecord, Forgotten, NewTimer, NoOwnCopies, OnSilence, RingPlan,
    RingRecord, SNOOZE_MS, Timer, TimerBook, TimerCopyHolders, TimerEdit, TimerError, TimerId,
    TimerKind, TimerState, Timers, plan_ring, timer_changed_payload, timer_from_set, timer_key,
    timer_set_payload,
};
use heem_protocol::Envelope;
use heem_protocol::calendar_date::CalendarDate;
use heem_protocol::ids::{DeviceId, LogId, PersonId, Timestamp, Version};
use heem_protocol::notifications::TimerRingRef;
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationId, NotificationKind,
};
use heem_protocol::timers::{
    self as wire, TIMER_CANCELLED, TIMER_CHANGED, TIMER_EXTENDED, TIMER_PAUSED, TIMER_RANG,
    TIMER_RANG_AFTER_SNOOZE, TIMER_RANG_ON_DEVICE, TIMER_RESTARTED, TIMER_RESUMED, TIMER_SET,
    TIMER_SNOOZED_ON_DEVICE, TIMER_STOPPED, TimerCancelled, TimerRang, TimerRangAfterSnooze,
    TimerRangOnDevice, TimerSet, TimerSnoozedOnDevice, TimerStopped,
};
use serde::Serialize;

use super::copies::RingSettler;
use super::edits::Edit;
use super::running_items::RunningTimerItems;
use super::store::SqliteTimerStore;
use rusqlite::Transaction;

use crate::bootstrap::HouseholdCalendar;
use crate::connection::Registry;
use crate::db::Database;
use crate::identity::secrets::new_id;
use crate::notifications::RingSiblings;

/// How long after a start the server holds back the occurrences that fell due
/// while it was down, in milliseconds.
///
/// A device that rang one from its own copy reports it when it reconnects, and
/// the server then does not ring it again. The 30 seconds are decided
/// (decision 1390).
pub const RESTART_WAIT_MS: i64 = 30_000;

/// How long an acknowledgment that came before its ring was recorded is
/// remembered, in milliseconds.
const EARLY_ACK_MS: i64 = 60_000;

/// How often the server looks for finished timers to delete, in milliseconds:
/// once an hour.
const FORGET_EVERY_MS: i64 = 3_600_000;

/// The events of one change, each with the log it belongs to.
type Events = Vec<(LogId, NewEvent)>;

/// One occurrence of a timer: the timer and the time it was due.
type Occurrence = (TimerId, Timestamp);

/// How a device's change is based on the record it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Based {
    /// On the record as it is, or on one that the device's own earlier changes
    /// moved on from: its due times and time left stand.
    OnCurrent,
    /// On a record that the device's own ring report moved on from: its due
    /// times and time left are from before that ring.
    BeforeOwnRing,
    /// On a record that something else changed since.
    Stale,
}

/// An occurrence whose ring notifications are being sent, and what happened
/// to it meanwhile.
#[derive(Clone, Copy, Debug, Default)]
struct InFlight {
    /// A device's report or a stop settled the occurrence during the send.
    settled: bool,
    /// The timer was cancelled during the send.
    cancelled: bool,
}

/// What a stored device change did to the occurrences a tick may be sending.
enum FlightMark {
    /// A report or a stop settled this occurrence.
    Settled(Occurrence),
    /// The timer was cancelled: every occurrence of it.
    Cancelled(TimerId),
}

/// An occurrence to ring now: its time has come, or a snooze of it that a
/// device kept has ended.
struct DueRing {
    timer_id: TimerId,
    /// The occurrence: the time the timer was due.
    due_at: Timestamp,
    /// When the snooze ended. None for a first ring.
    snoozed_until: Option<Timestamp>,
    /// The moment from which its device has time to report that it rings: when it
    /// had to ring, or when the server heard of a snooze that was over by then.
    reports_from: Timestamp,
}

impl DueRing {
    /// The timer, while it still waits for this ring.
    fn waiting_timer<'a>(&self, book: &'a TimerBook) -> Option<&'a Timer> {
        book.get(&self.timer_id)
            .filter(|timer| match self.snoozed_until {
                Some(until) => {
                    book.device_snoozed_until(&self.timer_id, self.due_at) == Some(until)
                }
                None => {
                    timer.next_due_at == Some(self.due_at)
                        && !book.device_ring_reported(&self.timer_id, self.due_at)
                }
            })
    }
}

/// What a tick does with an occurrence to ring.
enum Claim {
    /// Nothing now: it is over, or the device rings it and reports it.
    Leave,
    /// These notifications of the occurrence are open already, on other devices
    /// that can ring them.
    RingsElsewhere(Vec<NotificationId>),
    /// Send it. The occurrence is in `in_flight` until its rings are recorded.
    Send(Box<Timer>, RingPlan),
}

/// Timers for the server: one book, and the glue around it.
///
/// The book is locked only for short steps, never across a send. The lock
/// order is always `book`, then `in_flight` or `early_acks`; neither is held
/// across an await, nor while the notification service or the settler is called.
///
/// The registry of the live connections comes before the book: it calls
/// `device_disconnected` while it is locked. So nothing here asks the registry,
/// wakes the connections or calls `can_ring_now` while the book is locked.
pub struct TimerService {
    book: Mutex<TimerBook>,
    /// The occurrences a tick is sending rings for.
    in_flight: Mutex<HashMap<Occurrence, InFlight>>,
    /// Acknowledged notifications that had no ring record yet, with when the
    /// acknowledgment came.
    early_acks: Mutex<HashMap<NotificationId, Timestamp>>,
    store: SqliteTimerStore,
    clock: Arc<dyn Clock>,
    directory: Arc<dyn Directory>,
    calendar: Arc<dyn LocalCalendar>,
    notifications: Arc<dyn NotificationSender>,
    copies: Arc<dyn TimerCopyHolders>,
    /// The live connections, woken when the assistant's tools store a timer
    /// change, so the followers (a desk that rings from its own copy) read it now.
    connections: Option<Arc<Registry>>,
    settler: Option<Arc<dyn RingSettler>>,
    /// Posts the "being worked on" item of a running timer, when set.
    running_items: Option<Arc<dyn RunningTimerItems>>,
    /// The item of each running timer that has one.
    posted_items: Mutex<HashMap<TimerId, NotificationId>>,
    /// Occurrences whose every send failed: how often, and the earliest next try.
    send_failures: Mutex<HashMap<Occurrence, (u32, Timestamp)>>,
    started_at: Timestamp,
    ticking: AtomicBool,
    /// Whether the first tick has put the notifications in step with the
    /// book, after a stop that may have ended halfway.
    caught_up: AtomicBool,
    /// When to look for finished timers to delete again. Kept in memory: after
    /// a restart it looks at once.
    forget_next: Mutex<Timestamp>,
    /// The time zone the due times were worked out in, as saved. Locked before
    /// the book.
    applied_zone: Mutex<Option<String>>,
}

/// A `timer.*` event of the server's own, on the timer's record.
fn event(kind: &str, timer: &TimerId, by: Option<PersonId>, payload: &impl Serialize) -> NewEvent {
    NewEvent {
        change: None,
        kind: kind.to_owned(),
        record_key: Some(timer_key(timer)),
        based_on: None,
        creates_record: false,
        by,
        data: serde_json::to_value(payload).expect("a timer payload is JSON"),
    }
}

fn wire_id(id: &TimerId) -> heem_protocol::ids::TimerId {
    heem_protocol::ids::TimerId(id.0.clone())
}

/// Whether the id is a UUID in lowercase hyphenated form.
fn is_uuid(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    groups.len() == 5
        && groups.iter().zip([8, 4, 4, 4, 12]).all(|(group, len)| {
            group.len() == len && group.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
        })
}

/// A change that does not fit the timers: nothing is written.
fn invalid() -> Appended {
    Appended::Refused {
        current: None,
        version: Version(0),
    }
}

impl TimerService {
    /// A service with the timers saved in the database.
    ///
    /// Nobody is connected yet: call `device_connected` for each device that is.
    /// No device holds its own copy and no ring is settled on a device's report
    /// until `with_own_copies` and `with_settler` say so.
    pub fn new(
        db: Database,
        clock: Arc<dyn Clock>,
        directory: Arc<dyn Directory>,
        calendar: Arc<dyn LocalCalendar>,
        notifications: Arc<dyn NotificationSender>,
    ) -> Result<Self, PortError> {
        let store = SqliteTimerStore::new(db, clock.clone());
        let records = store.load()?;
        let posted_items = store.load_running_items()?.into_iter().collect();
        let applied_zone = store.load_time_zone()?;
        Ok(Self {
            applied_zone: Mutex::new(applied_zone),
            book: Mutex::new(TimerBook::restore(Box::new(new_id), records)),
            in_flight: Mutex::new(HashMap::new()),
            early_acks: Mutex::new(HashMap::new()),
            store,
            started_at: clock.now(),
            clock,
            directory,
            calendar,
            notifications,
            copies: Arc::new(NoOwnCopies),
            connections: None,
            settler: None,
            running_items: None,
            posted_items: Mutex::new(posted_items),
            send_failures: Mutex::new(HashMap::new()),
            ticking: AtomicBool::new(false),
            caught_up: AtomicBool::new(false),
            forget_next: Mutex::new(Timestamp(0)),
        })
    }

    /// Say how to show a running timer as a "being worked on" item.
    pub fn with_running_items(mut self, running_items: Arc<dyn RunningTimerItems>) -> Self {
        self.running_items = Some(running_items);
        self
    }

    /// Say which devices hold their own copy: no ring is queued for them.
    pub fn with_own_copies(mut self, copies: Arc<dyn TimerCopyHolders>) -> Self {
        self.copies = copies;
        self
    }

    /// Wake these connections after the assistant sets or cancels a timer.
    pub fn with_connections(mut self, connections: Arc<Registry>) -> Self {
        self.connections = Some(connections);
        self
    }

    /// Say how to settle a ring a device already rang itself.
    pub fn with_settler(mut self, settler: Arc<dyn RingSettler>) -> Self {
        self.settler = Some(settler);
        self
    }

    /// Save a changed copy of the book and its events in one transaction, and
    /// make the copy the live book only when the log stored every event and the
    /// commit succeeded. On a database error the live book stays as it was.
    /// Called with the live book locked.
    fn commit(
        &self,
        live: &mut TimerBook,
        changed: TimerBook,
        events: &Events,
    ) -> Result<Vec<Appended>, PortError> {
        self.commit_from(None, live, changed, events)
    }

    /// [`Self::commit`] for events a device pushed: the log remembers which
    /// device pushed them.
    fn commit_from(
        &self,
        pushed_by: Option<&DeviceId>,
        live: &mut TimerBook,
        mut changed: TimerBook,
        events: &Events,
    ) -> Result<Vec<Appended>, PortError> {
        changed.note_finished(self.clock.now());
        let appended = self
            .store
            .save(&changed.export(), events, pushed_by)
            .inspect_err(|error| {
                tracing::error!("cannot save the timers: {error}");
            })?;
        if appended
            .iter()
            .all(|appended| matches!(appended, Appended::Stored(_)))
        {
            *live = changed;
        }
        Ok(appended)
    }

    /// Every timer, alarm and reminder, whoever set it and whatever its state.
    /// Private reminders are included: no visibility filter. Only the admin
    /// read may use this. Soonest first, those that will not ring again last.
    pub fn household_timers(&self) -> Vec<Timer> {
        let mut timers = self.book.lock().unwrap().export().timers;
        timers.sort_by(|a, b| {
            let key = |t: &Timer| (t.next_due_at.is_none(), t.next_due_at, t.id.clone());
            key(a).cmp(&key(b))
        });
        timers
    }

    /// One timer as the book holds it, whatever its state.
    /// With the version its record has now and the server's time, all read
    /// under the book lock, which `device_change` holds while it writes, so the
    /// timer and the version always belong together.
    pub(super) fn book_timer_and_version(
        &self,
        id: &TimerId,
    ) -> Result<Option<(Timer, Version, Timestamp)>, PortError> {
        let book = self.book.lock().unwrap();
        let Some(timer) = book.get(id).cloned() else {
            return Ok(None);
        };
        let state = self
            .store
            .record_state(&timer.log(), None, &timer_key(id))?;
        Ok(Some((timer, state.version, self.clock.now())))
    }

    /// The rings that were sent: which timer, occurrence and device each
    /// notification carries. A due reminder or timer is sent once for each device.
    pub fn rings(&self) -> Vec<RingRecord> {
        self.book.lock().unwrap().export().rings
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
    /// (`hub_accepted`). Never consumes the message. True when a stop was
    /// stored, so the caller wakes the followers.
    pub fn handle(&self, envelope: &Envelope, hub_accepted: bool) -> bool {
        let Some(Ok(acted)) = envelope.decode::<NotificationActed>() else {
            return false;
        };
        if !hub_accepted {
            return false;
        }
        if !matches!(acted.action, NotificationAction::Acknowledge) {
            return false;
        }
        let now = self.clock.now();
        let mut live = self.book.lock().unwrap();
        if !live.has_ring(&acted.notification_id) {
            // The ring may still be on its way to its record: the tick applies
            // the acknowledgment when it records the ring. Nothing is stored yet.
            self.early_acks
                .lock()
                .unwrap()
                .insert(acted.notification_id, now);
            return false;
        }
        let mut book = live.clone();
        let mut events = Events::new();
        // The hub refused one from before a snooze. A device may have snoozed
        // its own ring meanwhile: the moment tells it that its snooze stays.
        let acted_at = acted.acted_at.map_or(now, |at| at.min(now));
        let Some(others) = acknowledge_in(&mut book, &acted.notification_id, acted_at, &mut events)
        else {
            return false;
        };
        // A failure is logged by `commit`, and the book stays as it was.
        let appended = self.commit(&mut live, book, &events);
        drop(live);
        // The other rings of the occurrence are settled in the hub, with the
        // book unlocked.
        if appended.is_ok() {
            self.settle(&others);
        }
        appended.is_ok_and(|appended| any_stored(&appended))
    }

    /// The open rings that a device's report of a ring, or a person's stop, is
    /// not about: they are snoozed, or came back from a snooze.
    ///
    /// For a report that is every snoozed one. A ring from before this server
    /// started may be one that came back, so it stays too: ringing on is better
    /// than silence. For a stop it is what was snoozed after Stop was pressed.
    /// Asked of the hub before the book is locked for the change.
    fn snoozed_rings_beside(&self, event: &NewEvent) -> Vec<NotificationId> {
        let Some(settler) = &self.settler else {
            return Vec::new();
        };
        let (timer_id, due_at, stopped_at) = match event.kind.as_str() {
            TIMER_RANG_ON_DEVICE => {
                match serde_json::from_value::<TimerRangOnDevice>(event.data.clone()) {
                    Ok(rang) => (rang.timer_id, rang.due_at, None),
                    Err(_) => return Vec::new(),
                }
            }
            TIMER_RANG_AFTER_SNOOZE => {
                match serde_json::from_value::<TimerRangAfterSnooze>(event.data.clone()) {
                    Ok(rang) => (rang.timer_id, rang.due_at, None),
                    Err(_) => return Vec::new(),
                }
            }
            TIMER_STOPPED => match serde_json::from_value::<TimerStopped>(event.data.clone()) {
                Ok(TimerStopped {
                    timer_id,
                    due_at,
                    stopped_at: Some(stopped_at),
                    ..
                }) => (timer_id, due_at, Some(stopped_at)),
                // Just now: after every snooze.
                _ => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        self.rings()
            .into_iter()
            .filter(|ring| {
                ring.timer_id.0 == timer_id.0 && ring.due_at == due_at && ring.settled_at.is_none()
            })
            .filter(|ring| {
                let snoozed_at = settler.snoozed_at(&ring.notification_id);
                match stopped_at {
                    None => ring.rang_at < self.started_at || snoozed_at.is_some(),
                    Some(stopped_at) => snoozed_at.is_some_and(|at| at > stopped_at),
                }
            })
            .map(|ring| ring.notification_id)
            .collect()
    }

    /// Whether `pusher` may tell of a ring or snooze of its own copy that names
    /// `named`: only of a timer or alarm, and only the device it rings on.
    fn rings_from_own_copy(&self, timer: &Timer, named: &DeviceId, pusher: &DeviceId) -> bool {
        timer.kind != TimerKind::Reminder
            && named == pusher
            && named == timer.rings_on()
            && self.copies.holds_own_copy(named)
    }

    /// A change `device` pushed for a timer, such as `timer.set`,
    /// `timer.rang_on_device` or `timer.stopped`. It is applied to the book and
    /// written to the log in one transaction.
    ///
    /// A resend is answered as a duplicate. A stale, unknown or unfitting change
    /// is refused, with the timer as it stands, and nothing is written.
    pub(super) fn device_change(
        &self,
        device: &DeviceId,
        log: &LogId,
        mut event: NewEvent,
    ) -> Result<Appended, PortError> {
        let Some(record_key) = event.record_key.clone() else {
            return Ok(invalid());
        };
        let snoozed = self.snoozed_rings_beside(&event);
        // The version is read under the book lock, and the log checks it again
        // in the transaction that writes the change.
        let mut live = self.book.lock().unwrap();
        let state = self
            .store
            .record_state(log, event.change.as_ref(), &record_key)?;
        if let Some(seq) = state.resend {
            return Ok(Appended::Duplicate(seq));
        }
        let now = self.clock.now();
        let mut book = live.clone();
        let mut settle = Vec::new();
        let mut events = vec![];
        // What a ring being sent for this timer learns when the change is stored.
        let mut mark = None;
        // The rings to snooze, and until when, once a device's snooze is stored.
        let mut snooze: Option<(Vec<NotificationId>, Timestamp)> = None;
        match event.kind.as_str() {
            TIMER_SET => {
                let Ok(set) = serde_json::from_value::<TimerSet>(event.data.clone()) else {
                    return Ok(invalid());
                };
                let id = TimerId(set.timer_id.0.clone());
                if record_key != timer_key(&id) || !is_uuid(&id.0) {
                    return Ok(invalid());
                }
                if let Some(existing) = book.get(&id) {
                    // Only what the sender may see is shown back.
                    let current = (existing.log() == *log)
                        .then(|| serde_json::to_value(timer_set_payload(existing)).ok())
                        .flatten();
                    return Ok(Appended::Refused {
                        current,
                        version: state.version,
                    });
                }
                // The person and the device are the ones the sync server attached to the push.
                if set.set_by != event.by || set.set_on != *device {
                    return Ok(invalid());
                }
                if set.ring_on.as_ref().is_some_and(|device| {
                    self.directory.find_device(&device.0).as_ref() != Some(device)
                }) {
                    return Ok(invalid());
                }
                // A duration timer needs the start the device counted from.
                if set.kind == wire::TimerKind::Timer && set.started_at.is_none() {
                    return Ok(invalid());
                }
                let Ok(mut timer) = timer_from_set(&set, now, self.calendar.as_ref()) else {
                    return Ok(invalid());
                };
                if let (TimerKind::Timer, Some(started)) = (timer.kind, set.started_at) {
                    timer.created_at = started;
                }
                if timer.log() != *log {
                    return Ok(invalid());
                }
                // The event carries the schedule as accepted, with its due time.
                event.data = serde_json::to_value(timer_set_payload(&timer))
                    .expect("a timer payload is JSON");
                if book.add(timer).is_err() {
                    return Ok(invalid());
                }
                events.push((log.clone(), event));
            }
            TIMER_CANCELLED => {
                let Ok(cancelled) = serde_json::from_value::<TimerCancelled>(event.data.clone())
                else {
                    return Ok(invalid());
                };
                let id = TimerId(cancelled.timer_id.0);
                if record_key != timer_key(&id) {
                    return Ok(invalid());
                }
                let Some(timer) = book.get(&id).cloned() else {
                    return Ok(Appended::Refused {
                        current: None,
                        version: state.version,
                    });
                };
                if timer.log() != *log {
                    return Ok(invalid());
                }
                // The change must be based on exactly the version the record has now,
                // or on the one before the sender's own ring report.
                if self.based_on_current(log, &record_key, device, &mut event, state.version)?
                    == Based::Stale
                {
                    return Ok(Appended::Refused {
                        current: serde_json::to_value(timer_set_payload(&timer)).ok(),
                        version: state.version,
                    });
                }
                let person = match log {
                    LogId::Household => None,
                    LogId::Person(person) => Some(person.clone()),
                };
                // A ring already queued would still play: it is settled once
                // the cancel is stored.
                settle = book.open_ring_notifications(&id);
                if book.cancel(&id, person.as_ref()).is_err() {
                    return Ok(invalid());
                }
                events.push((log.clone(), event));
                mark = Some(FlightMark::Cancelled(id));
            }
            TIMER_RANG_ON_DEVICE => {
                let Ok(rang) = serde_json::from_value::<TimerRangOnDevice>(event.data.clone())
                else {
                    return Ok(invalid());
                };
                let id = TimerId(rang.timer_id.0.clone());
                if record_key != timer_key(&id) {
                    return Ok(invalid());
                }
                let Some(timer) = book.get(&id).filter(|timer| timer.log() == *log) else {
                    return Ok(invalid());
                };
                // Only a timer or alarm rings from a device's own copy, on the
                // device it rings on, reported by that device, and only for an
                // occurrence that is due.
                if !self.rings_from_own_copy(timer, &rang.device, device) {
                    return Ok(invalid());
                }
                if book.device_ring_known(&id, rang.due_at, &rang.device) {
                    let Some(seq) =
                        self.store
                            .device_ring_seq(log, &record_key, rang.due_at, &rang.device)?
                    else {
                        return Ok(invalid());
                    };
                    // A resend heals a report whose settling did not happen:
                    // the occurrence's open rings are settled now.
                    let open = book.settle_occurrence_but(&id, rang.due_at, &snoozed, now);
                    if !open.is_empty() {
                        self.commit(&mut live, book, &Events::new())?;
                    }
                    self.mark_in_flight(&FlightMark::Settled((id, rang.due_at)));
                    drop(live);
                    self.settle(&open);
                    return Ok(Appended::Duplicate(seq));
                }
                // It rang at or after the deadline, for an occurrence the server
                // knows. The report is authoritative, because the device is the
                // one that rang; its clock may be ahead of the server's, so
                // neither time is compared with the server's clock.
                if rang.rang_at < rang.due_at || !book.knows_reported_occurrence(&id, rang.due_at) {
                    return Ok(invalid());
                }
                // A ring is a fact, not an edit of a version.
                event.based_on = None;
                let record = DeviceRingRecord {
                    timer_id: id.clone(),
                    due_at: rang.due_at,
                    device: rang.device,
                    rang_at: rang.rang_at,
                };
                let Some(outcome) =
                    book.device_rang_beside(record, &snoozed, now, self.calendar.as_ref())
                else {
                    return Ok(invalid());
                };
                mark = Some(FlightMark::Settled((id.clone(), rang.due_at)));
                events.push((log.clone(), event));
                // The server's own stop of the occurrence, always, with the next
                // time as the household's calendar reckons it: the device takes
                // that over the one it worked out itself.
                let stopped = TimerStopped {
                    timer_id: wire_id(&id),
                    due_at: rang.due_at,
                    next_due_at: book.get(&id).and_then(|timer| timer.next_due_at),
                    // Not a person's stop: the device keeps ringing.
                    stopped_by_person: false,
                    stopped_at: None,
                };
                events.push((log.clone(), self::event(TIMER_STOPPED, &id, None, &stopped)));
                settle = outcome.notifications;
            }
            TIMER_RANG_AFTER_SNOOZE => {
                let Ok(rang) = serde_json::from_value::<TimerRangAfterSnooze>(event.data.clone())
                else {
                    return Ok(invalid());
                };
                let id = TimerId(rang.timer_id.0);
                if record_key != timer_key(&id) {
                    return Ok(invalid());
                }
                let Some(timer) = book.get(&id).filter(|timer| timer.log() == *log) else {
                    return Ok(invalid());
                };
                if !self.rings_from_own_copy(timer, &rang.device, device)
                    || rang.rang_at <= rang.due_at
                    || !(book.knows_reported_occurrence(&id, rang.due_at)
                        || book.device_ring_known(&id, rang.due_at, &rang.device))
                {
                    return Ok(invalid());
                }
                // A ring is a fact, not an edit of a version. It is taken too when
                // the occurrence is over: then there is nothing left to settle.
                event.based_on = None;
                let record = DeviceRingRecord {
                    timer_id: id.clone(),
                    due_at: rang.due_at,
                    device: rang.device,
                    rang_at: rang.rang_at,
                };
                let Some(outcome) =
                    book.device_rang_after_snooze(record, &snoozed, now, self.calendar.as_ref())
                else {
                    return Ok(invalid());
                };
                settle = outcome.notifications;
                mark = Some(FlightMark::Settled((id, rang.due_at)));
                events.push((log.clone(), event));
            }
            TIMER_STOPPED => {
                let Ok(pushed) = serde_json::from_value::<TimerStopped>(event.data.clone()) else {
                    return Ok(invalid());
                };
                let id = TimerId(pushed.timer_id.0.clone());
                if record_key != timer_key(&id) {
                    return Ok(invalid());
                }
                let Some(timer) = book.get(&id).filter(|timer| timer.log() == *log) else {
                    return Ok(invalid());
                };
                // A reminder is private to the person who set it. A timer or
                // alarm is the household's: anyone may stop it.
                if timer.kind == TimerKind::Reminder
                    && timer.set_by.is_some()
                    && event.by != timer.set_by
                {
                    return Ok(invalid());
                }
                // Only a person's stop counts here: the server's own stop that
                // follows a device's ring report is not one, so a person's stop
                // of that occurrence, from another device, is still logged. So is
                // one of a ring that was snoozed after the stop in the log.
                let stops_a_ring = book
                    .open_occurrence_rings(&id, pushed.due_at)
                    .iter()
                    .any(|ring| !snoozed.contains(ring));
                if let Some(seq) = self
                    .store
                    .stopped_seq(log, &record_key, pushed.due_at)?
                    .filter(|_| !stops_a_ring)
                {
                    // A person stopping what a device rang: the finished timer
                    // is no longer one that nobody stopped.
                    // A version beyond the record's own is a guess, not a stop
                    // of what the device saw.
                    if event
                        .based_on
                        .is_none_or(|based_on| based_on <= state.version)
                        && book.stopped_after_device_ring(&id, pushed.due_at)
                    {
                        self.commit(&mut live, book, &Events::new())?;
                    }
                    return Ok(Appended::Duplicate(seq));
                }
                // The stop must be based on the version the device held. Newer
                // events are fine when they are only the timer's own set, and
                // rings of this occurrence and snoozes that the stop ends: the
                // server rang first, or the device's report landed first. Any
                // other newer change refuses it.
                // A version beyond the timer's own is stale: a guess ahead of
                // the history cannot be checked against it.
                // The device's own earlier changes (its set, edits and snoozes) are
                // not newer changes either.
                let based_on = event.based_on.unwrap_or(Version(0));
                if based_on > state.version
                    || (state.version > based_on
                        && self.store.changed_beyond_rings(
                            log,
                            &record_key,
                            based_on,
                            pushed.due_at,
                            pushed.stopped_at.unwrap_or(now),
                            |device| self.copies.on_silence(device) == OnSilence::TreatAsOff,
                        )?
                        && self
                            .store
                            .only_own_changes_since(log, &record_key, based_on, device)?
                            .is_none())
                {
                    return Ok(Appended::Refused {
                        current: serde_json::to_value(timer_set_payload(timer)).ok(),
                        version: state.version,
                    });
                }
                let notifications = match book.stop_occurrence(
                    &id,
                    pushed.due_at,
                    &snoozed,
                    now,
                    self.calendar.as_ref(),
                ) {
                    Some(notifications) => notifications,
                    // An occurrence a device rang from its own copy and
                    // reported: the book moved on when the report came, and a
                    // person's stop of it (this device's or another's) only
                    // ends the ring and clears "nobody stopped it".
                    None if book.device_ring_reported(&id, pushed.due_at) => {
                        book.stopped_after_device_ring(&id, pushed.due_at);
                        Vec::new()
                    }
                    None => return Ok(invalid()),
                };
                book.stop_device_snooze(&id, pushed.due_at, pushed.stopped_at);
                // The log keeps the server's own stop, with the next occurrence.
                let stopped = TimerStopped {
                    timer_id: wire_id(&id),
                    due_at: pushed.due_at,
                    next_due_at: book.get(&id).and_then(|timer| timer.next_due_at),
                    stopped_by_person: true,
                    stopped_at: Some(pushed.stopped_at.map_or(now, |at| at.min(now))),
                };
                let mut stop = self::event(TIMER_STOPPED, &id, None, &stopped);
                stop.change = event.change.clone();
                events.push((log.clone(), stop));
                settle = notifications;
                mark = Some(FlightMark::Settled((id, pushed.due_at)));
            }
            TIMER_CHANGED | TIMER_PAUSED | TIMER_RESUMED | TIMER_EXTENDED | TIMER_RESTARTED => {
                let Some(mut edit) = Edit::parse(&event.kind, &event.data) else {
                    return Ok(invalid());
                };
                let id = edit.timer_id();
                if record_key != timer_key(&id) {
                    return Ok(invalid());
                }
                let Some(timer) = book.get(&id).cloned() else {
                    return Ok(Appended::Refused {
                        current: None,
                        version: state.version,
                    });
                };
                if timer.log() != *log {
                    return Ok(invalid());
                }
                // A reminder is private to the person who set it.
                if timer.kind == TimerKind::Reminder
                    && timer.set_by.is_some()
                    && event.by != timer.set_by
                {
                    return Ok(invalid());
                }
                // A change names the device it was made on, like a ring or a
                // snooze does: only the sending device may say so, or another
                // device could end a ring that is not its own.
                if edit.made_on().is_some_and(|made| made.device != *device) {
                    return Ok(invalid());
                }
                // The change must be based on exactly the version the record has now,
                // or on the one before the sender's own ring report.
                let based =
                    self.based_on_current(log, &record_key, device, &mut event, state.version)?;
                if based == Based::Stale {
                    return Ok(Appended::Refused {
                        current: serde_json::to_value(timer_set_payload(&timer)).ok(),
                        version: state.version,
                    });
                }
                // Based on a record that the device's own ring moved on from: its
                // due time and time left are from before that ring, and must not
                // come back. Behind only its own edits, they stand.
                let outdated = based == Based::BeforeOwnRing;
                if let Edit::Changed(wire::TimerChanged {
                    ring_on: Some(wire::TimerRingPlace::Device { device_id }),
                    ..
                }) = &edit
                    && self.directory.find_device(&device_id.0).as_ref() != Some(device_id)
                {
                    return Ok(invalid());
                }
                // A state or kind that does not allow the change is refused, with
                // the reason in the log; the timer stays as it is.
                if !edit.fits(&timer) {
                    return Ok(invalid());
                }
                // A hand edit applies only what it names: the server works out
                // the schedule itself, and what it does not change stays.
                if outdated && let Edit::Changed(changed) = &mut edit {
                    changed.next_due_at = None;
                    changed.remaining_ms = None;
                }
                settle = match edit.apply(&mut book, now, self.calendar.as_ref()) {
                    Ok(settled) => settled,
                    Err(refusal) => {
                        tracing::debug!("timer {} change refused: {refusal}", id.0);
                        return Ok(invalid());
                    }
                };
                book.end_device_snoozes_after_edit(&timer, device);
                // A ring being sent for the occurrence this change moved is stale.
                if let (TimerState::Running, Some(due)) = (timer.state, timer.next_due_at)
                    && book.get(&id).and_then(|after| after.next_due_at) != Some(due)
                {
                    mark = Some(FlightMark::Settled((id.clone(), due)));
                }
                // The log keeps what the server now holds, so every device
                // ends up with the same due time and time left.
                let Some(effective) = book.get(&id).and_then(|after| edit.effective(after)) else {
                    return Ok(invalid());
                };
                event.data = effective;
                events.push((log.clone(), event));
            }
            TIMER_SNOOZED_ON_DEVICE => {
                let Ok(snoozed) =
                    serde_json::from_value::<TimerSnoozedOnDevice>(event.data.clone())
                else {
                    return Ok(invalid());
                };
                let id = TimerId(snoozed.timer_id.0.clone());
                if record_key != timer_key(&id) {
                    return Ok(invalid());
                }
                let Some(timer) = book.get(&id).filter(|timer| timer.log() == *log) else {
                    return Ok(invalid());
                };
                // Like a ring: only a timer or alarm, snoozed on the device it
                // rings on, by that device, for an occurrence the server knows.
                if !self.rings_from_own_copy(timer, &snoozed.device, device)
                    || snoozed.snoozed_until <= snoozed.due_at
                    || !(book.knows_reported_occurrence(&id, snoozed.due_at)
                        || book.device_ring_known(&id, snoozed.due_at, &snoozed.device))
                {
                    return Ok(invalid());
                }
                // A snooze is a fact, not an edit of a version.
                event.based_on = None;
                // The rings of the occurrence that are still open snooze to the
                // same time once the snooze is stored.
                snooze = Some((
                    book.open_occurrence_rings(&id, snoozed.due_at),
                    snoozed.snoozed_until,
                ));
                // A web app may be silent at the end of it: the server watches it. Not
                // one that a person stopped after it was made.
                let snoozed_at = Timestamp(snoozed.snoozed_until.0.saturating_sub(SNOOZE_MS));
                if self.copies.on_silence(device) == OnSilence::TreatAsOff
                    && !self
                        .store
                        .stopped_since(log, &record_key, snoozed.due_at, snoozed_at)?
                {
                    book.device_snoozed(DeviceSnoozeRecord {
                        timer_id: id,
                        due_at: snoozed.due_at,
                        device: snoozed.device,
                        snoozed_until: snoozed.snoozed_until,
                        heard_at: now,
                    });
                }
                events.push((log.clone(), event));
            }
            _ => return Ok(invalid()),
        }
        let appended = self.commit_from(Some(device), &mut live, book, &events)?;
        let answer = appended.into_iter().next().unwrap_or_else(invalid);
        let stored = matches!(answer, Appended::Stored(_));
        if let (true, Some(mark)) = (stored, &mark) {
            self.mark_in_flight(mark);
        }
        drop(live);
        if stored {
            self.settle(&settle);
            if let Some((rings, until)) = &snooze {
                self.snooze_rings(rings, *until);
            }
        }
        Ok(answer)
    }

    /// Snooze the notifications of rings a device snoozed itself, to the time it
    /// rings again. A ring that is settled, or already snoozed to that time, is
    /// left alone.
    fn snooze_rings(&self, notifications: &[NotificationId], until: Timestamp) {
        if let Some(settler) = &self.settler {
            for notification in notifications {
                if settler.is_open(notification)
                    && settler.snoozed_until(notification) != Some(until)
                {
                    settler.snooze(notification, until);
                }
            }
        }
    }

    /// Whether a change is based on the record as it stands: its version now, or
    /// an older one that only misses the sender's own changes: its set and
    /// edits, its ring report and the stop that followed it, which the sender
    /// could not have seen. The answer says how the change is based: on the
    /// record as it is, or on one that the sender's own ring has moved on since.
    fn based_on_current(
        &self,
        log: &LogId,
        record_key: &str,
        device: &DeviceId,
        event: &mut NewEvent,
        version: Version,
    ) -> Result<Based, PortError> {
        let based = match event.based_on {
            Some(based_on) if based_on == version => Based::OnCurrent,
            Some(based_on) if based_on < version => match self
                .store
                .only_own_changes_since(log, record_key, based_on, device)?
            {
                Some(true) => Based::BeforeOwnRing,
                Some(false) => Based::OnCurrent,
                None => Based::Stale,
            },
            _ => Based::Stale,
        };
        // The log takes the change on the version it is at now.
        if based != Based::Stale {
            event.based_on = Some(version);
        }
        Ok(based)
    }

    /// Tell a ring being sent what a stored change did to its occurrence.
    /// Called with the live book locked.
    fn mark_in_flight(&self, mark: &FlightMark) {
        let mut in_flight = self.in_flight.lock().unwrap();
        match mark {
            FlightMark::Settled(occurrence) => {
                if let Some(flight) = in_flight.get_mut(occurrence) {
                    flight.settled = true;
                }
            }
            FlightMark::Cancelled(id) => {
                for (_, flight) in in_flight.iter_mut().filter(|((timer, _), _)| timer == id) {
                    flight.cancelled = true;
                }
            }
        }
    }

    /// Told the household's time zone at start. See [`Self::change_zone`].
    pub fn follow_zone(&self, calendar: &HouseholdCalendar) {
        if let Err(error) = self.change_zone(calendar, |_| Ok(true), || ()) {
            tracing::error!("cannot save the time zone of the timers: {error}");
        }
    }

    /// The household gets the zone of `new`. When it is another than the one the due
    /// times were worked out in, the alarms and reminders that wait keep their day and
    /// time on the wall. Each that moves is logged as changed, so every device follows.
    ///
    /// The move, the zone and what `also` writes are stored in one transaction: all of
    /// it or nothing. `also` says no with `false`, and then nothing changes. `use_it`
    /// puts the zone to use before a timer can ring in the old one. Returns whether it
    /// was stored.
    pub fn change_zone(
        &self,
        new: &HouseholdCalendar,
        also: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<bool>,
        use_it: impl FnOnce(),
    ) -> Result<bool, PortError> {
        let name = new.zone_name();
        let now = self.clock.now();
        let mut applied = self.applied_zone.lock().unwrap();
        let mut live = self.book.lock().unwrap();
        let mut book = live.clone();
        // Without a saved zone nothing is known to move from.
        let moved = match applied.as_deref() {
            Some(old) if old != name => book.follow_new_zone(now, new),
            _ => Vec::new(),
        };
        let events: Events = moved
            .iter()
            .map(|timer| {
                let changed = timer_changed_payload(timer, &TimerEdit::default());
                (timer.log(), event(TIMER_CHANGED, &timer.id, None, &changed))
            })
            .collect();
        book.note_finished(now);
        if !self
            .store
            .save_in_zone(&book.export(), &events, &name, also)?
        {
            return Ok(false);
        }
        *live = book;
        *applied = Some(name);
        use_it();
        drop(live);
        drop(applied);
        if !moved.is_empty() {
            self.wake_followers();
        }
        Ok(true)
    }

    /// Tell the live connections that a timer event was stored, so they read it now.
    fn wake_followers(&self) {
        if let Some(connections) = &self.connections {
            connections.wake_all();
        }
    }

    /// Acknowledge the notifications of rings a device already rang itself.
    fn settle(&self, notifications: &[NotificationId]) {
        if let Some(settler) = &self.settler {
            for notification in notifications {
                settler.acknowledge(notification);
            }
        }
    }

    /// The connected devices that cannot sound a ring now. It asks the registry,
    /// so it is never called with the book locked.
    fn cannot_ring_now(&self) -> HashSet<DeviceId> {
        let mut devices = self.book.lock().unwrap().connected().clone();
        devices.retain(|device| !self.copies.can_ring_now(device));
        devices
    }

    /// Decide what to do with an occurrence to ring, as things are now, and claim
    /// it when it is to be sent. A report, a stop or a cancel that comes during
    /// the send marks the claim.
    fn claim(&self, due: &DueRing, now: Timestamp) -> Claim {
        let cannot_ring = self.cannot_ring_now();
        let book = self.book.lock().unwrap();
        let Some(timer) = due.waiting_timer(&book).cloned() else {
            return Claim::Leave;
        };
        // After a snooze the same rule holds, counted from the end of the snooze.
        let rings_at = Timer {
            next_due_at: Some(due.reports_from),
            ..timer.clone()
        };
        let plan = plan_ring(
            &rings_at,
            book.connected(),
            &cannot_ring,
            self.directory.as_ref(),
            self.copies.as_ref(),
            now,
        );
        // Nothing is sent: the device rings it and reports it.
        if plan == RingPlan::OwnCopy {
            return Claim::Leave;
        }
        if due.snoozed_until.is_some() {
            // One on a device that is away or silent is heard by nobody, unless it
            // is where the ring would go anyway.
            let open = book.open_occurrence_rings_on(&due.timer_id, due.due_at, |device| {
                matches!(&plan, RingPlan::Devices(devices) if devices.contains(device))
                    || (book.connected().contains(device) && !cannot_ring.contains(device))
            });
            if !open.is_empty() {
                return Claim::RingsElsewhere(open);
            }
        }
        let mut in_flight = self.in_flight.lock().unwrap();
        let occurrence = (due.timer_id.clone(), due.due_at);
        if in_flight.contains_key(&occurrence) {
            return Claim::Leave;
        }
        in_flight.insert(occurrence, InFlight::default());
        Claim::Send(Box::new(timer), plan)
    }

    /// The web app that a ring of this timer stands in for: the one it rings on,
    /// which was not there or stayed silent.
    fn silent_web_app(&self, timer: &Timer) -> Option<DeviceId> {
        let device = timer.rings_on();
        (timer.kind != TimerKind::Reminder
            && self.copies.holds_own_copy(device)
            && self.copies.on_silence(device) == OnSilence::TreatAsOff)
            .then(|| device.clone())
    }

    /// A web app stayed silent at the end of its snooze, and the occurrence is
    /// open on other devices already, because they were snoozed with it: nothing
    /// more is sent, and the snooze is over. True when an event was stored.
    fn rang_elsewhere(&self, due: &DueRing, open: &[NotificationId], now: Timestamp) -> bool {
        let (Some(until), Some(notification)) = (due.snoozed_until, open.first()) else {
            return false;
        };
        // It is snoozed there for longer: it rings there later.
        if let Some(settler) = &self.settler
            && open
                .iter()
                .any(|ring| settler.snoozed_until(ring).is_some())
        {
            return false;
        }
        let mut live = self.book.lock().unwrap();
        let mut book = live.clone();
        if !book.rang_after_device_snooze(&due.timer_id, due.due_at, until, Vec::new()) {
            return false;
        }
        let Some(timer) = book.get(&due.timer_id).cloned() else {
            return false;
        };
        let events = self.rang_events(&timer, due.due_at, vec![notification.clone()], now);
        // A failure is logged by `commit`, and the next tick tries again.
        self.commit(&mut live, book, &events)
            .is_ok_and(|appended| any_stored(&appended))
    }

    /// A `timer.rang` for each notification of an occurrence that rang, of a
    /// timer that has moved on to its next time.
    fn rang_events(
        &self,
        timer: &Timer,
        due_at: Timestamp,
        notifications: Vec<NotificationId>,
        now: Timestamp,
    ) -> Events {
        let in_place_of = self.silent_web_app(timer);
        notifications
            .into_iter()
            .map(|notification_id| {
                let rang = TimerRang {
                    timer_id: wire_id(&timer.id),
                    due_at,
                    notification_id,
                    rang_at: now,
                    next_due_at: timer.next_due_at,
                    in_place_of: in_place_of.clone(),
                };
                (timer.log(), event(TIMER_RANG, &timer.id, None, &rang))
            })
            .collect()
    }

    /// Let time pass: ring what is due, and what a web app does not ring again
    /// after its snooze. The server calls this about once a second.
    ///
    /// For [`RESTART_WAIT_MS`] after the start, what had to ring before the start
    /// is held back, so a device can report that it rang it.
    ///
    /// True when a ring was written to the log, so the caller wakes the followers.
    pub async fn tick(&self) -> bool {
        // A tick that overlaps another would ring the same timers twice.
        if self
            .ticking
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return false;
        }
        let mut stored_events = false;
        let _guard = TickGuard(&self.ticking);
        if !self.caught_up.swap(true, Ordering::AcqRel) {
            self.catch_up();
        }
        let now = self.clock.now();
        self.early_acks
            .lock()
            .unwrap()
            .retain(|_, at| at.0.saturating_add(EARLY_ACK_MS) >= now.0);
        let waiting = now.0 < self.started_at.0.saturating_add(RESTART_WAIT_MS);
        let due_rings: Vec<DueRing> = {
            let book = self.book.lock().unwrap();
            // A back-off ends with its occurrence: the timer is gone or moved on.
            self.send_failures.lock().unwrap().retain(|(id, due), _| {
                book.get(id).is_some_and(|t| t.next_due_at == Some(*due))
                    || book.device_snoozed_until(id, *due).is_some()
            });
            let first_rings = book.due(now).into_iter().filter_map(|timer| {
                let due_at = timer.next_due_at?;
                Some(DueRing {
                    due_at,
                    timer_id: timer.id,
                    snoozed_until: None,
                    reports_from: due_at,
                })
            });
            let after_snoozes = book
                .ended_device_snoozes(now)
                .into_iter()
                .map(|snooze| DueRing {
                    timer_id: snooze.timer_id,
                    due_at: snooze.due_at,
                    snoozed_until: Some(snooze.snoozed_until),
                    reports_from: snooze.snoozed_until.max(snooze.heard_at),
                });
            first_rings
                .chain(after_snoozes)
                .filter(|due| !(waiting && due.reports_from < self.started_at))
                .collect()
        };
        for due in due_rings {
            let due_at = due.due_at;
            let occurrence = (due.timer_id.clone(), due_at);
            // Every send failed before: wait until the next try.
            if self
                .send_failures
                .lock()
                .unwrap()
                .get(&occurrence)
                .is_some_and(|(_, next_try)| now.0 < next_try.0)
            {
                continue;
            }
            let (timer, plan) = match self.claim(&due, now) {
                Claim::Leave => continue,
                Claim::RingsElsewhere(open) => {
                    stored_events |= self.rang_elsewhere(&due, &open, now);
                    continue;
                }
                Claim::Send(timer, plan) => (timer, plan),
            };
            let actor = Actor {
                device: timer.set_on.clone(),
                person: timer.set_by.clone(),
                role: None,
            };
            let (title, body, kind) = words(&timer);
            let targets: Vec<(SendTarget, Option<DeviceId>)> = match plan {
                // Never claimed.
                RingPlan::OwnCopy => Vec::new(),
                RingPlan::Devices(devices) => devices
                    .into_iter()
                    .map(|device| (SendTarget::Device(device.0.clone()), Some(device)))
                    .collect(),
                RingPlan::Person(person) => vec![(SendTarget::Person(person.0), None)],
            };
            let mut rings = Vec::new();
            let mut send_failed = false;
            for (target, device) in targets {
                // A report, a stop or a cancel accepted during an earlier send
                // ends the occurrence: no further target is sent it. What was
                // sent already is recorded and settled below.
                let ended = self
                    .in_flight
                    .lock()
                    .unwrap()
                    .get(&occurrence)
                    .is_some_and(|flight| flight.settled || flight.cancelled);
                let gone = {
                    let book = self.book.lock().unwrap();
                    book.get(&timer.id).is_none()
                        || (due.snoozed_until.is_some() && due.waiting_timer(&book).is_none())
                };
                if ended || gone {
                    break;
                }
                let request = SendRequest {
                    target,
                    title: title.clone(),
                    body: body.clone(),
                    announcement: false,
                    kind,
                    // Only timers and alarms have a card to stop or snooze.
                    timer_ring: (timer.kind != TimerKind::Reminder).then(|| TimerRingRef {
                        timer_id: wire_id(&timer.id),
                        due_at,
                    }),
                    list_ref: None,
                    sent_by_assistant: None,
                };
                match self.notifications.send(&actor, request).await {
                    Ok(notification_id) => rings.push(RingRecord {
                        timer_id: timer.id.clone(),
                        notification_id,
                        device,
                        due_at,
                        rang_at: now,
                        settled_at: None,
                    }),
                    // Logged on the first failure and at each retry, not every second.
                    Err(error) => {
                        send_failed = true;
                        tracing::error!("cannot ring timer {}: {error}", timer.id.0);
                    }
                }
            }
            self.note_send_result(&occurrence, rings.is_empty() && send_failed, now);
            let sent: Vec<NotificationId> = rings
                .iter()
                .map(|ring| ring.notification_id.clone())
                .collect();
            let (to_settle, stored) = self.record_rings(&due, rings, now);
            stored_events |= stored;
            self.settle(&to_settle);
            // A ring snoozed before the others were recorded is passed on now.
            if let Some(settler) = &self.settler
                && let Some(snoozed) = sent.iter().find(|n| settler.snoozed_until(n).is_some())
            {
                settler.snooze_siblings(snoozed);
            }
        }
        self.reconcile_running_items();
        stored_events |= self.forget_finished(now);
        stored_events
    }

    /// Once an hour: delete the timers that finished a week ago, and the old
    /// rings of those that repeat. Each deleted timer is logged as cancelled, so
    /// every device removes it from its copy. True when an event was stored.
    fn forget_finished(&self, now: Timestamp) -> bool {
        {
            let mut next = self.forget_next.lock().unwrap();
            if now < *next {
                return false;
            }
            *next = Timestamp(now.0.saturating_add(FORGET_EVERY_MS));
        }
        let mut live = self.book.lock().unwrap();
        let mut book = live.clone();
        let forgotten = book.forget_finished(now);
        if forgotten == Forgotten::default() {
            return false;
        }
        let events: Events = forgotten
            .timers
            .iter()
            .map(|timer| {
                let cancelled = TimerCancelled {
                    timer_id: wire_id(&timer.id),
                };
                (
                    timer.log(),
                    event(TIMER_CANCELLED, &timer.id, None, &cancelled),
                )
            })
            .collect();
        // A failure is logged by `commit`, and is tried again in an hour.
        self.commit(&mut live, book, &events)
            .is_ok_and(|appended| any_stored(&appended))
    }

    /// Once after a start: settle in the hub the rings the book holds as
    /// settled (a stop may have ended before the other rings were settled),
    /// and remove running-timer items the book does not know (one may have
    /// been posted before its row was saved).
    fn catch_up(&self) {
        if let Some(settler) = &self.settler {
            let rings = self.book.lock().unwrap().export().rings;
            let mut settled: Vec<NotificationId> = rings
                .iter()
                .filter(|ring| ring.settled_at.is_some())
                .map(|ring| ring.notification_id.clone())
                .filter(|notification| settler.is_open(notification))
                .collect();
            // An open ring the book does not know: its timer was cancelled or
            // its ring never recorded before the server stopped.
            settled.extend(settler.open_rings().into_iter().filter(|notification| {
                !rings
                    .iter()
                    .any(|ring| &ring.notification_id == notification)
            }));
            self.settle(&settled);
        }
        if let Some(items) = &self.running_items {
            let orphans: Vec<NotificationId> = {
                let posted = self.posted_items.lock().unwrap();
                items
                    .posted()
                    .into_iter()
                    .filter(|notification| !posted.values().any(|known| known == notification))
                    .collect()
            };
            for orphan in orphans {
                items.remove(&orphan);
            }
        }
    }

    /// Remember that every send of an occurrence failed, with a doubling wait
    /// (1 s, capped at 60 s) before the next try; or forget the failures when
    /// it did not fail.
    fn note_send_result(&self, occurrence: &Occurrence, all_failed: bool, now: Timestamp) {
        let mut failures = self.send_failures.lock().unwrap();
        if !all_failed {
            failures.remove(occurrence);
            return;
        }
        let count = failures.get(occurrence).map_or(0, |(count, _)| *count) + 1;
        let wait_ms = 1_000_i64
            .saturating_mul(1_i64 << (count - 1).min(6))
            .min(60_000);
        failures.insert(
            occurrence.clone(),
            (count, Timestamp(now.0.saturating_add(wait_ms))),
        );
    }

    /// Make the "being worked on" items match the running timers: post one for
    /// each timer or paused timer without one, remove the item of each timer
    /// that is no longer running. Never called with the book locked.
    fn reconcile_running_items(&self) {
        let Some(items) = &self.running_items else {
            return;
        };
        let wanted: Vec<Timer> = self
            .book
            .lock()
            .unwrap()
            .export()
            .timers
            .into_iter()
            .filter(|timer| {
                timer.kind == TimerKind::Timer
                    && matches!(timer.state, TimerState::Running | TimerState::Paused)
            })
            .collect();
        let gone: Vec<(TimerId, NotificationId)> = {
            let posted = self.posted_items.lock().unwrap();
            posted
                .iter()
                .filter(|(id, _)| !wanted.iter().any(|timer| &timer.id == *id))
                .map(|(id, notification)| (id.clone(), notification.clone()))
                .collect()
        };
        for (id, notification) in gone {
            items.remove(&notification);
            if let Err(error) = self.store.delete_running_item(&id) {
                tracing::error!("cannot forget the running item of timer {}: {error}", id.0);
            }
            self.posted_items.lock().unwrap().remove(&id);
        }
        for timer in wanted {
            if self.posted_items.lock().unwrap().contains_key(&timer.id) {
                continue;
            }
            let notification = items.post(&timer);
            if let Err(error) = self.store.insert_running_item(&timer.id, &notification) {
                tracing::error!(
                    "cannot save the running item of timer {}: {error}",
                    timer.id.0
                );
            }
            self.posted_items
                .lock()
                .unwrap()
                .insert(timer.id.clone(), notification);
        }
    }

    /// Record the rings a tick sent for a claimed occurrence, and release the
    /// claim. Returns the notifications to settle: those of an occurrence that
    /// was cancelled or settled while they were sent; and whether an event was
    /// stored.
    fn record_rings(
        &self,
        due: &DueRing,
        mut rings: Vec<RingRecord>,
        now: Timestamp,
    ) -> (Vec<NotificationId>, bool) {
        let (id, due_at) = (&due.timer_id, due.due_at);
        let mut live = self.book.lock().unwrap();
        let flight = self
            .in_flight
            .lock()
            .unwrap()
            .remove(&(id.clone(), due_at))
            .unwrap_or_default();
        // Nothing was sent: it stays due and the next tick tries again.
        if rings.is_empty() {
            return (Vec::new(), false);
        }
        let notifications: Vec<NotificationId> = rings
            .iter()
            .map(|ring| ring.notification_id.clone())
            .collect();
        if flight.cancelled || live.get(id).is_none() {
            // The timer is gone: nothing is kept, and what was sent is settled.
            return (notifications, false);
        }
        let mut book = live.clone();
        let early: Vec<NotificationId> = {
            let mut early_acks = self.early_acks.lock().unwrap();
            notifications
                .iter()
                .filter(|notification| early_acks.remove(*notification).is_some())
                .cloned()
                .collect()
        };
        let snooze_over = due.snoozed_until.is_some() && due.waiting_timer(&book).is_none();
        if flight.settled || snooze_over {
            // A report or a stop settled the occurrence during the send, or a
            // change ended the snooze it rings after. The
            // records are kept, settled, so the occurrence stays known; the
            // timer and the log are left as the report or stop made them.
            for ring in &mut rings {
                ring.settled_at = Some(now);
            }
            book.keep_rings(rings);
            // A failure is logged by `commit`. They are settled either way: the occurrence is.
            let _ = self.commit(&mut live, book, &Events::new());
            return (notifications, false);
        }
        // Only the planned occurrence moves on. When it was settled while the
        // notifications went out, only their records are kept, with no event.
        let rang = match due.snoozed_until {
            Some(until) => book.rang_after_device_snooze(id, due_at, until, rings),
            None => book.rang(id, due_at, rings, self.calendar.as_ref()),
        };
        let mut events = match book.get(id) {
            Some(timer) if rang => self.rang_events(timer, due_at, notifications, now),
            _ => Events::new(),
        };
        // An acknowledgment that came before its record is applied now.
        let mut others = Vec::new();
        for notification in &early {
            others.extend(
                acknowledge_in(&mut book, notification, now, &mut events).unwrap_or_default(),
            );
        }
        // A failure is logged by `commit`, and the book stays as it was.
        let committed = self.commit(&mut live, book, &events);
        let stored_events = committed
            .as_ref()
            .is_ok_and(|appended| any_stored(appended));
        // The other rings of an acknowledged occurrence are settled in the hub.
        (
            if committed.is_ok() {
                others
            } else {
                Vec::new()
            },
            stored_events,
        )
    }
}

/// Apply an acknowledged ring notification to a staged book, and add the
/// `timer.stopped` it calls for to `events`. The other open rings of the same
/// occurrence are settled with it. Returns their notifications, for the
/// notification service to settle; None when the notification is not an open
/// ring of the book.
fn acknowledge_in(
    book: &mut TimerBook,
    notification: &NotificationId,
    now: Timestamp,
    events: &mut Events,
) -> Option<Vec<NotificationId>> {
    let acknowledged = book.acknowledged(notification, now)?;
    let others = book.settle_occurrence(&acknowledged.timer_id, acknowledged.due_at, now);
    book.stop_device_snooze(&acknowledged.timer_id, acknowledged.due_at, Some(now));
    if let (true, Some(timer)) = (acknowledged.stops, book.get(&acknowledged.timer_id)) {
        let stopped = TimerStopped {
            timer_id: wire_id(&acknowledged.timer_id),
            due_at: acknowledged.due_at,
            next_due_at: timer.next_due_at,
            stopped_by_person: true,
            stopped_at: Some(now),
        };
        events.push((
            timer.log(),
            event(TIMER_STOPPED, &acknowledged.timer_id, None, &stopped),
        ));
    }
    Some(others)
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

/// Whether the log stored at least one event, so the followers have news.
fn any_stored(appended: &[Appended]) -> bool {
    appended
        .iter()
        .any(|appended| matches!(appended, Appended::Stored(_)))
}

/// An error unless the log stored every event: the change was not made.
fn stored(appended: &[Appended]) -> Result<(), PortError> {
    if appended
        .iter()
        .all(|appended| matches!(appended, Appended::Stored(_)))
    {
        Ok(())
    } else {
        Err(PortError::other("the timer change was not recorded"))
    }
}

fn port_error(error: TimerError) -> PortError {
    match error {
        TimerError::NotFound => PortError::not_found(error.to_string()),
        TimerError::Invalid(_) => PortError::refused(error.to_string()),
    }
}

/// The notifications call this with their hub locked; it takes only the book.
impl RingSiblings for TimerService {
    fn open_siblings(&self, ring: &NotificationId) -> Vec<NotificationId> {
        self.book.lock().unwrap().open_sibling_rings(ring)
    }
}

#[async_trait::async_trait]
impl Timers for TimerService {
    async fn set(&self, actor: &Actor, mut new: NewTimer) -> Result<Timer, PortError> {
        if let Some(name) = new.ring_on.take() {
            new.ring_on = Some(device_meant(self.directory.as_ref(), actor, &name.0)?);
        }
        let now = self.clock.now();
        let mut live = self.book.lock().unwrap();
        let mut book = live.clone();
        let timer = book
            .set(actor, new, now, self.calendar.as_ref())
            .map_err(port_error)?;
        let events = vec![(
            timer.log(),
            event(
                TIMER_SET,
                &timer.id,
                actor.person.clone(),
                &timer_set_payload(&timer),
            ),
        )];
        let appended = self.commit(&mut live, book, &events)?;
        stored(&appended)?;
        drop(live);
        self.wake_followers();
        Ok(timer)
    }

    fn local_date(&self, at: Timestamp) -> CalendarDate {
        self.calendar.local_date(at)
    }

    async fn list(&self, actor: &Actor) -> Result<Vec<Timer>, PortError> {
        Ok(self.book.lock().unwrap().list(actor.person.as_ref()))
    }

    async fn cancel(&self, actor: &Actor, id: &TimerId) -> Result<(), PortError> {
        let mut live = self.book.lock().unwrap();
        let mut book = live.clone();
        let log = book.get(id).map(Timer::log);
        // A ring already queued would still play: it is settled once the
        // cancel is stored.
        let open = book.open_ring_notifications(id);
        book.cancel(id, actor.person.as_ref()).map_err(port_error)?;
        let events: Events = log
            .map(|log| {
                let cancelled = TimerCancelled {
                    timer_id: wire_id(id),
                };
                (
                    log,
                    event(TIMER_CANCELLED, id, actor.person.clone(), &cancelled),
                )
            })
            .into_iter()
            .collect();
        let appended = self.commit(&mut live, book, &events)?;
        stored(&appended)?;
        // A ring being sent stops with the cancel.
        self.mark_in_flight(&FlightMark::Cancelled(id.clone()));
        drop(live);
        self.wake_followers();
        self.settle(&open);
        Ok(())
    }
}
