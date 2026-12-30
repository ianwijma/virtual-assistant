//! The timer service against fake devices and the real notification service.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use heem_core::fakes::FakeClock;
use heem_core::notifications::{
    FixedOffsetCalendar, MemoryDirectory, NotificationSender, SendRequest,
};
use heem_core::ports::PortError;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::ports::permission::{Actor, Role};
use heem_core::ports::tool::ToolContext;
use heem_core::timers::{OnSilence, TimerCopyHolders, TimerState, Timers};
use heem_protocol::ids::{
    AssistantId, ChangeId, DeviceId, LogId, PersonId, TimerId, Timestamp, Version,
};
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationDelivered, NotificationId, NotificationKind,
    Section,
};
use heem_protocol::timers::{TimerKind, TimerRangOnDevice, TimerSet, TimerStopped, Weekday};
use heem_protocol::{Envelope, Message, MessageId};
use serde_json::json;

use super::{RESTART_WAIT_MS, RingSettler, TimerService, TimersEventLog};
use crate::db::devices::MemoryDevices;
use crate::db::event_log::SqliteEventLog;
use crate::db::{Database, log_key};
use crate::notifications::{DeviceSender, NotificationService};

const START: i64 = 1_000_000;
const DEVICES: [&str; 3] = ["ann-phone", "kitchen", "hall"];

/// Fake devices: one inbox of envelopes each.
#[derive(Default)]
struct Inboxes {
    inboxes: Mutex<HashMap<DeviceId, Vec<Envelope>>>,
}

impl DeviceSender for Inboxes {
    fn send(&self, device: &DeviceId, envelope: Envelope) {
        self.inboxes
            .lock()
            .unwrap()
            .entry(device.clone())
            .or_default()
            .push(envelope);
    }
}

impl Inboxes {
    /// The messages of one type the device got since the last call.
    fn take_of<M: Message>(&self, device: &str) -> Vec<M> {
        self.inboxes
            .lock()
            .unwrap()
            .remove(&DeviceId(device.to_owned()))
            .unwrap_or_default()
            .iter()
            .filter_map(|envelope| envelope.decode::<M>())
            .map(|decoded| decoded.unwrap())
            .collect()
    }
}

fn device(name: &str) -> DeviceId {
    DeviceId(name.to_owned())
}

fn ann() -> PersonId {
    PersonId("ann".to_owned())
}

/// Ann on one of her devices, or nobody recognised.
fn actor(device_name: &str, recognised: bool) -> Actor {
    Actor {
        device: device(device_name),
        person: recognised.then(ann),
        role: recognised.then_some(Role::Admin),
    }
}

/// The devices that hold their own copy, set by the test.
/// The second set are the phones and tablets among them, which are sent a late
/// ring, the third the web apps, which count as off when they stay silent.
#[derive(Default)]
struct OwnCopies(
    Mutex<HashSet<DeviceId>>,
    Mutex<HashSet<DeviceId>>,
    Mutex<HashSet<DeviceId>>,
);

impl TimerCopyHolders for OwnCopies {
    fn holds_own_copy(&self, device: &DeviceId) -> bool {
        self.0.lock().unwrap().contains(device)
    }

    fn on_silence(&self, device: &DeviceId) -> OnSilence {
        if self.1.lock().unwrap().contains(device) {
            OnSilence::DeliverToIt
        } else if self.2.lock().unwrap().contains(device) {
            OnSilence::TreatAsOff
        } else {
            OnSilence::Nothing
        }
    }
}

struct Setup {
    timers: Arc<TimerService>,
    notifications: Arc<NotificationService>,
    inboxes: Arc<Inboxes>,
    clock: Arc<FakeClock>,
    db: Database,
    copies: Arc<OwnCopies>,
}

impl Setup {
    /// A timer service on the same database and notifications, as after a restart.
    fn restart(&self) -> Arc<TimerService> {
        let timers = Arc::new(timer_service(
            &self.db,
            &self.clock,
            &self.notifications,
            &self.copies,
        ));
        for name in DEVICES {
            timers.device_connected(&device(name));
        }
        timers
    }

    fn disconnect(&self, name: &str) {
        self.timers.device_disconnected(&device(name));
        self.notifications.device_disconnected(&device(name));
    }
}

fn timer_service(
    db: &Database,
    clock: &Arc<FakeClock>,
    notifications: &Arc<NotificationService>,
    copies: &Arc<OwnCopies>,
) -> TimerService {
    TimerService::new(
        db.clone(),
        clock.clone(),
        Arc::new(directory()),
        Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
        notifications.clone(),
    )
    .unwrap()
    .with_own_copies(copies.clone())
    .with_settler(notifications.clone())
}

fn directory() -> MemoryDirectory {
    MemoryDirectory::new()
        .add_person(ann(), "Ann", true)
        .add_device(device("ann-phone"), "Ann's phone", Some(ann()), true)
        .add_device(device("kitchen"), "Kitchen", None, false)
        .add_device(device("hall"), "Hall", None, false)
        // Connected only in the tests that say so.
        .add_device(device("porch"), "Porch", None, false)
}

/// Both services, with every device connected.
fn setup() -> Setup {
    let db = Database::open_in_memory().unwrap();
    let clock = Arc::new(FakeClock::new(Timestamp(START)));
    let inboxes = Arc::new(Inboxes::default());
    let notifications = Arc::new(
        NotificationService::new(
            db.clone(),
            clock.clone(),
            Arc::new(directory()),
            Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
            inboxes.clone(),
        )
        .unwrap(),
    );
    for name in DEVICES {
        notifications.device_connected(&device(name));
    }
    let copies = Arc::new(OwnCopies::default());
    let timers = Arc::new(timer_service(&db, &clock, &notifications, &copies));
    for name in DEVICES {
        timers.device_connected(&device(name));
    }
    Setup {
        timers,
        notifications,
        inboxes,
        clock,
        db,
        copies,
    }
}

/// Set a 60 second timer through the tool, as the actor.
fn set_timer(timers: &Arc<TimerService>, actor: Actor) {
    let tools = heem_modules::timers::tools(timers.clone());
    let tool = tools
        .iter()
        .find(|tool| tool.spec().name == "timers.set_timer")
        .unwrap();
    let ctx = ToolContext {
        actor,
        assistant: AssistantId("assistant-1".to_owned()),
        capabilities: Default::default(),
    };
    block_on(tool.call(&ctx, json!({ "duration_seconds": 60 }))).unwrap();
}

#[test]
fn the_household_read_holds_a_private_reminder_nobody_else_sees() {
    use heem_core::timers::{NewTimer, TimerKind as CoreKind};
    let s = setup();
    block_on(s.timers.set(
        &actor("ann-phone", true),
        NewTimer {
            kind: CoreKind::Reminder,
            label: "surprise".to_owned(),
            duration_ms: None,
            minute_of_day: Some(600),
            due_date: None,
            repeat_days: Vec::new(),
            ring_on: None,
        },
    ))
    .unwrap();
    let nobody = actor("kitchen", false);
    assert!(block_on(s.timers.list(&nobody)).unwrap().is_empty());
    let all = s.timers.household_timers();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].label, "surprise");
}

/// A timer the assistant sets or cancels is a new event: the followers are woken
/// to read it, as a desk that rings from its own copy never hears of it otherwise.
#[test]
fn a_timer_the_assistant_sets_or_cancels_wakes_the_followers() {
    use crate::connection::{Command, Registry};
    let s = setup();
    let connections = Arc::new(Registry::new());
    let (commands, mut woken) = tokio::sync::mpsc::unbounded_channel();
    connections.register(commands);
    let timers = Arc::new(
        timer_service(&s.db, &s.clock, &s.notifications, &s.copies)
            .with_connections(connections.clone()),
    );
    set_timer(&timers, actor("kitchen", true));
    assert!(matches!(woken.try_recv(), Ok(Command::Wake)));
    // Exactly one wake for the set.
    assert!(matches!(
        woken.try_recv(),
        Err(tokio::sync::mpsc::error::TryRecvError::Empty)
    ));
    let id = timers.household_timers()[0].id.clone();
    block_on(timers.cancel(&actor("kitchen", true), &id)).unwrap();
    assert!(matches!(woken.try_recv(), Ok(Command::Wake)));
}

#[test]
fn a_timer_rings_on_its_device_when_it_is_due() {
    let s = setup();
    set_timer(&s.timers, actor("kitchen", true));

    s.clock.advance(59_000);
    block_on(s.timers.tick());
    assert!(
        s.inboxes
            .take_of::<NotificationDelivered>("kitchen")
            .is_empty()
    );

    s.clock.advance(1_000);
    block_on(s.timers.tick());
    let delivered = s.inboxes.take_of::<NotificationDelivered>("kitchen");
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].notification.kind, NotificationKind::Timer);
    // A timer ring names its timer, for the Stop and Snooze of its card.
    assert!(delivered[0].notification.timer_ring.is_some());
}

#[test]
fn a_timer_whose_device_is_away_rings_on_the_phone_of_the_person() {
    let s = setup();
    set_timer(&s.timers, actor("kitchen", true));
    s.disconnect("kitchen");

    s.clock.advance(60_000);
    block_on(s.timers.tick());
    assert_eq!(
        s.inboxes
            .take_of::<NotificationDelivered>("ann-phone")
            .len(),
        1
    );
    assert!(
        s.inboxes
            .take_of::<NotificationDelivered>("kitchen")
            .is_empty()
    );
}

