//! The timer service against fake devices and the real notification service.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use heem_core::fakes::FakeClock;
use heem_core::notifications::{FixedOffsetCalendar, MemoryDirectory};
use heem_core::ports::permission::{Actor, Role};
use heem_core::ports::tool::ToolContext;
use heem_core::timers::{TimerState, Timers};
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{
    NotificationActed, NotificationAction, NotificationDelivered, NotificationKind,
};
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
