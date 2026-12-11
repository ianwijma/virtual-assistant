//! The timer service against fake devices and the real notification service.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use heem_core::fakes::FakeClock;
use heem_core::notifications::{FixedOffsetCalendar, MemoryDirectory};
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::ports::permission::{Actor, Role};
use heem_core::ports::tool::ToolContext;
use heem_core::timers::{TimerState, Timers};
use heem_protocol::ids::{
    AssistantId, ChangeId, DeviceId, LogId, PersonId, Seq, TimerId as WireTimerId, Timestamp,
    Version,
};
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationDelivered, NotificationKind,
};
use heem_protocol::timers::{TimerKind as WireTimerKind, TimerSet};
use heem_protocol::{Envelope, Message, MessageId};
use serde_json::json;

use super::TimerService;
use crate::db::Database;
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

struct Setup {
    timers: Arc<TimerService>,
    notifications: Arc<NotificationService>,
    inboxes: Arc<Inboxes>,
    clock: Arc<FakeClock>,
    db: Database,
}

impl Setup {
    /// A timer service on the same database and notifications, as after a restart.
    fn restart(&self) -> Arc<TimerService> {
        let timers = Arc::new(timer_service(&self.db, &self.clock, &self.notifications));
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
) -> TimerService {
    TimerService::new(
        db.clone(),
        clock.clone(),
        Arc::new(directory()),
        Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
        notifications.clone(),
    )
    .unwrap()
}

fn directory() -> MemoryDirectory {
    MemoryDirectory::new()
        .add_person(ann(), "Ann", true)
        .add_device(device("ann-phone"), "Ann's phone", Some(ann()), true)
        .add_device(device("kitchen"), "Kitchen", None, false)
        .add_device(device("hall"), "Hall", None, false)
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
    let timers = Arc::new(timer_service(&db, &clock, &notifications));
    for name in DEVICES {
        timers.device_connected(&device(name));
    }
    Setup {
        timers,
        notifications,
        inboxes,
        clock,
        db,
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
    block_on(restarted.tick());
    block_on(restarted.tick());
    assert_eq!(
        s.inboxes.take_of::<NotificationDelivered>("kitchen").len(),
        1
    );
}

/// The kinds and logs of the events written so far, oldest first.
fn written(db: &Database) -> Vec<(String, String)> {
    db.with(|c| {
        let mut statement = c.prepare("SELECT log, kind FROM events ORDER BY rowid")?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    })
    .unwrap()
}

#[test]
fn every_change_of_a_timer_is_an_event_in_the_right_log() {
    let s = setup();
    let ann_on_kitchen = actor("kitchen", true);
    set_timer(&s.timers, ann_on_kitchen.clone());
    let tools = heem_modules::timers::tools(s.timers.clone());
    let reminder = tools
        .iter()
        .find(|tool| tool.spec().name == "timers.set_reminder")
        .unwrap();
    let ctx = ToolContext {
        actor: ann_on_kitchen.clone(),
        assistant: AssistantId("assistant-1".to_owned()),
        capabilities: Default::default(),
    };
    block_on(reminder.call(&ctx, json!({ "time": "07:30", "text": "pills" }))).unwrap();
    let household = "household".to_owned();
    let ann_log = "person:ann".to_owned();
    assert_eq!(
        written(&s.db),
        vec![
            (household.clone(), "timer.set".to_owned()),
            (ann_log.clone(), "timer.set".to_owned())
        ]
    );

    // The timer rings: one event, and the ring row remembers its due time.
    s.clock.advance(60_000);
    assert!(block_on(s.timers.tick()));
    let due_at: i64 =
        s.db.with(|c| c.query_row("SELECT due_at FROM timer_rings", [], |row| row.get(0)))
            .unwrap();
    assert_eq!(due_at, START + 60_000);
    // Stopping it is an event too.
    let delivered = s.inboxes.take_of::<NotificationDelivered>("kitchen");
    let envelope = Envelope::new(
        MessageId(1),
        &NotificationActed {
            notification_id: delivered[0].notification.notification_id.clone(),
            action: NotificationAction::Acknowledge,
        },
    )
    .unwrap();
    assert!(s.notifications.handle(&actor("hall", false), &envelope));
    s.timers.handle(&envelope, true);
    let kinds: Vec<String> = written(&s.db).into_iter().map(|(_, kind)| kind).collect();
    assert_eq!(
        kinds,
        ["timer.set", "timer.set", "timer.rang", "timer.stopped"]
    );
    assert_eq!(written(&s.db)[3].0, household);
}

fn pushed(
    change: &str,
    kind: &str,
    key: &str,
    based_on: Option<u64>,
    data: serde_json::Value,
) -> NewEvent {
    NewEvent {
        change: Some(ChangeId(change.to_owned())),
        kind: kind.to_owned(),
        record_key: Some(key.to_owned()),
        based_on: based_on.map(Version),
        by: None,
        device: Some(device("kitchen")),
        data,
    }
}

#[test]
fn a_timer_set_offline_gets_a_real_id_and_later_changes_follow_it() {
    let s = setup();
    let set = TimerSet {
        timer_id: WireTimerId("tmp-1".to_owned()),
        temporary_timer_id: Some("tmp-1".to_owned()),
        timer_kind: WireTimerKind::Timer,
        label: "Eggs".to_owned(),
        owner_person_id: None,
        set_by_person_id: None,
        set_on_device_id: device("kitchen"),
        ring_on_device_id: None,
        duration_ms: Some(60_000),
        minute_of_day: None,
        repeat_weekdays: Vec::new(),
        next_due_at: Some(Timestamp(START + 60_000)),
        created_at: Timestamp(START),
    };
    let household = LogId::Household;
    let stored = s
        .timers
        .record(
            &household,
            pushed(
                "c1",
                "timer.set",
                "timer:tmp-1",
                None,
                serde_json::to_value(&set).unwrap(),
            ),
        )
        .unwrap();
    assert_eq!(stored, Appended::Stored(Seq(1)));
    let listed = block_on(s.timers.list(&actor("kitchen", false))).unwrap();
    assert_eq!(listed.len(), 1);
    let real = listed[0].id.0.clone();
    assert_ne!(real, "tmp-1");
    let (key, stored_set): (String, String) =
        s.db.with(|c| {
            c.query_row(
                "SELECT record_key, event_json FROM events WHERE seq = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
        })
        .unwrap();
    assert_eq!(key, format!("timer:{real}"));
    let stored_set: TimerSet = serde_json::from_str(&stored_set).unwrap();
    assert_eq!(stored_set.timer_id.0, real);
    assert_eq!(stored_set.temporary_timer_id.as_deref(), Some("tmp-1"));

    // A resend is a duplicate. A change that still names the temporary id lands on the real timer.
    let resend = pushed(
        "c1",
        "timer.set",
        "timer:tmp-1",
        None,
        serde_json::to_value(&set).unwrap(),
    );
    assert_eq!(
        s.timers.record(&household, resend).unwrap(),
        Appended::Duplicate(Seq(1))
    );
    // Another device's timer with the same temporary id is a timer of its own, set on that device.
    let mut other = pushed(
        "c1-hallway",
        "timer.set",
        "timer:tmp-1",
        None,
        serde_json::to_value(&set).unwrap(),
    );
    other.device = Some(device("hallway"));
    assert_eq!(
        s.timers.record(&household, other).unwrap(),
        Appended::Stored(Seq(2))
    );
    let both = block_on(s.timers.list(&actor("kitchen", false))).unwrap();
    assert_eq!(both.len(), 2);
    let hallway = both.iter().find(|timer| timer.id.0 != real).unwrap();
    assert_eq!(hallway.set_on, device("hallway"));
    let paused = pushed(
        "c2",
        "timer.paused",
        "timer:tmp-1",
        Some(0),
        json!({ "timer_id": "tmp-1", "remaining_ms": 40_000 }),
    );
    assert_eq!(
        s.timers.record(&household, paused).unwrap(),
        Appended::Stored(Seq(3))
    );
    let listed = block_on(s.timers.list(&actor("kitchen", false))).unwrap();
    let kitchen = listed.iter().find(|timer| timer.id.0 == real).unwrap();
    assert_eq!(kitchen.state, TimerState::Paused);
    assert_eq!(kitchen.remaining_ms, Some(40_000));
    let hallway = listed.iter().find(|timer| timer.id.0 != real).unwrap();
    assert_eq!(hallway.state, TimerState::Running);

    // A change on a version that is not the standing one is refused, and shows the timer.
    let stale = pushed(
        "c3",
        "timer.resumed",
        &format!("timer:{real}"),
        Some(1),
        json!({ "timer_id": real, "next_due_at": START + 100_000 }),
    );
    match s.timers.record(&household, stale).unwrap() {
        Appended::Refused { current, version } => {
            assert_eq!(version, Version(3));
            assert_eq!(current.unwrap()["timer_state"], "paused");
        }
        other => panic!("{other:?}"),
    }
    // A version-0 change naming the temporary id is only for the set event: once the timer
    // has moved past it, it is refused with the standing value.
    let late = pushed(
        "c3b",
        "timer.resumed",
        "timer:tmp-1",
        Some(0),
        json!({ "timer_id": "tmp-1", "next_due_at": START + 100_000 }),
    );
    match s.timers.record(&household, late).unwrap() {
        Appended::Refused { current, version } => {
            assert_eq!(version, Version(3));
            assert_eq!(current.unwrap()["timer_state"], "paused");
        }
        other => panic!("{other:?}"),
    }
    // A change the state does not allow is refused too: it is paused, not running.
    let again = pushed(
        "c4",
        "timer.paused",
        &format!("timer:{real}"),
        Some(3),
        json!({ "timer_id": real, "remaining_ms": 1 }),
    );
    assert!(matches!(
        s.timers.record(&household, again).unwrap(),
        Appended::Refused { .. }
    ));
    // The right version resumes it.
    let resumed = pushed(
        "c5",
        "timer.resumed",
        &format!("timer:{real}"),
        Some(3),
        json!({ "timer_id": real, "next_due_at": START + 100_000 }),
    );
    assert_eq!(
        s.timers.record(&household, resumed).unwrap(),
        Appended::Stored(Seq(4))
    );
    // A timer is never in a person's log.
    let elsewhere = pushed(
        "c6",
        "timer.cancelled",
        &format!("timer:{real}"),
        Some(4),
        json!({ "timer_id": real }),
    );
    assert!(matches!(
        s.timers
            .record(&LogId::Person(ann()), elsewhere.clone())
            .unwrap(),
        Appended::Refused { .. }
    ));
    assert_eq!(
        s.timers.record(&household, elsewhere).unwrap(),
        Appended::Stored(Seq(5))
    );
    // Only the other device's timer is left.
    let left = block_on(s.timers.list(&actor("kitchen", false))).unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].set_on, device("hallway"));
}

#[test]
fn migration_28_keeps_the_timers_their_repeat_days_and_rings() {
    let mut connection = rusqlite::Connection::open_in_memory().unwrap();
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .unwrap();
    crate::db::MIGRATIONS
        .to_version(&mut connection, 27)
        .unwrap();
    connection
        .execute_batch(
            "INSERT INTO timers (timer_id, timer_kind, label, set_on_device_id, timer_state,
                                 next_due_at, minute_of_day, created_at)
             VALUES ('t1', 'alarm', 'Wake', 'kitchen', 'ringing', 5, 480, 1);
             INSERT INTO timer_repeat_days (timer_id, weekday) VALUES ('t1', 0), ('t1', 4);
             INSERT INTO timer_rings (notification_id, timer_id, rang_at) VALUES ('n1', 't1', 9);",
        )
        .unwrap();
    crate::db::MIGRATIONS.to_latest(&mut connection).unwrap();
    let kept: (String, String, i64, i64) = connection
        .query_row(
            "SELECT label, timer_state, \
             (SELECT count(*) FROM timer_repeat_days WHERE timer_id = 't1'), \
             (SELECT count(*) FROM timer_rings WHERE timer_id = 't1' AND due_at = 0) \
             FROM timers WHERE timer_id = 't1'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(kept, ("Wake".to_owned(), "ringing".to_owned(), 2, 1));
    // A paused timer is allowed now, and the children still follow the timer.
    connection
        .execute("UPDATE timers SET timer_state = 'paused'", [])
        .unwrap();
    connection.execute("DELETE FROM timers", []).unwrap();
    let left: i64 = connection
        .query_row("SELECT count(*) FROM timer_rings", [], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn a_ring_a_device_pushes_first_is_recorded_once_and_the_tick_skips_that_due() {
    let s = setup();
    let due_at = START + 60_000;
    let set = TimerSet {
        timer_id: WireTimerId("t1".to_owned()),
        temporary_timer_id: None,
        timer_kind: WireTimerKind::Timer,
        label: "Eggs".to_owned(),
        owner_person_id: None,
        set_by_person_id: None,
        set_on_device_id: device("kitchen"),
        ring_on_device_id: None,
        duration_ms: Some(60_000),
        minute_of_day: None,
        repeat_weekdays: Vec::new(),
        next_due_at: Some(Timestamp(due_at)),
        created_at: Timestamp(START),
    };
    let household = LogId::Household;
    block_on(s.timers.accept(
        &household,
        pushed(
            "c1",
            "timer.set",
            "timer:t1",
            None,
            serde_json::to_value(&set).unwrap(),
        ),
    ))
    .unwrap();

    // The kitchen rang it by itself, off line, and tells the server later.
    s.clock.advance(61_000);
    let rang = |change: &str| {
        pushed(
            change,
            "timer.rang",
            "timer:t1",
            None,
            json!({ "timer_id": "t1", "due_at": due_at, "rang_on_device_id": "kitchen",
                    "rang_at": due_at }),
        )
    };
    let stored = block_on(s.timers.accept(&household, rang("c2"))).unwrap();
    assert_eq!(stored, Appended::Stored(Seq(2)));
    // The tick never rings that due, and a second push of it is the first one again.
    assert!(!block_on(s.timers.tick()));
    assert!(
        s.inboxes
            .take_of::<NotificationDelivered>("kitchen")
            .is_empty()
    );
    let again = block_on(s.timers.accept(&household, rang("c3"))).unwrap();
    assert_eq!(again, Appended::Duplicate(Seq(2)));
    let kinds: Vec<String> = written(&s.db).into_iter().map(|(_, kind)| kind).collect();
    assert_eq!(kinds, ["timer.set", "timer.rang"]);
    let listed = block_on(s.timers.list(&actor("kitchen", false))).unwrap();
    assert_eq!(listed[0].state, TimerState::Ringing);
}