#[test]
fn nobody_recognised_and_the_device_away_rings_on_another_household_device() {
    let s = setup();
    set_timer(&s.timers, actor("kitchen", false));
    s.disconnect("kitchen");

    s.clock.advance(60_000);
    block_on(s.timers.tick());
    assert_eq!(s.inboxes.take_of::<NotificationDelivered>("hall").len(), 1);
    assert!(
        s.inboxes
            .take_of::<NotificationDelivered>("kitchen")
            .is_empty()
    );
}

#[test]
fn acknowledging_the_ring_stops_the_timer() {
    let s = setup();
    let ann_on_kitchen = actor("kitchen", true);
    set_timer(&s.timers, ann_on_kitchen.clone());
    s.clock.advance(60_000);
    block_on(s.timers.tick());
    let delivered = s.inboxes.take_of::<NotificationDelivered>("kitchen");
    assert_eq!(delivered.len(), 1);
    let listed = block_on(s.timers.list(&ann_on_kitchen)).unwrap();
    assert_eq!(listed[0].state, TimerState::Ringing);

    let envelope = Envelope::new(
        MessageId(1),
        &NotificationActed {
            notification_id: delivered[0].notification.notification_id.clone(),
            action: NotificationAction::Acknowledge,
            acted_at: None,
        },
    )
    .unwrap();
    // A refused acknowledge leaves it ringing.
    s.timers.handle(&envelope, false);
    assert_eq!(
        block_on(s.timers.list(&ann_on_kitchen)).unwrap()[0].state,
        TimerState::Ringing
    );

    // Anyone may stop a household timer, also from another device.
    let other_device = actor("hall", false);
    assert!(s.notifications.handle(&other_device, &envelope));
    s.timers.handle(&envelope, true);

    // Done timers are left out of the list.
    assert!(block_on(s.timers.list(&ann_on_kitchen)).unwrap().is_empty());
}

#[test]
fn a_reminder_is_private_to_the_person_who_set_it() {
    let s = setup();
    let ann_on_kitchen = actor("kitchen", true);
    let guest = actor("kitchen", false);
    let tools = heem_modules::timers::tools(s.timers.clone());
    let tool = tools
        .iter()
        .find(|tool| tool.spec().name == "timers.set_reminder")
        .unwrap();
    let ctx = ToolContext {
        actor: ann_on_kitchen.clone(),
        assistant: AssistantId("assistant-1".to_owned()),
        capabilities: Default::default(),
    };
    let set = block_on(tool.call(&ctx, json!({ "time": "07:30", "text": "pills" }))).unwrap();
    let id = heem_core::timers::TimerId(set["id"].as_str().unwrap().to_owned());

    assert!(block_on(s.timers.list(&guest)).unwrap().is_empty());
    assert!(block_on(s.timers.cancel(&guest, &id)).is_err());
    assert_eq!(block_on(s.timers.list(&ann_on_kitchen)).unwrap().len(), 1);
    assert!(block_on(s.timers.cancel(&ann_on_kitchen, &id)).is_ok());
}

#[test]
fn a_timer_that_fell_due_while_the_server_was_down_rings_once() {
    let s = setup();
    set_timer(&s.timers, actor("kitchen", true));

    s.clock.advance(600_000);
    let restarted = s.restart();
    // It waits for the devices to reconnect first.
    block_on(restarted.tick());
    assert!(
        s.inboxes
            .take_of::<NotificationDelivered>("kitchen")
            .is_empty()
    );
    s.clock.advance(RESTART_WAIT_MS as u64);
    block_on(restarted.tick());
    block_on(restarted.tick());
    assert_eq!(
        s.inboxes.take_of::<NotificationDelivered>("kitchen").len(),
        1
    );
}

#[test]
fn a_finished_timer_is_deleted_after_a_week_and_an_alarm_ahead_keeps_its_day() {
    use heem_core::timers::{FINISHED_KEPT_MS, NewTimer, TimerKind as CoreKind};
    let s = setup();
    set_timer(&s.timers, actor("kitchen", true));
    let alarm = block_on(s.timers.set(
        &actor("kitchen", true),
        NewTimer {
            kind: CoreKind::Alarm,
            label: "airport".to_owned(),
            duration_ms: None,
            minute_of_day: Some(420),
            due_date: "1970-02-28".parse().ok(),
            repeat_days: Vec::new(),
            ring_on: None,
        },
    ))
    .unwrap();
    s.clock.advance(60_000);
    block_on(s.timers.tick());
    let ring = s.inboxes.take_of::<NotificationDelivered>("kitchen");
    let acted = Envelope::new(
        MessageId(1),
        &NotificationActed {
            notification_id: ring[0].notification.notification_id.clone(),
            action: NotificationAction::Acknowledge,
            acted_at: None,
        },
    )
    .unwrap();
    assert!(s.timers.handle(&acted, true));

    // Both survive a restart: the finished one for a week, with its time.
    let restarted = s.restart();
    let held = restarted.household_timers();
    assert_eq!(held.len(), 2);
    assert_eq!(held[0], alarm);
    assert_eq!(held[1].finished_at, Some(Timestamp(START + 60_000)));
    s.clock.advance(FINISHED_KEPT_MS as u64 - 1);
    assert!(!block_on(restarted.tick()));
    assert_eq!(restarted.household_timers().len(), 2);

    // It looks once an hour, and tells the devices.
    s.clock.advance(3_600_000);
    assert!(block_on(restarted.tick()));
    assert_eq!(restarted.household_timers(), vec![alarm]);
    assert_eq!(
        log_kinds(&s.db, &LogId::Household).last().unwrap(),
        "timer.cancelled"
    );
    assert_eq!(s.restart().household_timers().len(), 1);
}

/// The kinds of the events in a log, in order.
fn log_kinds(db: &Database, log: &LogId) -> Vec<String> {
    db.with(|c| {
        let mut statement = c.prepare("SELECT kind FROM events WHERE log = ?1 ORDER BY seq")?;
        statement
            .query_map([log_key(log)], |row| row.get(0))?
            .collect()
    })
    .unwrap()
}

#[test]
fn a_set_through_the_tool_is_logged_in_the_right_log() {
    let s = setup();
    set_timer(&s.timers, actor("kitchen", true));
    assert_eq!(log_kinds(&s.db, &LogId::Household), ["timer.set"]);

    let tools = heem_modules::timers::tools(s.timers.clone());
    let tool = tools
        .iter()
        .find(|tool| tool.spec().name == "timers.set_reminder")
        .unwrap();
    let ctx = ToolContext {
        actor: actor("kitchen", true),
        assistant: AssistantId("assistant-1".to_owned()),
        capabilities: Default::default(),
    };
    block_on(tool.call(&ctx, json!({ "time": "07:30", "text": "pills" }))).unwrap();
    assert_eq!(log_kinds(&s.db, &LogId::Person(ann())), ["timer.set"]);
    assert_eq!(log_kinds(&s.db, &LogId::Household), ["timer.set"]);
}

const ID1: &str = "00000000-0000-4000-8000-000000000001";
const ID2: &str = "00000000-0000-4000-8000-000000000002";

/// A device's `timer.set` for a 60 second timer it started at `START`.
fn pushed_set(id: &str) -> NewEvent {
    let set = TimerSet {
        timer_id: TimerId(id.to_owned()),
        kind: TimerKind::Timer,
        label: String::new(),
        set_by: None,
        set_on: device("kitchen"),
        ring_on: Some(device("kitchen")),
        duration_ms: Some(60_000),
        minute_of_day: None,
        due_date: None,
        repeat_days: Vec::new(),
        started_at: Some(Timestamp(START - 10_000)),
        next_due_at: None,
    };
    NewEvent {
        change: Some(ChangeId(format!("change-{id}"))),
        kind: "timer.set".to_owned(),
        record_key: Some(format!("timer:{id}")),
        based_on: None,
        creates_record: false,
        by: None,
        data: serde_json::to_value(set).unwrap(),
    }
}

fn pushed_rang(id: &str, due_at: i64) -> NewEvent {
    let rang = TimerRangOnDevice {
        timer_id: TimerId(id.to_owned()),
        due_at: Timestamp(due_at),
        device: device("kitchen"),
        rang_at: Timestamp(due_at),
    };
    NewEvent {
        change: Some(ChangeId(format!("rang-{id}"))),
        kind: "timer.rang_on_device".to_owned(),
        record_key: Some(format!("timer:{id}")),
        based_on: None,
        creates_record: false,
        by: None,
        data: serde_json::to_value(rang).unwrap(),
    }
}

/// The timers' event log, pushed to from the kitchen unless a test says otherwise.
struct PushedLog(TimersEventLog);

impl PushedLog {
    /// A change pushed by the kitchen.
    async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        self.append_as("kitchen", log, event).await
    }

    async fn append_as(
        &self,
        pusher: &str,
        log: &LogId,
        event: NewEvent,
    ) -> Result<Appended, PortError> {
        self.0.append_from(&device(pusher), log, event).await
    }
}

fn event_log(s: &Setup) -> PushedLog {
    let inner = SqliteEventLog::new(
        s.db.clone(),
        Arc::new(MemoryDevices::new()),
        s.clock.clone(),
    );
    PushedLog(TimersEventLog::new(Arc::new(inner), s.timers.clone()))
}

#[test]
fn a_timer_a_device_made_is_accepted_once_and_then_rings() {
    let s = setup();
    let log = event_log(&s);
    let first = block_on(log.append(&LogId::Household, pushed_set(ID1))).unwrap();
    assert!(matches!(first, Appended::Stored(_)));
    // A new change for the same id is refused, with the timer that stands.
    let mut again = pushed_set(ID1);
    again.change = Some(ChangeId("other".into()));
    let second = block_on(log.append(&LogId::Household, again)).unwrap();
    assert!(matches!(
        second,
        Appended::Refused {
            current: Some(_),
            version: Version(1)
        }
    ));
    // The same change again is a resend.
    let resend = block_on(log.append(&LogId::Household, pushed_set(ID1))).unwrap();
    assert!(matches!(resend, Appended::Duplicate(_)));
    // A timer event the device may not push is refused.
    let mut rang = pushed_set("x");
    rang.kind = "timer.rang".to_owned();
    assert!(matches!(
        block_on(log.append(&LogId::Household, rang)).unwrap(),
        Appended::Refused { .. }
    ));

    // Due at its start plus its duration, 50 seconds from now, and it rings on
    // the device it was set for.
    s.clock.advance(50_000);
    block_on(s.timers.tick());
    assert_eq!(
        s.inboxes.take_of::<NotificationDelivered>("kitchen").len(),
        1
    );
}

#[test]
fn a_device_ring_settles_the_fallback_ring_of_the_same_occurrence() {
    let s = setup();
    s.copies.0.lock().unwrap().insert(device("kitchen"));
    let log = event_log(&s);
    set_timer(&s.timers, actor("kitchen", true));
    s.disconnect("kitchen");
    s.clock.advance(60_000);
    block_on(s.timers.tick());
    let delivered = s.inboxes.take_of::<NotificationDelivered>("ann-phone");
    assert_eq!(delivered.len(), 1);
    let notification = delivered[0].notification.notification_id.clone();
    let id = block_on(s.timers.list(&actor("kitchen", true))).unwrap()[0]
        .id
        .0
        .clone();
    assert_eq!(
        block_on(s.timers.list(&actor("kitchen", true))).unwrap()[0].state,
        TimerState::Ringing
    );

    let due_at = START + 60_000;
    let stored = block_on(log.append(&LogId::Household, pushed_rang(&id, due_at))).unwrap();
    assert!(matches!(stored, Appended::Stored(_)));
    // The timer is done and the phone's notification is settled.
    assert!(
        block_on(s.timers.list(&actor("kitchen", true)))
            .unwrap()
            .is_empty()
    );
    let settled = s.notifications.notification(&notification).unwrap();
    assert_eq!(
        settled.section,
        heem_protocol::notifications::Section::Settled
    );
}

#[test]
fn another_person_stops_a_household_timer_and_settles_the_phones_ring() {
    let s = setup();
    let log = event_log(&s);
    set_timer(&s.timers, actor("kitchen", true));
    s.disconnect("kitchen");
    s.clock.advance(60_000);
    block_on(s.timers.tick());
    let delivered = s.inboxes.take_of::<NotificationDelivered>("ann-phone");
    assert_eq!(delivered.len(), 1);
    let notification = delivered[0].notification.notification_id.clone();
    let id = block_on(s.timers.list(&actor("kitchen", true))).unwrap()[0]
        .id
        .0
        .clone();

    let stop = |change: &str| NewEvent {
        change: Some(ChangeId(change.to_owned())),
        kind: "timer.stopped".to_owned(),
        record_key: Some(format!("timer:{id}")),
        based_on: None,
        creates_record: false,
        by: Some(PersonId("bob".to_owned())),
        data: json!({ "timer_id": id, "due_at": START + 60_000 }),
    };
    let stored = block_on(log.append_as("hall", &LogId::Household, stop("stop-1"))).unwrap();
    assert!(matches!(stored, Appended::Stored(_)));
    assert!(
        block_on(s.timers.list(&actor("kitchen", true)))
            .unwrap()
            .is_empty()
    );
    let settled = s.notifications.notification(&notification).unwrap();
    assert_eq!(
        settled.section,
        heem_protocol::notifications::Section::Settled
    );
    // The same occurrence again, as a new change, is a duplicate.
    let again = block_on(log.append_as("hall", &LogId::Household, stop("stop-2"))).unwrap();
    assert!(matches!(again, Appended::Duplicate(_)));
    assert_eq!(
        log_kinds(&s.db, &LogId::Household),
        ["timer.set", "timer.rang", "timer.stopped"]
    );
}

fn is_refused(appended: &Appended) -> bool {
    matches!(appended, Appended::Refused { .. })
}

/// A device's reminder for 07:30, in the log of `by`.
fn pushed_reminder(id: &str, by: Option<PersonId>) -> NewEvent {
    let mut event = pushed_set(id);
    let mut set: TimerSet = serde_json::from_value(event.data.clone()).unwrap();
    set.kind = TimerKind::Reminder;
    set.set_by = by.clone();
    set.ring_on = None;
    set.duration_ms = None;
    set.started_at = None;
    set.minute_of_day = Some(450);
    event.by = by;
    event.data = serde_json::to_value(set).unwrap();
    event
}

#[test]
fn a_set_naming_another_person_or_an_unknown_device_is_refused() {
    let s = setup();
    let log = event_log(&s);
    let mut other_person = pushed_set(ID1);
    other_person.by = Some(ann());
    assert!(is_refused(
        &block_on(log.append(&LogId::Household, other_person)).unwrap()
    ));
    let mut unknown = pushed_set(ID1);
    let mut set: TimerSet = serde_json::from_value(unknown.data.clone()).unwrap();
    set.ring_on = Some(device("nowhere"));
    unknown.data = serde_json::to_value(set).unwrap();
    assert!(is_refused(
        &block_on(log.append(&LogId::Household, unknown)).unwrap()
    ));
    // A set that names the kitchen as its device, pushed by the hall.
    assert!(is_refused(
        &block_on(log.append_as("hall", &LogId::Household, pushed_set(ID1))).unwrap()
    ));
    // The reminder of a person goes to that person's log only.
    let reminder = pushed_reminder(ID1, Some(ann()));
    assert!(is_refused(
        &block_on(log.append(&LogId::Household, reminder)).unwrap()
    ));
    assert!(log_kinds(&s.db, &LogId::Household).is_empty());
}

#[test]
fn a_ring_report_from_the_wrong_device_or_before_it_is_due_is_refused() {
    let s = setup();
    s.copies.0.lock().unwrap().insert(device("kitchen"));
    s.copies.0.lock().unwrap().insert(device("hall"));
    let log = event_log(&s);
    block_on(log.append(&LogId::Household, pushed_set(ID1))).unwrap();
    let due_at = START + 50_000;

    let mut from_hall = pushed_rang(ID1, due_at);
    let mut rang: TimerRangOnDevice = serde_json::from_value(from_hall.data.clone()).unwrap();
    rang.device = device("hall");
    from_hall.data = serde_json::to_value(rang).unwrap();
    s.clock.advance(50_000);
    assert!(is_refused(
        &block_on(log.append(&LogId::Household, from_hall)).unwrap()
    ));

    // The report names the kitchen, but the hall pushed it.
    assert!(is_refused(
        &block_on(log.append_as("hall", &LogId::Household, pushed_rang(ID1, due_at))).unwrap()
    ));
    // It claims to have rung before the deadline.
    let mut before = pushed_rang(ID1, due_at);
    let mut rang: TimerRangOnDevice = serde_json::from_value(before.data.clone()).unwrap();
    rang.rang_at = Timestamp(due_at - 1);
    before.data = serde_json::to_value(rang).unwrap();
    assert!(is_refused(
        &block_on(log.append(&LogId::Household, before)).unwrap()
    ));

    // Not due yet: the clock is behind the occurrence.
    let early = pushed_rang(ID1, due_at + 60_000);
    assert!(is_refused(
        &block_on(log.append(&LogId::Household, early)).unwrap()
    ));
    assert_eq!(log_kinds(&s.db, &LogId::Household), ["timer.set"]);

    // The right device, for the due occurrence, is stored once.
    let stored = block_on(log.append(&LogId::Household, pushed_rang(ID1, due_at))).unwrap();
    assert!(matches!(stored, Appended::Stored(_)));
    let mut again = pushed_rang(ID1, due_at);
    again.change = Some(ChangeId("rang-again".into()));
    assert!(matches!(
        block_on(log.append(&LogId::Household, again)).unwrap(),
        Appended::Duplicate(_)
    ));
}

#[test]
fn a_household_set_does_not_disclose_a_private_reminder_with_the_same_id() {
    let s = setup();
    let log = event_log(&s);
    let reminder = pushed_reminder(ID2, Some(ann()));
    assert!(matches!(
        block_on(log.append(&LogId::Person(ann()), reminder)).unwrap(),
        Appended::Stored(_)
    ));
    let mut clash = pushed_set(ID2);
    clash.change = Some(ChangeId("clash".into()));
    assert!(matches!(
        block_on(log.append(&LogId::Household, clash)).unwrap(),
        Appended::Refused { current: None, .. }
    ));
    // Her own log may see it.
    let mut own = pushed_reminder(ID2, Some(ann()));
    own.change = Some(ChangeId("own".into()));
    assert!(matches!(
        block_on(log.append(&LogId::Person(ann()), own)).unwrap(),
        Appended::Refused {
            current: Some(_),
            ..
        }
    ));
}

#[test]
fn the_logged_set_carries_the_due_time_the_server_computed() {
    let s = setup();
    let log = event_log(&s);
    block_on(log.append(&LogId::Household, pushed_set(ID1))).unwrap();
    let logged: String =
        s.db.with(|c| {
            c.query_row(
                "SELECT event_json FROM events WHERE log = 'household'",
                [],
                |row| row.get(0),
            )
        })
        .unwrap();
    let set: TimerSet = serde_json::from_str(&logged).unwrap();
    assert_eq!(set.next_due_at, Some(Timestamp(START + 50_000)));
    assert_eq!(set.started_at, Some(Timestamp(START - 10_000)));
}

#[test]
fn a_stale_cancel_is_refused_and_the_timer_stays() {
    let s = setup();
    let log = event_log(&s);
    block_on(log.append(&LogId::Household, pushed_set(ID1))).unwrap();
    let mut cancel = pushed_set(ID1);
    cancel.change = Some(ChangeId("cancel".into()));
    cancel.kind = "timer.cancelled".to_owned();
    cancel.based_on = Some(Version(0));
    cancel.data = json!({ "timer_id": ID1 });
    // Another device than the one that set it: its change after the set is not
    // its own chain, so it is stale.
    assert!(is_refused(
        &block_on(log.append_as("hall", &LogId::Household, cancel)).unwrap()
    ));
    let rows: i64 =
        s.db.with(|c| c.query_row("SELECT COUNT(*) FROM timers", [], |row| row.get(0)))
            .unwrap();
    assert_eq!(rows, 1);
    assert_eq!(
        block_on(s.timers.list(&actor("kitchen", false)))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(log_kinds(&s.db, &LogId::Household), ["timer.set"]);
}

#[test]
fn an_edit_of_a_timer_a_tool_set_for_the_device_is_not_a_continuation_of_its_own_set() {
    let s = setup();
    // The assistant sets the timer on the kitchen device: `set_on` is the
    // kitchen, but the server wrote the set, the kitchen never pushed it.
    set_timer(&s.timers, actor("kitchen", false));
    let id = s.timers.household_timers().remove(0).id.0;
    let log = event_log(&s);
    let pause = NewEvent {
        change: Some(ChangeId("pause".into())),
        kind: "timer.paused".to_owned(),
        record_key: Some(format!("timer:{id}")),
        based_on: Some(Version(0)),
        creates_record: false,
        by: None,
        data: json!({ "timer_id": id, "remaining_ms": 30_000 }),
    };
    assert!(is_refused(
        &block_on(log.append_as("kitchen", &LogId::Household, pause)).unwrap()
    ));
    assert_eq!(log_kinds(&s.db, &LogId::Household), ["timer.set"]);
}

#[test]
fn a_connected_device_with_its_own_copy_rings_itself_and_the_server_sends_nothing() {
    let s = setup();
    s.copies.0.lock().unwrap().insert(device("kitchen"));
    let log = event_log(&s);
    block_on(log.append(&LogId::Household, pushed_set(ID1))).unwrap();
    s.clock.advance(50_000);
    block_on(s.timers.tick());
    block_on(s.timers.tick());
    for name in DEVICES {
        assert!(
            s.inboxes.take_of::<NotificationDelivered>(name).is_empty(),
            "{name} was sent a ring"
        );
    }
    let actor = actor("kitchen", false);
    assert_eq!(block_on(s.timers.list(&actor)).unwrap().len(), 1);
    // The device's report finishes the timer.
    let stored = block_on(log.append(&LogId::Household, pushed_rang(ID1, START + 50_000))).unwrap();
    assert!(matches!(stored, Appended::Stored(_)));
    assert!(block_on(s.timers.list(&actor)).unwrap().is_empty());
}

/// The kitchen is a tablet: it holds its own copy, and must report its rings.
fn setup_with_a_tablet() -> Setup {
    let s = setup();
    s.copies.0.lock().unwrap().insert(device("kitchen"));
    s.copies.1.lock().unwrap().insert(device("kitchen"));
    s
}

#[test]
fn a_connected_tablet_that_does_not_report_its_ring_is_sent_it() {
    let s = setup_with_a_tablet();
    let log = event_log(&s);
    block_on(log.append(&LogId::Household, pushed_set(ID1))).unwrap();
    s.clock.advance(50_000);
    block_on(s.timers.tick());
    s.clock.advance(9_999);
    block_on(s.timers.tick());
    assert!(
        s.inboxes
            .take_of::<NotificationDelivered>("kitchen")
            .is_empty()
    );
    s.clock.advance(1);
    block_on(s.timers.tick());
    block_on(s.timers.tick());
    let sent = s.inboxes.take_of::<NotificationDelivered>("kitchen");
    assert_eq!(sent.len(), 1);
    // It rang after all: the report settles what was sent.
    block_on(log.append(&LogId::Household, pushed_rang(ID1, START + 50_000))).unwrap();
    let id = &sent[0].notification.notification_id;
    assert_eq!(
        s.notifications.notification(id).unwrap().section,
        Section::Settled
    );
}

/// The kitchen is a web app with its own copy.
fn setup_with_a_web_app() -> Setup {
    let s = setup();
    s.copies.0.lock().unwrap().insert(device("kitchen"));
    s.copies.2.lock().unwrap().insert(device("kitchen"));
    s
}

/// An alarm at 08:00 every day, set on the kitchen. Returns when it is first due.
fn push_daily_alarm(s: &Setup) -> Timestamp {
    let mut alarm = pushed_set(ID2);
    let mut set: TimerSet = serde_json::from_value(alarm.data.clone()).unwrap();
    set.kind = TimerKind::Alarm;
    set.duration_ms = None;
    set.started_at = None;
    set.minute_of_day = Some(8 * 60);
    set.repeat_days = vec![
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];
    alarm.data = serde_json::to_value(set).unwrap();
    let stored = block_on(event_log(s).append(&LogId::Household, alarm)).unwrap();
    assert!(matches!(stored, Appended::Stored(_)));
    s.timers.household_timers()[0].next_due_at.unwrap()
}

#[test]
fn a_silent_web_app_has_the_phone_rung_after_ten_seconds() {
    let s = setup_with_a_web_app();
    set_timer(&s.timers, actor("kitchen", true));
    s.clock.advance(60_000 + 9_999);
    block_on(s.timers.tick());
    assert!(
        s.inboxes
            .take_of::<NotificationDelivered>("ann-phone")
            .is_empty()
    );
    s.clock.advance(1);
    block_on(s.timers.tick());
    block_on(s.timers.tick());
    assert_eq!(
        s.inboxes
            .take_of::<NotificationDelivered>("ann-phone")
            .len(),
        1
    );
    assert!(
        s.inboxes
            .take_of::<NotificationDelivered>("kitchen")
            .is_empty()
    );
}

#[test]
fn a_daily_alarm_that_fell_back_is_due_again_the_next_day() {
    let s = setup_with_a_web_app();
    let first = push_daily_alarm(&s);
    s.clock.set(Timestamp(first.0 + 10_000));
    block_on(s.timers.tick());
    assert_eq!(s.inboxes.take_of::<NotificationDelivered>("hall").len(), 1);
    let next = s.timers.household_timers()[0].next_due_at.unwrap();
    assert_eq!(next.0, first.0 + 86_400_000);
}

#[test]
fn a_silent_web_app_with_nobody_to_fall_back_to_may_report_late() {
    let s = setup_with_a_web_app();
    s.disconnect("hall");
    let first = push_daily_alarm(&s);
    s.clock.set(Timestamp(first.0 + 600_000));
    block_on(s.timers.tick());
    for name in DEVICES {
        assert!(
            s.inboxes.take_of::<NotificationDelivered>(name).is_empty(),
            "{name} was sent a ring"
        );
    }
    assert_eq!(s.timers.household_timers()[0].next_due_at, Some(first));
    let report =
        block_on(event_log(&s).append(&LogId::Household, pushed_rang(ID2, first.0))).unwrap();
    assert!(matches!(report, Appended::Stored(_)));
    let next = s.timers.household_timers()[0].next_due_at.unwrap();
    assert_eq!(next.0, first.0 + 86_400_000);
}

/// What the web app in the kitchen says about the occurrence of a timer due at `due`.
fn web_app_says(s: &Setup, id: &str, due: i64, kind: &str, more: serde_json::Value) {
    let mut data = json!({ "timer_id": id, "due_at": due, "device": "kitchen" });
    data.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    let event = NewEvent {
        change: Some(ChangeId(format!("{kind}-{more}"))),
        kind: kind.to_owned(),
        record_key: Some(format!("timer:{id}")),
        based_on: None,
        creates_record: false,
        by: None,
        data,
    };
    let answer = block_on(event_log(s).append(&LogId::Household, event)).unwrap();
    assert!(matches!(answer, Appended::Stored(_)), "{kind}: {answer:?}");
}

/// The web app in the kitchen rang the occurrence due at `due`, and somebody
/// snoozed it there. Returns when the snooze ends.
fn ring_and_snooze_on_the_web_app(s: &Setup, id: &str, due: i64) -> i64 {
    s.clock.set(Timestamp(due));
    let until = due + 600_000;
    web_app_says(
        s,
        id,
        due,
        "timer.rang_on_device",
        json!({ "rang_at": due }),
    );
    let snoozed_until = json!({ "snoozed_until": until });
    web_app_says(s, id, due, "timer.snoozed_on_device", snoozed_until);
    until
}

const SNOOZED_DUE: i64 = START + 50_000;

/// Ann's timer, snoozed on the web app in the kitchen. And when the snooze ends.
fn setup_with_a_snoozed_web_app() -> (Setup, i64) {
    let s = setup_with_a_web_app();
    let mut set = pushed_set(ID1);
    set.data["set_by"] = json!("ann");
    set.by = Some(ann());
    block_on(event_log(&s).append(&LogId::Household, set)).unwrap();
    let until = ring_and_snooze_on_the_web_app(&s, ID1, SNOOZED_DUE);
    (s, until)
}

/// The rings a device was sent in a tick at `at`.
fn rings_at(s: &Setup, timers: &TimerService, at: i64, name: &str) -> Vec<NotificationId> {
    s.clock.set(Timestamp(at));
    block_on(timers.tick());
    s.inboxes
        .take_of::<NotificationDelivered>(name)
        .into_iter()
        .map(|delivered| delivered.notification.notification_id)
        .collect()
}

#[test]
fn a_web_app_silent_after_its_snooze_has_the_phone_rung_after_ten_seconds() {
    let (s, until) = setup_with_a_snoozed_web_app();
    assert!(rings_at(&s, &s.timers, until + 9_999, "ann-phone").is_empty());
    let rang = rings_at(&s, &s.timers, until + 10_000, "ann-phone");
    assert_eq!(rang.len(), 1);
    assert!(rings_at(&s, &s.timers, until + 11_000, "ann-phone").is_empty());
    assert_eq!(s.timers.household_timers()[0].state, TimerState::Ringing);

    // Stop on the phone ends it, and the web app hears of both.
    let acted = NotificationActed {
        notification_id: rang[0].clone(),
        action: NotificationAction::Acknowledge,
        acted_at: None,
    };
    assert!(
        s.timers
            .handle(&Envelope::new(MessageId(1), &acted).unwrap(), true)
    );
    assert_eq!(s.timers.household_timers()[0].state, TimerState::Done);
    let kinds = log_kinds(&s.db, &LogId::Household);
    assert!(
        kinds.ends_with(&["timer.rang".into(), "timer.stopped".into()]),
        "{kinds:?}"
    );
}

#[test]
fn a_web_app_that_is_gone_when_its_snooze_ends_has_the_phone_rung_at_once() {
    let (s, until) = setup_with_a_snoozed_web_app();
    s.disconnect("kitchen");
    assert!(rings_at(&s, &s.timers, until - 1, "ann-phone").is_empty());
    assert_eq!(rings_at(&s, &s.timers, until, "ann-phone").len(), 1);
}

#[test]
fn a_web_app_that_rings_again_in_time_keeps_the_others_silent() {
    let (s, until) = setup_with_a_snoozed_web_app();
    assert!(rings_at(&s, &s.timers, until + 5_000, "ann-phone").is_empty());
    let rang_at = json!({ "rang_at": until });
    web_app_says(&s, ID1, SNOOZED_DUE, "timer.rang_after_snooze", rang_at);
    assert!(rings_at(&s, &s.timers, until + 60_000, "ann-phone").is_empty());
}

#[test]
fn a_stop_during_the_snooze_of_a_web_app_rings_nobody() {
    let (s, until) = setup_with_a_snoozed_web_app();
    s.clock.set(Timestamp(SNOOZED_DUE + 60_000));
    let stop = json!({ "stopped_by_person": true, "stopped_at": SNOOZED_DUE + 60_000 });
    web_app_says(&s, ID1, SNOOZED_DUE, "timer.stopped", stop);
    assert!(rings_at(&s, &s.timers, until + 60_000, "ann-phone").is_empty());
}

#[test]
fn a_daily_alarm_that_fell_back_after_a_snooze_rings_the_next_day() {
    const DAY: i64 = 86_400_000;
    let s = setup_with_a_web_app();
    let monday = push_daily_alarm(&s).0;
    let until = ring_and_snooze_on_the_web_app(&s, ID2, monday);
    assert_eq!(rings_at(&s, &s.timers, until + 10_000, "hall").len(), 1);
    let held = s.timers.household_timers().remove(0);
    assert_eq!(held.next_due_at, Some(Timestamp(monday + DAY)));
    assert_eq!(
        rings_at(&s, &s.timers, monday + DAY + 10_000, "hall").len(),
        1
    );
}

#[test]
fn a_restart_keeps_the_snooze_of_a_web_app() {
    let (s, until) = setup_with_a_snoozed_web_app();
    // The snooze ended while the server was down: the web app may report first.
    let back = until + 60_000;
    s.clock.set(Timestamp(back));
    let restarted = s.restart();
    assert!(rings_at(&s, &restarted, back, "ann-phone").is_empty());
    let waited = back + RESTART_WAIT_MS;
    assert_eq!(rings_at(&s, &restarted, waited, "ann-phone").len(), 1);
}

#[test]
fn a_late_report_after_a_snooze_settles_the_phones_ring() {
    let (s, until) = setup_with_a_snoozed_web_app();
    let rang = rings_at(&s, &s.timers, until + 10_000, "ann-phone");
    let rang_at = json!({ "rang_at": until + 20_000 });
    web_app_says(&s, ID1, SNOOZED_DUE, "timer.rang_after_snooze", rang_at);
    let held = s.notifications.notification(&rang[0]).unwrap();
    assert_eq!(held.section, Section::Settled);
    assert_eq!(s.timers.household_timers()[0].state, TimerState::Done);
}

#[test]
fn a_snooze_heard_of_after_its_end_gives_the_web_app_ten_seconds_to_ring() {
    let (s, _) = setup_with_a_snoozed_web_app();
    // Snoozed once more, and the page slept through the end of that.
    let until = SNOOZED_DUE + 1_200_000;
    let heard = until + 60_000;
    let rang_at = json!({ "rang_at": SNOOZED_DUE + 600_000 });
    web_app_says(&s, ID1, SNOOZED_DUE, "timer.rang_after_snooze", rang_at);
    s.clock.set(Timestamp(heard));
    let snoozed = json!({ "snoozed_until": until });
    web_app_says(&s, ID1, SNOOZED_DUE, "timer.snoozed_on_device", snoozed);
    assert!(rings_at(&s, &s.timers, heard + 9_999, "ann-phone").is_empty());
    let waited = heard + 10_000;
    assert_eq!(rings_at(&s, &s.timers, waited, "ann-phone").len(), 1);
}

#[test]
fn a_ring_open_on_a_device_that_is_away_does_not_count_as_rung_after_a_snooze() {
    let s = setup_with_a_web_app();
    block_on(event_log(&s).append(&LogId::Household, pushed_set(ID1))).unwrap();
    // The page is away: the hall rings, and is snoozed.
    s.timers.device_disconnected(&device("kitchen"));
    let rang = rings_at(&s, &s.timers, SNOOZED_DUE, "hall");
    let until = Some(Timestamp(SNOOZED_DUE + 600_000));
    let snooze = NotificationActed {
        notification_id: rang[0].clone(),
        action: NotificationAction::Snooze { until },
        acted_at: None,
    };
    let snooze = Envelope::new(MessageId(1), &snooze).unwrap();
    assert!(s.notifications.handle(&actor("hall", false), &snooze));
    // The page is back, and was snoozed too. Then the hall goes away.
    s.timers.device_connected(&device("kitchen"));
    let until = ring_and_snooze_on_the_web_app(&s, ID1, SNOOZED_DUE);
    s.disconnect("hall");
    s.timers.device_connected(&device("porch"));
    s.notifications.device_connected(&device("porch"));
    s.clock.set(Timestamp(until));
    s.notifications.tick();
    assert_eq!(rings_at(&s, &s.timers, until + 10_000, "porch").len(), 1);
}

#[test]
fn a_stop_that_does_not_know_of_a_snooze_ends_only_that_of_a_web_app_and_only_later() {
    let is_taken = |s: Setup, after: i64| {
        matches!(
            stop_beside_an_unknown_snooze(&s, after),
            Appended::Stored(_)
        )
    };
    assert!(!is_taken(setup_with_a_web_app(), 5_000));
    assert!(is_taken(setup_with_a_web_app(), 20_000));
    // As it always was for an installed app.
    assert!(!is_taken(setup_with_a_tablet(), 5_000));
    assert!(!is_taken(setup_with_a_tablet(), 20_000));
}

/// The kitchen snoozes its ring 10 seconds after it was due. The hall, which saw
/// only the ring, stops it `after` it was due.
fn stop_beside_an_unknown_snooze(s: &Setup, after: i64) -> Appended {
    let log = event_log(s);
    block_on(log.append(&LogId::Household, pushed_set(ID1))).unwrap();
    s.clock.set(Timestamp(SNOOZED_DUE));
    block_on(log.append(&LogId::Household, pushed_rang(ID1, SNOOZED_DUE))).unwrap();
    // The hall saw the ring (version 3), not the snooze.
    let until = json!({ "snoozed_until": SNOOZED_DUE + 10_000 + 600_000 });
    s.clock.advance(30_000);
    web_app_says(s, ID1, SNOOZED_DUE, "timer.snoozed_on_device", until);
    let stop = NewEvent {
        change: Some(ChangeId("stop".to_owned())),
        kind: "timer.stopped".to_owned(),
        record_key: Some(format!("timer:{ID1}")),
        based_on: Some(Version(3)),
        creates_record: false,
        by: None,
        data: json!({
            "timer_id": ID1, "due_at": SNOOZED_DUE, "stopped_by_person": true,
            "stopped_at": SNOOZED_DUE + after,
        }),
    };
    block_on(log.append_as("hall", &LogId::Household, stop)).unwrap()
}

#[test]
fn a_web_app_may_edit_what_rang_elsewhere_after_its_snooze() {
    let s = setup_with_a_web_app();
    let log = event_log(&s);
    let first = push_daily_alarm(&s);
    let until = ring_and_snooze_on_the_web_app(&s, ID2, first.0);
    // It rang without home meanwhile, and so did the hall.
    assert_eq!(rings_at(&s, &s.timers, until + 10_000, "hall").len(), 1);
    let rang_at = json!({ "rang_at": until });
    web_app_says(&s, ID2, first.0, "timer.rang_after_snooze", rang_at);
    let rename = NewEvent {
        change: Some(ChangeId("rename".to_owned())),
        kind: "timer.changed".to_owned(),
        record_key: Some(format!("timer:{ID2}")),
        // Its own snooze is the last it knows: set, rang, the server's stop, snoozed.
        based_on: Some(Version(4)),
        creates_record: false,
        by: None,
        data: json!({ "timer_id": ID2, "label": "Soup" }),
    };
    let answer = block_on(log.append_as("kitchen", &LogId::Household, rename)).unwrap();
    assert!(matches!(answer, Appended::Stored(_)), "{answer:?}");
}

#[test]
fn a_late_report_of_a_tablet_keeps_the_snooze_made_on_a_phone() {
    let s = setup_with_a_tablet();
    let log = event_log(&s);
    let mut set = pushed_set(ID1);
    set.data["set_by"] = json!("ann");
    set.by = Some(ann());
    block_on(log.append(&LogId::Household, set)).unwrap();
    // The tablet is away: it rings itself, and the server rings Ann's phone.
    s.timers.device_disconnected(&device("kitchen"));
    s.clock.advance(50_000);
    block_on(s.timers.tick());
    let sent = s.inboxes.take_of::<NotificationDelivered>("ann-phone");
    let id = sent.last().unwrap().notification.notification_id.clone();
    let until = Timestamp(START + 50_000 + 600_000);
    let snooze = NotificationActed {
        notification_id: id.clone(),
        action: NotificationAction::Snooze { until: Some(until) },
        acted_at: None,
    };
    s.notifications.handle(
        &actor("ann-phone", true),
        &Envelope::new(MessageId(1), &snooze).unwrap(),
    );

    // The tablet is back, and tells that it rang.
    block_on(s.timers.tick());
    block_on(log.append(&LogId::Household, pushed_rang(ID1, START + 50_000))).unwrap();
    let held = s.notifications.notification(&id).unwrap();
    assert_ne!(held.section, Section::Settled);
    assert_eq!(held.snoozed_until, Some(until));

    // The snooze is over and the phone rings again: that ring is not the one
    // the tablet tells of, also when it tells once more.
    s.clock.advance(600_000);
    s.notifications.tick();
    block_on(s.timers.tick());
    assert_eq!(
        s.notifications.notification(&id).unwrap().snoozed_until,
        None
    );
    block_on(log.append(&LogId::Household, pushed_rang(ID1, START + 50_000))).unwrap();
    assert_eq!(
        s.notifications.notification(&id).unwrap().section,
        Section::NeedsAttention
    );
}

#[test]
fn a_stop_from_before_a_snooze_leaves_that_snooze() {
    let s = setup_with_a_tablet();
    let log = event_log(&s);
    let mut set = pushed_set(ID1);
    set.data["set_by"] = json!("ann");
    set.by = Some(ann());
    block_on(log.append(&LogId::Household, set)).unwrap();
    // The tablet is away: it rings itself, and the server rings Ann's phone.
    s.timers.device_disconnected(&device("kitchen"));
    s.clock.advance(50_000);
    block_on(s.timers.tick());
    let sent = s.inboxes.take_of::<NotificationDelivered>("ann-phone");
    let id = sent.last().unwrap().notification.notification_id.clone();
    let due = START + 50_000;
    let act = |action, acted_at: Option<i64>| {
        let acted = NotificationActed {
            notification_id: id.clone(),
            action,
            acted_at: acted_at.map(Timestamp),
        };
        let envelope = Envelope::new(MessageId(1), &acted).unwrap();
        s.notifications.handle(&actor("ann-phone", true), &envelope);
    };
    let stop = |change: &str, stopped_at: i64| {
        let event = NewEvent {
            change: Some(ChangeId(change.to_owned())),
            kind: "timer.stopped".to_owned(),
            record_key: Some(format!("timer:{ID1}")),
            based_on: None,
            creates_record: false,
            by: None,
            data: json!({
                "timer_id": ID1, "due_at": due, "stopped_by_person": true,
                "stopped_at": stopped_at,
            }),
        };
        block_on(log.append(&LogId::Household, event)).unwrap()
    };
    let is_open = || s.notifications.notification(&id).unwrap().section != Section::Settled;

    // Stopped on the tablet at 5 s, snoozed on the phone at 20 s. Then the
    // tablet is back, and tells both of its ring and of its stop.
    s.clock.advance(20_000);
    let until = Timestamp(due + 20_000 + 600_000);
    act(NotificationAction::Snooze { until: Some(until) }, None);
    s.clock.advance(10_000);
    block_on(log.append(&LogId::Household, pushed_rang(ID1, due))).unwrap();
    assert!(matches!(stop("old", due + 5_000), Appended::Stored(_)));
    let held = s.notifications.notification(&id).unwrap();
    assert_eq!(held.snoozed_until, Some(until));
    // An old stop on another phone of Ann's leaves it too, now and once it
    // rings again.
    act(NotificationAction::Acknowledge, Some(due + 6_000));
    assert!(is_open());
    s.clock.advance(600_000);
    s.notifications.tick();
    act(NotificationAction::Acknowledge, Some(due + 6_000));
    assert!(is_open());
    assert!(matches!(
        stop("old-again", due + 7_000),
        Appended::Duplicate(_)
    ));
    assert!(is_open());

    // A stop of what rings now ends it, though the log has a stop already.
    assert!(matches!(stop("new", due + 630_000), Appended::Stored(_)));
    assert!(!is_open());
}

#[test]
fn a_ring_that_a_device_snoozed_after_a_stop_can_be_stopped_again() {
    let s = setup_with_a_tablet();
    let log = event_log(&s);
    let due = START + 50_000;
    block_on(log.append(&LogId::Household, pushed_set(ID1))).unwrap();
    s.clock.advance(100_000);
    block_on(log.append(&LogId::Household, pushed_rang(ID1, due))).unwrap();
    let push = |kind: &str, data: serde_json::Value| {
        let event = NewEvent {
            change: Some(ChangeId(data.to_string())),
            kind: kind.to_owned(),
            record_key: Some(format!("timer:{ID1}")),
            based_on: None,
            creates_record: false,
            by: None,
            data,
        };
        block_on(log.append(&LogId::Household, event)).unwrap()
    };
    let stop = |stopped_at: i64| {
        push(
            "timer.stopped",
            json!({
                "timer_id": ID1, "due_at": due, "stopped_by_person": true,
                "stopped_at": stopped_at,
            }),
        )
    };
    assert!(matches!(stop(due + 5_000), Appended::Stored(_)));
    let snoozed = push(
        "timer.snoozed_on_device",
        json!({
            "timer_id": ID1, "due_at": due, "device": "kitchen",
            "snoozed_until": due + 10_000 + 600_000,
        }),
    );
    assert!(matches!(snoozed, Appended::Stored(_)));
    // The tablet has to hear of the later stop. Once is enough.
    assert!(matches!(stop(due + 20_000), Appended::Stored(_)));
    assert!(matches!(stop(due + 21_000), Appended::Duplicate(_)));
}

/// A notification sender whose first send can be held open, to change things
/// while a ring is on its way.
#[derive(Default)]
struct GatedSender {
    count: Mutex<u32>,
    /// The first send waits until this resolves.
    gate: Mutex<Option<tokio::sync::oneshot::Receiver<()>>>,
    /// Every notification sent, as soon as the send starts.
    sent: Mutex<Vec<NotificationId>>,
}

#[async_trait::async_trait]
impl NotificationSender for GatedSender {
    async fn send(
        &self,
        _actor: &Actor,
        _request: SendRequest,
    ) -> Result<NotificationId, PortError> {
        let id = {
            let mut count = self.count.lock().unwrap();
            *count += 1;
            NotificationId(format!("n{count}"))
        };
        self.sent.lock().unwrap().push(id.clone());
        let gate = self.gate.lock().unwrap().take();
        if let Some(gate) = gate {
            let _ = gate.await;
        }
        Ok(id)
    }
}

/// A settler that remembers what it settled.
#[derive(Default)]
struct RecordingSettler(Mutex<Vec<NotificationId>>);

impl RingSettler for RecordingSettler {
    fn acknowledge(&self, notification: &NotificationId) {
        self.0.lock().unwrap().push(notification.clone());
    }

    fn snoozed_until(&self, _notification: &NotificationId) -> Option<Timestamp> {
        None
    }

    fn snoozed_at(&self, _notification: &NotificationId) -> Option<Timestamp> {
        None
    }

    fn snooze_siblings(&self, _ring: &NotificationId) {}

    fn snooze(&self, _notification: &NotificationId, _until: Timestamp) {}

    fn open_rings(&self) -> Vec<NotificationId> {
        Vec::new()
    }

    fn is_open(&self, notification: &NotificationId) -> bool {
        !self.0.lock().unwrap().contains(notification)
    }
}

struct Gated {
    timers: TimerService,
    sender: Arc<GatedSender>,
    settler: Arc<RecordingSettler>,
    clock: Arc<FakeClock>,
    db: Database,
}

impl Gated {
    /// A change pushed by `pusher`, straight to the service.
    fn push(&self, pusher: &str, event: NewEvent) -> Appended {
        self.timers
            .device_change(&device(pusher), &LogId::Household, event)
            .unwrap()
    }

    /// Hold the next send open. Send on the returned end to let it go.
    fn hold_next_send(&self) -> tokio::sync::oneshot::Sender<()> {
        let (open, gate) = tokio::sync::oneshot::channel();
        *self.sender.gate.lock().unwrap() = Some(gate);
        open
    }

    fn sent(&self) -> Vec<NotificationId> {
        self.sender.sent.lock().unwrap().clone()
    }

    fn settled(&self) -> Vec<NotificationId> {
        self.settler.0.lock().unwrap().clone()
    }

    fn acknowledge(&self, notification: &NotificationId) {
        let envelope = Envelope::new(
            MessageId(1),
            &NotificationActed {
                notification_id: notification.clone(),
                action: NotificationAction::Acknowledge,
                acted_at: None,
            },
        )
        .unwrap();
        self.timers.handle(&envelope, true);
    }

    /// Run one tick, doing `meanwhile` while its first send is held open.
    fn tick_with(&self, meanwhile: impl FnOnce()) {
        let open = self.hold_next_send();
        block_on(async {
            let mut tick = std::pin::pin!(self.timers.tick());
            assert!(futures::poll!(&mut tick).is_pending());
            meanwhile();
            open.send(()).unwrap();
            tick.await;
        });
    }
}

/// A device timer set on the kitchen, which holds its own copy and is away,
/// so it falls back to the two connected household devices, hall and porch.
/// The clock is at its due time, `START + 50_000`.
fn gated() -> Gated {
    gated_with(FixedOffsetCalendar { offset_minutes: 0 })
}

/// As [`gated`], with the household's calendar.
fn gated_with(calendar: FixedOffsetCalendar) -> Gated {
    let db = Database::open_in_memory().unwrap();
    let clock = Arc::new(FakeClock::new(Timestamp(START)));
    let sender = Arc::new(GatedSender::default());
    let settler = Arc::new(RecordingSettler::default());
    let copies = Arc::new(OwnCopies::default());
    copies.0.lock().unwrap().insert(device("kitchen"));
    let timers = TimerService::new(
        db.clone(),
        clock.clone(),
        Arc::new(directory()),
        Arc::new(calendar),
        sender.clone(),
    )
    .unwrap()
    .with_own_copies(copies)
    .with_settler(settler.clone());
    for name in ["hall", "porch", "ann-phone"] {
        timers.device_connected(&device(name));
    }
    let g = Gated {
        timers,
        sender,
        settler,
        clock,
        db,
    };
    assert!(matches!(
        g.push("kitchen", pushed_set(ID1)),
        Appended::Stored(_)
    ));
    g.clock.advance(50_000);
    g
}

fn listed(g: &Gated) -> Vec<heem_core::timers::Timer> {
    block_on(g.timers.list(&actor("kitchen", false))).unwrap()
}

#[test]
fn a_report_during_the_fallback_send_settles_the_fallback_and_stops_the_rest() {
    let g = gated();
    g.tick_with(|| {
        let report = g.push("kitchen", pushed_rang(ID1, START + 50_000));
        assert!(matches!(report, Appended::Stored(_)));
    });
    // The hall's send was under way; the porch is never sent the settled occurrence.
    assert_eq!(g.sent().len(), 1);
    assert_eq!(g.settled(), g.sent());
    // The report finished the timer, and no ring changed it after.
    assert!(listed(&g).is_empty());
    assert_eq!(
        log_kinds(&g.db, &LogId::Household),
        ["timer.set", "timer.rang_on_device", "timer.stopped"]
    );
    // The rings are kept, settled, so the occurrence stays known.
    let open: i64 =
        g.db.with(|c| {
            c.query_row(
                "SELECT COUNT(*) FROM timer_rings WHERE settled_at IS NULL",
                [],
                |row| row.get(0),
            )
        })
        .unwrap();
    assert_eq!(open, 0);
}

#[test]
fn a_cancel_during_the_send_keeps_no_ring_and_settles_it() {
    let g = gated();
    g.tick_with(|| {
        let cancel = NewEvent {
            change: Some(ChangeId("cancel".into())),
            kind: "timer.cancelled".to_owned(),
            record_key: Some(format!("timer:{ID1}")),
            based_on: Some(Version(1)),
            creates_record: false,
            by: None,
            data: json!({ "timer_id": ID1 }),
        };
        assert!(matches!(g.push("kitchen", cancel), Appended::Stored(_)));
    });
    assert_eq!(g.settled(), g.sent());
    let rings: i64 =
        g.db.with(|c| c.query_row("SELECT COUNT(*) FROM timer_rings", [], |row| row.get(0)))
            .unwrap();
    assert_eq!(rings, 0);
}

#[test]
fn a_cancel_through_the_tool_during_the_send_stops_the_rest_of_the_fan_out() {
    let g = gated();
    g.tick_with(|| {
        let id = heem_core::timers::TimerId(ID1.to_owned());
        futures::FutureExt::now_or_never(g.timers.cancel(&actor("hall", false), &id))
            .expect("the cancel does not wait")
            .unwrap();
    });
    // The first send was under way; the other target is never sent the ring.
    assert_eq!(g.sent().len(), 1);
    assert_eq!(g.settled(), g.sent());
}

#[test]
fn an_acknowledgment_before_the_ring_is_recorded_stops_the_timer() {
    let g = gated();
    g.tick_with(|| {
        let first = g.sent()[0].clone();
        g.acknowledge(&first);
    });
    assert!(listed(&g).is_empty());
    // The other ring of the occurrence is settled with the acknowledged one.
    assert_eq!(g.settled(), vec![g.sent()[1].clone()]);
    assert_eq!(
        log_kinds(&g.db, &LogId::Household),
        ["timer.set", "timer.rang", "timer.rang", "timer.stopped"]
    );
}

#[test]
fn acknowledging_one_fallback_leaves_the_other_for_a_later_report() {
    let g = gated();
    block_on(g.timers.tick());
    let sent = g.sent();
    assert_eq!(sent.len(), 2);
    g.acknowledge(&sent[0]);
    assert!(listed(&g).is_empty());
    // The kitchen rang it itself, and reports it when it is back.
    let report = g.push("kitchen", pushed_rang(ID1, START + 50_000));
    assert!(matches!(report, Appended::Stored(_)));
    assert_eq!(g.settled(), vec![sent[1].clone()]);
}

#[test]
fn no_ring_is_queued_for_a_device_with_its_own_copy() {
    let s = setup();
    s.copies.0.lock().unwrap().insert(device("kitchen"));
    set_timer(&s.timers, actor("kitchen", false));
    s.disconnect("kitchen");
    s.disconnect("hall");
    s.disconnect("ann-phone");
    s.clock.advance(60_000);
    block_on(s.timers.tick());
    assert!(
        s.inboxes
            .take_of::<NotificationDelivered>("kitchen")
            .is_empty()
    );
    // It stays due, and rings when a household device is there.
    s.timers.device_connected(&device("hall"));
    s.notifications.device_connected(&device("hall"));
    block_on(s.timers.tick());
    assert_eq!(s.inboxes.take_of::<NotificationDelivered>("hall").len(), 1);
}

#[test]
fn a_report_of_an_own_repeating_alarm_logs_the_servers_next_time() {
    // A household five hours behind UTC.
    let g = gated_with(FixedOffsetCalendar {
        offset_minutes: -300,
    });
    g.timers.device_connected(&device("kitchen"));
    let mut alarm = pushed_set(ID2);
    let mut set: TimerSet = serde_json::from_value(alarm.data.clone()).unwrap();
    set.kind = TimerKind::Alarm;
    set.duration_ms = None;
    set.started_at = None;
    set.minute_of_day = Some(8 * 60);
    set.repeat_days = vec![
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];
    alarm.data = serde_json::to_value(set).unwrap();
    assert!(matches!(g.push("kitchen", alarm), Appended::Stored(_)));
    let alarm_id = heem_core::timers::TimerId(ID2.to_owned());
    let due_at = listed(&g)
        .into_iter()
        .find(|timer| timer.id == alarm_id)
        .unwrap()
        .next_due_at
        .unwrap();
    g.clock.set(due_at);

    let report = g.push("kitchen", pushed_rang(ID2, due_at.0));
    assert!(matches!(report, Appended::Stored(_)));
    let next = listed(&g)
        .into_iter()
        .find(|timer| timer.id == alarm_id)
        .unwrap()
        .next_due_at;
    assert!(next.is_some_and(|next| next > due_at));
    let stops: Vec<TimerStopped> =
        g.db.with(|c| {
            let mut statement = c.prepare(
                "SELECT event_json FROM events WHERE log = 'household' AND kind = 'timer.stopped'",
            )?;
            statement
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()
        })
        .unwrap()
        .iter()
        .map(|json| serde_json::from_str(json).unwrap())
        .collect();
    assert_eq!(stops.len(), 1);
    assert_eq!(stops[0].due_at, due_at);
    assert_eq!(stops[0].next_due_at, next);
    // The server's own stop is not a person's: a person's stop of that
    // occurrence is still logged, and a second one is a duplicate of it.
    assert!(!stops[0].stopped_by_person);
    let stop = |change: &str| NewEvent {
        change: Some(ChangeId(change.to_owned())),
        kind: "timer.stopped".to_owned(),
        record_key: Some(format!("timer:{ID2}")),
        based_on: None,
        creates_record: false,
        by: None,
        data: json!({ "timer_id": ID2, "due_at": due_at.0 }),
    };
    assert!(matches!(
        g.push("kitchen", stop("stop")),
        Appended::Stored(_)
    ));
    assert!(matches!(
        g.push("hall", stop("stop-again")),
        Appended::Duplicate(_)
    ));
}

#[test]
fn a_report_from_a_device_whose_clock_runs_ahead_is_accepted() {
    let g = gated();
    let due_at = START + 50_000;
    g.timers.device_connected(&device("kitchen"));
    // The kitchen runs three seconds fast: it rang at its deadline and reports
    // before the server's clock gets there.
    g.clock.set(Timestamp(due_at - 3_000));
    let report = g.push("kitchen", pushed_rang(ID1, due_at));
    assert!(matches!(report, Appended::Stored(_)));
    assert!(listed(&g).is_empty());
    // Once the kitchen is away and the occurrence falls due, nothing falls back.
    g.timers.device_disconnected(&device("kitchen"));
    g.clock.set(Timestamp(due_at + 1_000));
    block_on(g.timers.tick());
    assert!(g.sent().is_empty());
}

/// Push a cancel of the gated timer from the hall, based on the version the
/// record has now.
fn push_cancel(g: &Gated) -> Appended {
    let cancel = |version| NewEvent {
        change: Some(ChangeId("cancel".into())),
        kind: "timer.cancelled".to_owned(),
        record_key: Some(format!("timer:{ID1}")),
        based_on: Some(version),
        creates_record: false,
        by: None,
        data: json!({ "timer_id": ID1 }),
    };
    match g.push("hall", cancel(Version(0))) {
        Appended::Refused { version, .. } => g.push("hall", cancel(version)),
        other => other,
    }
}

#[test]
fn a_pushed_cancel_settles_the_queued_rings() {
    let g = gated();
    block_on(g.timers.tick());
    assert_eq!(g.sent().len(), 2);
    assert!(g.settled().is_empty());
    assert!(matches!(push_cancel(&g), Appended::Stored(_)));
    assert_eq!(g.settled(), g.sent());
}

#[test]
fn a_cancel_through_the_tool_settles_the_queued_rings() {
    let g = gated();
    block_on(g.timers.tick());
    assert_eq!(g.sent().len(), 2);
    let id = heem_core::timers::TimerId(ID1.to_owned());
    block_on(g.timers.cancel(&actor("hall", false), &id)).unwrap();
    assert_eq!(g.settled(), g.sent());
}

#[test]
fn a_stale_label_edit_does_not_bring_back_the_deadline_that_rang() {
    let g = gated();
    g.timers.device_connected(&device("kitchen"));
    let mut alarm = pushed_set(ID2);
    let mut set: TimerSet = serde_json::from_value(alarm.data.clone()).unwrap();
    set.kind = TimerKind::Alarm;
    set.duration_ms = None;
    set.started_at = None;
    set.minute_of_day = Some(8 * 60);
    set.repeat_days = vec![
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];
    alarm.data = serde_json::to_value(set).unwrap();
    assert!(matches!(g.push("kitchen", alarm), Appended::Stored(_)));
    let alarm_id = heem_core::timers::TimerId(ID2.to_owned());
    let due_at = listed(&g)
        .into_iter()
        .find(|timer| timer.id == alarm_id)
        .unwrap()
        .next_due_at
        .unwrap();
    g.clock.set(due_at);
    assert!(matches!(
        g.push("kitchen", pushed_rang(ID2, due_at.0)),
        Appended::Stored(_)
    ));
    let tuesday = listed(&g)
        .into_iter()
        .find(|timer| timer.id == alarm_id)
        .unwrap()
        .next_due_at
        .unwrap();
    assert!(tuesday > due_at);

    // A label edit from before the ring, with the deadline that rang.
    let edit = NewEvent {
        change: Some(ChangeId("label".to_owned())),
        kind: "timer.changed".to_owned(),
        record_key: Some(format!("timer:{ID2}")),
        // The alarm's own set is the second event of the log.
        based_on: Some(Version(2)),
        creates_record: false,
        by: None,
        data: json!({ "timer_id": ID2, "label": "wake", "next_due_at": due_at.0 }),
    };
    let pushed = g.push("kitchen", edit);
    assert!(matches!(pushed, Appended::Stored(_)), "{pushed:?}");
    let held = listed(&g)
        .into_iter()
        .find(|timer| timer.id == alarm_id)
        .unwrap();
    assert_eq!(held.label, "wake");
    assert_eq!(held.next_due_at, Some(tuesday));
}

#[test]
fn a_stop_older_than_another_devices_change_or_ahead_of_the_history_is_refused() {
    let g = gated();
    let due_at = START + 50_000;
    // Another device edits the label on the set (version 1), then the kitchen
    // server rings, before the kitchen's stop arrives.
    let edit = NewEvent {
        change: Some(ChangeId("label".to_owned())),
        kind: "timer.changed".to_owned(),
        record_key: Some(format!("timer:{ID1}")),
        based_on: Some(Version(1)),
        creates_record: false,
        by: None,
        data: json!({ "timer_id": ID1, "label": "tea" }),
    };
    assert!(matches!(g.push("hall", edit), Appended::Stored(_)));
    block_on(g.timers.tick());
    assert!(!g.sent().is_empty());
    let stop = |based_on| NewEvent {
        change: Some(ChangeId(format!("stop-{based_on}"))),
        kind: "timer.stopped".to_owned(),
        record_key: Some(format!("timer:{ID1}")),
        based_on: Some(Version(based_on)),
        creates_record: false,
        by: None,
        data: json!({ "timer_id": ID1, "due_at": due_at }),
    };
    // Based on the set, behind the label edit: refused. A guess ahead of the
    // history is refused too.
    assert!(is_refused(&g.push("kitchen", stop(1))));
    assert!(is_refused(&g.push("kitchen", stop(99))));
    let held = listed(&g);
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].label, "tea");
}

#[test]
fn one_more_minute_queued_before_the_ring_is_accepted_after_a_fallback_ring() {
    let g = gated();
    let due_at = START + 50_000;
    // The server rings the household devices, the phone among them, as a fallback.
    block_on(g.timers.tick());
    assert!(!g.sent().is_empty());
    // The kitchen then reports its own ring, and pushes the minute it queued
    // before it, based on the set (version 1).
    assert!(matches!(
        g.push("kitchen", pushed_rang(ID1, due_at)),
        Appended::Stored(_)
    ));
    let extend = NewEvent {
        change: Some(ChangeId("extend".to_owned())),
        kind: "timer.extended".to_owned(),
        record_key: Some(format!("timer:{ID1}")),
        based_on: Some(Version(1)),
        creates_record: false,
        by: None,
        data: json!({ "timer_id": ID1, "added_ms": 60_000, "next_due_at": due_at + 60_000 }),
    };
    let pushed = g.push("kitchen", extend);
    assert!(matches!(pushed, Appended::Stored(_)), "{pushed:?}");
}
