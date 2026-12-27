//! The notification service against fake devices.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use heem_core::fakes::FakeClock;
use heem_core::notifications::{
    FixedOffsetCalendar, MemoryDirectory, NotificationSender, RoutingRule, RuleTarget, RuleWhat,
    RuleWhen, SendRequest, SendTarget, Weekday, WeeklySchedule, WeeklyWindow,
};
use heem_core::ports::permission::{Actor, Role};
use heem_core::ports::tool::ToolContext;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::notifications::{
    Arrival, DeliveryId, NotificationActed, NotificationAction, NotificationChanged,
    NotificationDelivered, NotificationForwarded, NotificationId, NotificationKind,
    NotificationOwner, NotificationRemoved, NotificationSourceClosed, NotificationSourceStarted,
    NotificationsConfirmed, NotificationsReceived, Section, SourceActionEnded, SourceActionOutcome,
    SourceActionRequested, SourceRequest,
};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::{Envelope, Message, MessageId};
use heem_voice::stream::AnnouncementEnd;
use serde_json::json;

use super::{DeviceSender, NotificationService, SpeechPath, SpokenNotice};
use crate::db::Database;
use crate::enrolment::{DatabaseWrongMatchLog, ReportedBy, WrongMatchLog, WrongMatchLogEntry};

const START: i64 = 1_000_000;
const HOUR_MS: i64 = 3_600_000;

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
    /// Everything the device got since the last call.
    fn take(&self, device: &str) -> Vec<Envelope> {
        self.inboxes
            .lock()
            .unwrap()
            .remove(&DeviceId(device.to_owned()))
            .unwrap_or_default()
    }

    /// The messages of one type the device got since the last call.
    fn take_of<M: Message>(&self, device: &str) -> Vec<M> {
        self.take(device)
            .iter()
            .filter_map(|envelope| envelope.decode::<M>())
            .map(|decoded| decoded.unwrap())
            .collect()
    }
}

fn ian() -> PersonId {
    PersonId("ian".to_owned())
}

fn device(name: &str) -> DeviceId {
    DeviceId(name.to_owned())
}

fn actor(device_name: &str) -> Actor {
    Actor {
        device: device(device_name),
        person: Some(ian()),
        role: Some(Role::Admin),
    }
}

struct Setup {
    service: Arc<NotificationService>,
    inboxes: Arc<Inboxes>,
    clock: Arc<FakeClock>,
}

fn setup() -> Setup {
    setup_on(Database::open_in_memory().unwrap())
}

/// A service on the database, with every device connected.
fn setup_on(db: Database) -> Setup {
    let directory = MemoryDirectory::new()
        .add_person(ian(), "Ian", true)
        .add_person(PersonId("sam".to_owned()), "Sam", false)
        .add_device(device("ian-phone"), "Ian's phone", Some(ian()), true)
        .add_device(device("ian-desktop"), "Ian's desktop", Some(ian()), false)
        .add_device(
            device("sam-phone"),
            "Sam's phone",
            Some(PersonId("sam".to_owned())),
            true,
        )
        .add_device(device("tablet"), "Kitchen tablet", None, false);
    let clock = Arc::new(FakeClock::new(Timestamp(START)));
    let inboxes = Arc::new(Inboxes::default());
    let service = Arc::new(
        NotificationService::new(
            db,
            clock.clone(),
            Arc::new(directory),
            Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
            inboxes.clone(),
        )
        .unwrap(),
    );
    for name in ["ian-phone", "ian-desktop", "tablet", "sam-phone"] {
        service.device_connected(&device(name));
    }
    Setup {
        service,
        inboxes,
        clock,
    }
}

fn rule(what: RuleWhat, target: &str) -> RoutingRule {
    RoutingRule {
        rule_id: "rule-1".to_owned(),
        owner: NotificationOwner::Person { person: ian() },
        what,
        when: RuleWhen::Always,
        targets: vec![RuleTarget::Device(device(target))],
        arrival: Arrival::Sound,
    }
}

fn acted(id: &NotificationId, action: NotificationAction) -> Envelope {
    Envelope::new(
        MessageId(1),
        &NotificationActed {
            notification_id: id.clone(),
            action,
            acted_at: None,
        },
    )
    .unwrap()
}

fn ian_owner() -> NotificationOwner {
    NotificationOwner::Person { person: ian() }
}

#[test]
fn tool_notification_follows_rule_and_is_answered_and_snoozed() {
    let Setup {
        service,
        inboxes,
        clock,
    } = setup();
    service.set_rules(vec![rule(RuleWhat::Everything, "ian-desktop")]);
    let tools = heem_modules::notifications::tools(service.clone());
    let send = tools
        .iter()
        .find(|tool| tool.spec().name == "notifications.send")
        .unwrap();
    let ctx = ToolContext {
        actor: actor("ian-phone"),
        assistant: AssistantId("assistant-1".to_owned()),
        capabilities: Default::default(),
    };

    let result = block_on(send.call(&ctx, json!({ "person": "Ian", "title": "Hello" }))).unwrap();
    let id = NotificationId(result["notification"].as_str().unwrap().to_owned());
    let delivered = inboxes.take_of::<NotificationDelivered>("ian-desktop");
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].arrival, Arrival::Sound);
    assert!(inboxes.take("ian-phone").is_empty());

    // The desktop answers it.
    let desktop = actor("ian-desktop");
    let reply = NotificationAction::Reply {
        text: "thanks".to_owned(),
    };
    assert!(service.handle(&desktop, &acted(&id, reply)));
    assert_eq!(service.notification(&id).unwrap().section, Section::Settled);
    assert_eq!(
        inboxes.take_of::<NotificationChanged>("ian-desktop").len(),
        1
    );

    // A second one is snoozed for an hour.
    let result = block_on(send.call(&ctx, json!({ "person": "Ian", "title": "Again" }))).unwrap();
    let tool_id = NotificationId(result["notification"].as_str().unwrap().to_owned());
    let delivered = inboxes.take_of::<NotificationDelivered>("ian-desktop");
    assert_eq!(delivered.len(), 1);
    assert_eq!(delivered[0].notification.title, "Again");
    let id = delivered[0].notification.notification_id.clone();
    assert_eq!(id, tool_id);
    let until = Timestamp(START + HOUR_MS);
    assert!(service.handle(
        &desktop,
        &acted(&id, NotificationAction::Snooze { until: Some(until) })
    ));
    inboxes.take("ian-desktop");
    assert!(
        service
            .list_for(&ian_owner(), Some(&ian()))
            .iter()
            .all(|n| n.notification_id != id)
    );

    clock.advance(HOUR_MS as u64);
    service.tick();
    // The fake desktop confirms nothing: what it did not confirm an hour ago
    // comes again too.
    let changed: Vec<NotificationChanged> = inboxes
        .take_of::<NotificationChanged>("ian-desktop")
        .into_iter()
        .filter(|changed| changed.notification.notification_id == id)
        .collect();
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].notification.section, Section::NeedsAttention);
    assert!(
        service
            .list_for(&ian_owner(), Some(&ian()))
            .iter()
            .any(|n| n.notification_id == id)
    );
}

#[test]
fn a_refused_action_gets_permission_denied() {
    let Setup {
        service, inboxes, ..
    } = setup();
    let forwarded = Envelope::new(
        MessageId(1),
        &NotificationForwarded {
            application: "chat".to_owned(),
            source_key: "msg-1".to_owned(),
            title: "Hi".to_owned(),
            body: String::new(),
            needs_answer: false,
            can_reply: false,
        },
    )
    .unwrap();
    assert!(service.handle(&actor("ian-desktop"), &forwarded));
    let id = inboxes.take_of::<NotificationDelivered>("ian-phone")[0]
        .notification
        .notification_id
        .clone();

    let sam = Actor {
        device: device("sam-phone"),
        person: Some(PersonId("sam".to_owned())),
        role: Some(Role::Member),
    };
    let mut delete = acted(&id, NotificationAction::Delete);
    delete.id = MessageId(42);
    assert!(service.handle(&sam, &delete));
    let replies = inboxes.take("sam-phone");
    assert_eq!(replies.len(), 1);
    assert!(replies[0].is::<PermissionDenied>());
    assert_eq!(replies[0].re, Some(MessageId(42)));
    assert!(service.notification(&id).is_some());
}

#[test]
fn forwarded_notification_reaches_second_device_and_action_returns_to_source() {
    let Setup {
        service, inboxes, ..
    } = setup();
    service.set_rules(vec![rule(
        RuleWhat::Source {
            source_name: "chat".to_owned(),
        },
        "ian-phone",
    )]);

    let forwarded = Envelope::new(
        MessageId(1),
        &NotificationForwarded {
            application: "chat".to_owned(),
            source_key: "msg-7".to_owned(),
            title: "Sam".to_owned(),
            body: "Dinner?".to_owned(),
            needs_answer: false,
            can_reply: true,
        },
    )
    .unwrap();
    assert!(service.handle(&actor("ian-desktop"), &forwarded));
    let delivered = inboxes.take_of::<NotificationDelivered>("ian-phone");
    assert_eq!(delivered.len(), 1);
    // A reply is offered, not required.
    assert!(!delivered[0].notification.needs_answer);
    let origin = delivered[0].notification.forwarded_from.as_ref().unwrap();
    assert!(origin.can_reply);
    assert!(
        inboxes
            .take_of::<NotificationDelivered>("ian-desktop")
            .is_empty()
    );
    let id = delivered[0].notification.notification_id.clone();

    // The source goes offline, and the phone answers.
    service.device_disconnected(&device("ian-desktop"));
    let reply = NotificationAction::Reply {
        text: "on my way".to_owned(),
    };
    assert!(service.handle(&actor("ian-phone"), &acted(&id, reply)));
    assert!(
        inboxes
            .take_of::<SourceActionRequested>("ian-desktop")
            .is_empty()
    );
    assert!(service.notification(&id).unwrap().waiting_for_source);

    // It reconnects and gets the reply to pass on.
    service.device_connected(&device("ian-desktop"));
    let requests = inboxes.take_of::<SourceActionRequested>("ian-desktop");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].source_key, "msg-7");
    assert_eq!(
        requests[0].request,
        SourceRequest::Reply {
            text: "on my way".to_owned()
        }
    );
    // It waits until the desktop says that it is done with it.
    assert!(service.notification(&id).unwrap().waiting_for_source);
    let done = SourceActionOutcome::CarriedOut;
    ended(&service, "ian-desktop", &requests[0].delivery_id, done);
    assert!(!service.notification(&id).unwrap().waiting_for_source);
}

/// The device says how a request ended.
fn ended(
    service: &NotificationService,
    from: &str,
    delivery_id: &DeliveryId,
    outcome: SourceActionOutcome,
) {
    let message = SourceActionEnded {
        delivery_id: delivery_id.clone(),
        outcome,
    };
    service.handle(
        &actor(from),
        &Envelope::new(MessageId(1), &message).unwrap(),
    );
}

/// The requests the desktop of Ian got since the last look.
fn requests(setup: &Setup) -> Vec<SourceActionRequested> {
    setup
        .inboxes
        .take_of::<SourceActionRequested>("ian-desktop")
}

#[test]
fn a_reply_that_is_lost_with_the_connection_comes_again_until_it_is_confirmed() {
    let db = Database::open_in_memory().unwrap();
    let setup = setup_on(db.clone());
    let service = &setup.service;
    let id = chat_message(&setup, "k1");
    let reply = NotificationAction::Reply {
        text: "On my way".to_owned(),
    };
    service.handle(&actor("ian-phone"), &acted(&id, reply));
    let lost = requests(&setup);
    assert_eq!(lost.len(), 1);
    let waits = |setup: &Setup| setup.service.notification(&id).unwrap().waiting_for_source;
    assert!(!waits(&setup));

    // The connection was gone already, and the person is told that it waits.
    service.device_disconnected(&device("ian-desktop"));
    service.tick();
    assert!(waits(&setup));
    assert!(requests(&setup).is_empty());

    // The server restarts, and the desktop is back: the same request.
    let restarted = setup_on(db.clone());
    assert_eq!(requests(&restarted), lost);
    // No receipt comes on the live connection: once more after a minute.
    restarted.clock.advance(61_000);
    restarted.service.tick();
    assert_eq!(requests(&restarted), lost);
    assert!(waits(&restarted));

    let done = SourceActionOutcome::CarriedOut;
    ended(
        &restarted.service,
        "ian-desktop",
        &lost[0].delivery_id,
        done,
    );
    assert!(!waits(&restarted));
    let confirmed = restarted
        .inboxes
        .take_of::<NotificationsConfirmed>("ian-desktop");
    assert_eq!(confirmed.len(), 1);
    assert_eq!(confirmed[0].delivery_ids, [lost[0].delivery_id.clone()]);
    restarted.clock.advance(2 * HOUR_MS as u64);
    restarted.service.tick();
    restarted.service.device_connected(&device("ian-desktop"));
    assert!(requests(&restarted).is_empty());
    assert!(requests(&setup_on(db)).is_empty());
}

#[test]
fn a_reply_that_waits_keeps_its_notification_out_of_the_history() {
    let db = Database::open_in_memory().unwrap();
    let setup = setup_on(db.clone());
    let id = chat_message(&setup, "k1");
    let reply = NotificationAction::Reply {
        text: "On my way".to_owned(),
    };
    let service = &setup.service;
    service.device_disconnected(&device("ian-desktop"));
    service.handle(&actor("ian-phone"), &acted(&id, reply));
    service.set_settled_kept_days(2);
    setup.clock.advance(72 * HOUR_MS as u64);
    service.tick();

    // The desktop is back after three days, and its program has the message no more.
    let restarted = setup_on(db);
    let asked = requests(&restarted);
    assert_eq!(asked.len(), 1);
    let gone = SourceActionOutcome::NotificationGone;
    ended(
        &restarted.service,
        "ian-desktop",
        &asked[0].delivery_id,
        gone,
    );
    let open = restarted.service.notification(&id).unwrap();
    assert_eq!(open.section, Section::NeedsAttention);
}

#[test]
fn a_reply_that_cannot_be_stored_is_not_sent_and_the_person_is_told() {
    let db = Database::open_in_memory().unwrap();
    let setup = setup_on(db.clone());
    let id = chat_message(&setup, "k1");
    let before = setup.service.notification(&id);
    db.with(|connection| connection.execute("DROP TABLE notification_source_requests", []))
        .unwrap();
    setup.inboxes.take("ian-phone");
    let reply = NotificationAction::Reply {
        text: "On my way".to_owned(),
    };
    setup
        .service
        .handle(&actor("ian-phone"), &acted(&id, reply));
    assert!(requests(&setup).is_empty());
    assert_eq!(setup.service.notification(&id), before);
    let told = setup.inboxes.take("ian-phone");
    assert_eq!(told.len(), 1);
    assert!(told[0].is::<PermissionDenied>());
}

#[test]
fn an_end_that_cannot_be_stored_is_asked_for_again() {
    let db = Database::open_in_memory().unwrap();
    let setup = setup_on(db.clone());
    let service = &setup.service;
    let id = chat_message(&setup, "k1");
    let reply = NotificationAction::Reply {
        text: "On my way".to_owned(),
    };
    service.handle(&actor("ian-phone"), &acted(&id, reply));
    let asked = requests(&setup);
    let run = |sql: &'static str| {
        db.with(|connection| connection.execute_batch(sql)).unwrap();
    };
    run("CREATE TRIGGER full_disk BEFORE DELETE ON notifications \
         BEGIN SELECT RAISE(ABORT, 'full'); END;");
    setup.inboxes.take("ian-phone");
    let gone = SourceActionOutcome::NotificationGone;
    ended(service, "ian-desktop", &asked[0].delivery_id, gone);
    // Nothing is confirmed or told, and the reply still stands.
    assert!(setup.inboxes.take("ian-desktop").is_empty());
    assert!(setup.inboxes.take("ian-phone").is_empty());
    assert!(service.notification(&id).unwrap().answer_text.is_some());

    run("DROP TRIGGER full_disk;");
    setup.clock.advance(61_000);
    service.tick();
    assert_eq!(requests(&setup), asked);
    ended(service, "ian-desktop", &asked[0].delivery_id, gone);
    let confirmed = setup
        .inboxes
        .take_of::<NotificationsConfirmed>("ian-desktop");
    assert_eq!(confirmed.len(), 1);
    let open = service.notification(&id).unwrap();
    assert_eq!(open.section, Section::NeedsAttention);
    assert_eq!(open.answer_text, None);
}

#[test]
fn no_reply_of_a_removed_person_waits_any_longer() {
    let db = Database::open_in_memory().unwrap();
    let setup = setup_on(db.clone());
    let service = &setup.service;
    let (sent, queued) = (chat_message(&setup, "k1"), chat_message(&setup, "k2"));
    let reply = || NotificationAction::Reply {
        text: "On my way".to_owned(),
    };
    service.handle(&actor("ian-phone"), &acted(&sent, reply()));
    service.device_disconnected(&device("ian-desktop"));
    service.handle(&actor("ian-phone"), &acted(&queued, reply()));
    requests(&setup);

    service.person_removed(&[device("ian-desktop")]);
    for id in [&sent, &queued] {
        let open = service.notification(id).unwrap();
        assert_eq!(open.answer_text, None);
        assert!(!open.waiting_for_source);
    }
    // Restored, with the same devices: nothing goes out late.
    assert!(requests(&setup_on(db)).is_empty());
}

#[test]
fn a_reply_on_its_way_is_taken_back_only_when_the_desktop_says_so_or_is_removed() {
    let started = Envelope::new(
        MessageId(2),
        &NotificationSourceStarted {
            key_prefix: "later-run:".to_owned(),
        },
    )
    .unwrap();
    for removed in [false, true] {
        let setup = setup();
        let service = &setup.service;
        let id = chat_message(&setup, "k1");
        let reply = NotificationAction::Reply {
            text: "On my way".to_owned(),
        };
        service.handle(&actor("ian-phone"), &acted(&id, reply));
        // The app started again before it confirmed: the reply may have arrived.
        service.handle(&actor("ian-desktop"), &started);
        let sent = service.notification(&id).unwrap();
        assert_eq!(sent.answer_text.as_deref(), Some("On my way"));

        if removed {
            service.device_revoked(&device("ian-desktop"));
        } else {
            let asked = requests(&setup);
            let gone = SourceActionOutcome::NotificationGone;
            ended(service, "ian-desktop", &asked[0].delivery_id, gone);
        }
        let open = service.notification(&id).unwrap();
        assert_eq!(open.section, Section::NeedsAttention);
        let origin = open.forwarded_from.unwrap();
        assert_eq!(origin.undelivered_reply.as_deref(), Some("On my way"));
        // It is not sent again.
        requests(&setup);
        service.device_connected(&device("ian-desktop"));
        assert!(requests(&setup).is_empty());
    }
}

/// The desktop of Ian forwards a chat message that takes a reply. Gives its id.
fn chat_message(setup: &Setup, source_key: &str) -> NotificationId {
    let forwarded = Envelope::new(
        MessageId(1),
        &NotificationForwarded {
            application: "chat".to_owned(),
            source_key: source_key.to_owned(),
            title: "Sam".to_owned(),
            body: "Dinner?".to_owned(),
            needs_answer: false,
            can_reply: true,
        },
    )
    .unwrap();
    assert!(setup.service.handle(&actor("ian-desktop"), &forwarded));
    setup
        .inboxes
        .take_of::<NotificationDelivered>("ian-phone")
        .remove(0)
        .notification
        .notification_id
}

#[test]
fn a_reply_that_reached_nobody_opens_the_notification_again_with_its_text() {
    let db = Database::open_in_memory().unwrap();
    let setup = setup_on(db.clone());
    let id = chat_message(&setup, "k1");
    let service = &setup.service;
    let reply = |text: &str| {
        acted(
            &id,
            NotificationAction::Reply {
                text: text.to_owned(),
            },
        )
    };
    service.handle(&actor("ian-phone"), &reply("On my way"));
    // The first reply stands: the application gets one.
    service.handle(&actor("ian-phone"), &reply("No"));
    let asked = setup
        .inboxes
        .take_of::<SourceActionRequested>("ian-desktop");
    assert_eq!(asked.len(), 1);
    assert_eq!(
        service.notification(&id).unwrap().answer_text.as_deref(),
        Some("On my way")
    );

    // Only the device it came from can say so.
    let failed = SourceActionOutcome::ApplicationGone;
    ended(service, "ian-phone", &asked[0].delivery_id, failed);
    assert!(service.notification(&id).unwrap().answer_text.is_some());
    ended(service, "ian-desktop", &asked[0].delivery_id, failed);
    let open = service.notification(&id).unwrap();
    assert_eq!(open.section, Section::NeedsAttention);
    assert_eq!(open.answer_text, None);
    assert!(open.seen_by.is_empty());
    let origin = open.forwarded_from.clone().unwrap();
    assert_eq!(origin.undelivered_reply.as_deref(), Some("On my way"));
    assert!(!origin.can_reply);
    // And it is still so after a restart.
    let restarted = setup_on(db);
    assert_eq!(restarted.service.notification(&id), Some(open));
}

#[test]
fn a_message_its_application_closed_takes_no_reply_and_a_replaced_one_is_settled() {
    let setup = setup();
    let service = &setup.service;
    let closed = |source_key: &str, was_replaced: bool| {
        let message = NotificationSourceClosed {
            source_key: source_key.to_owned(),
            was_replaced,
        };
        let envelope = Envelope::new(MessageId(2), &message).unwrap();
        service.handle(&actor("ian-desktop"), &envelope);
    };
    let (first, second) = (chat_message(&setup, "k1"), chat_message(&setup, "k2"));
    closed("k1", false);
    closed("k2", true);
    let first_now = service.notification(&first).unwrap();
    assert_eq!(first_now.section, Section::NeedsAttention);
    assert!(!first_now.forwarded_from.unwrap().can_reply);
    let second_now = service.notification(&second).unwrap();
    assert_eq!(second_now.section, Section::Settled);

    // A reply that was typed meanwhile is never shown as sent.
    let late = NotificationAction::Reply {
        text: "Yes".to_owned(),
    };
    service.handle(&actor("ian-phone"), &acted(&first, late));
    let sent = setup
        .inboxes
        .take_of::<SourceActionRequested>("ian-desktop");
    assert!(sent.is_empty());
    let first_now = service.notification(&first).unwrap();
    assert_eq!(first_now.answer_text, None);
    let origin = first_now.forwarded_from.unwrap();
    assert_eq!(origin.undelivered_reply.as_deref(), Some("Yes"));
}

#[test]
fn a_reply_that_waits_for_a_device_that_is_revoked_is_taken_back() {
    let setup = setup();
    let service = &setup.service;
    let id = chat_message(&setup, "k1");
    service.device_disconnected(&device("ian-desktop"));
    let reply = NotificationAction::Reply {
        text: "On my way".to_owned(),
    };
    service.handle(&actor("ian-phone"), &acted(&id, reply));
    assert!(service.notification(&id).unwrap().waiting_for_source);
    setup.inboxes.take("ian-phone");

    service.device_revoked(&device("ian-desktop"));
    let told = setup.inboxes.take_of::<NotificationChanged>("ian-phone");
    assert_eq!(told.len(), 1);
    let open = &told[0].notification;
    assert_eq!(open.section, Section::NeedsAttention);
    assert!(!open.waiting_for_source);
    let origin = open.forwarded_from.as_ref().unwrap();
    assert_eq!(origin.undelivered_reply.as_deref(), Some("On my way"));
}

#[test]
fn who_got_a_message_through_a_rule_is_offered_no_reply() {
    let setup = setup();
    let service = &setup.service;
    service.set_rules(vec![
        rule(RuleWhat::Everything, "ian-phone"),
        rule(RuleWhat::Everything, "sam-phone"),
    ]);
    chat_message(&setup, "k1");
    let for_sam = setup.inboxes.take_of::<NotificationDelivered>("sam-phone");
    assert_eq!(for_sam.len(), 1);
    let origin = for_sam[0].notification.forwarded_from.as_ref().unwrap();
    assert!(!origin.can_reply);
}

/// Quiet hours on Thursday, from midnight to 06:00. The clock starts on a
/// Thursday at 00:16.
fn thursday_night() -> WeeklySchedule {
    WeeklySchedule {
        windows: vec![WeeklyWindow {
            weekdays: vec![Weekday::Thursday],
            start_minute: 0,
            end_minute: 6 * 60,
        }],
    }
}

/// What Settings does at start: the rules and quiet hours, set again.
fn configure(service: &NotificationService) {
    service.set_rules(vec![rule(RuleWhat::Everything, "ian-desktop")]);
    service.set_device_quiet(device("ian-desktop"), thursday_night());
}

fn send_by_tool(service: &Arc<NotificationService>, title: &str) -> NotificationId {
    let tools = heem_modules::notifications::tools(service.clone());
    let send = tools
        .iter()
        .find(|tool| tool.spec().name == "notifications.send")
        .unwrap();
    let ctx = ToolContext {
        actor: actor("ian-phone"),
        assistant: AssistantId("assistant-1".to_owned()),
        capabilities: Default::default(),
    };
    let result = block_on(send.call(&ctx, json!({ "person": "Ian", "title": title }))).unwrap();
    NotificationId(result["notification"].as_str().unwrap().to_owned())
}

#[test]
fn notifications_survive_a_restart() {
    let db = Database::open_in_memory().unwrap();
    let first = setup_on(db.clone());

    // The desktop forwards a notification to the phone, goes offline, and the
    // phone replies: the reply waits for the desktop.
    first.service.set_rules(vec![rule(
        RuleWhat::Source {
            source_name: "chat".to_owned(),
        },
        "ian-phone",
    )]);
    let forwarded = Envelope::new(
        MessageId(1),
        &NotificationForwarded {
            application: "chat".to_owned(),
            source_key: "msg-7".to_owned(),
            title: "Sam".to_owned(),
            body: "Dinner?".to_owned(),
            needs_answer: true,
            can_reply: true,
        },
    )
    .unwrap();
    assert!(first.service.handle(&actor("ian-desktop"), &forwarded));
    let forwarded_id = first
        .inboxes
        .take_of::<NotificationDelivered>("ian-phone")
        .remove(0)
        .notification
        .notification_id;
    first.service.device_disconnected(&device("ian-desktop"));
    let reply = NotificationAction::Reply {
        text: "on my way".to_owned(),
    };
    assert!(
        first
            .service
            .handle(&actor("ian-phone"), &acted(&forwarded_id, reply))
    );
    assert!(
        first
            .service
            .notification(&forwarded_id)
            .unwrap()
            .waiting_for_source
    );
    configure(&first.service);

    // Both are held for the desktop, which is in quiet hours. The phone
    // opens the first and snoozes the second.
    let held_id = send_by_tool(&first.service, "Held");
    let snoozed_id = send_by_tool(&first.service, "Snoozed");
    let answered_id = send_by_tool(&first.service, "Answered");
    assert!(
        first
            .inboxes
            .take_of::<NotificationDelivered>("ian-desktop")
            .is_empty()
    );
    let phone = actor("ian-phone");
    let until = Timestamp(START + HOUR_MS);
    assert!(
        first
            .service
            .handle(&phone, &acted(&held_id, NotificationAction::Open))
    );
    assert!(first.service.handle(
        &phone,
        &acted(
            &answered_id,
            NotificationAction::Reply {
                text: "Thanks".to_owned()
            }
        )
    ));
    assert!(first.service.handle(
        &phone,
        &acted(
            &snoozed_id,
            NotificationAction::Snooze { until: Some(until) }
        )
    ));
    let held_before = first.service.notification(&held_id).unwrap();
    let snoozed_before = first.service.notification(&snoozed_id).unwrap();
    let answered_before = first.service.notification(&answered_id).unwrap();
    assert_eq!(answered_before.answer_text.as_deref(), Some("Thanks"));
    assert_eq!(held_before.seen_by, vec![ian()]);
    assert_eq!(snoozed_before.snoozed_until, Some(until));
    drop(first);

    // What was saved still has the origin and the waiting reply.
    let saved = super::SqliteNotificationStore::new(db.clone())
        .load()
        .unwrap();
    let saved_forwarded = saved
        .notifications
        .iter()
        .find(|record| record.notification.notification_id == forwarded_id)
        .unwrap();
    assert_eq!(
        saved_forwarded
            .notification
            .forwarded_from
            .as_ref()
            .map(|origin| (origin.source_key.as_str(), origin.can_reply)),
        Some(("msg-7", true))
    );
    assert!(saved_forwarded.notification.waiting_for_source);

    // The server restarts on the same database. Every device connects, so the
    // desktop gets the reply it missed.
    let second = setup_on(db);
    let requests = second
        .inboxes
        .take_of::<SourceActionRequested>("ian-desktop");
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].source_key, "msg-7");
    configure(&second.service);
    assert_eq!(second.service.notification(&held_id), Some(held_before));
    assert_eq!(
        second.service.notification(&answered_id),
        Some(answered_before)
    );
    assert_eq!(
        second.service.notification(&snoozed_id),
        Some(snoozed_before)
    );

    // Quiet hours end and the snooze is over: the held ones reach the desktop.
    second.clock.advance(7 * HOUR_MS as u64);
    second.service.tick();
    let delivered = second
        .inboxes
        .take_of::<NotificationDelivered>("ian-desktop");
    let titles: Vec<&str> = delivered
        .iter()
        .map(|message| message.notification.title.as_str())
        .collect();
    assert_eq!(titles, ["Held", "Snoozed"]);
    assert_eq!(
        second.service.notification(&snoozed_id).unwrap().section,
        Section::NeedsAttention
    );
    assert_eq!(
        second
            .service
            .notification(&snoozed_id)
            .unwrap()
            .snoozed_until,
        None
    );

    // A new notification does not take an old id.
    let new_id = send_by_tool(&second.service, "New");
    assert!(new_id != held_id && new_id != snoozed_id && new_id != answered_id);
}

#[test]
fn one_snoozed_until_the_morning_is_acknowledged_after_a_restart() {
    let db = Database::open_in_memory().unwrap();
    let first = setup_on(db.clone());
    let id = send_by_tool(&first.service, "Later");
    let snooze = acted(&id, NotificationAction::Snooze { until: None });
    first.service.handle(&actor("ian-phone"), &snooze);

    let second = setup_on(db);
    let held = second.service.notification(&id).unwrap();
    assert!(held.snoozed_until.unwrap() > Timestamp(START + heem_core::timers::SNOOZE_MS));
    let acknowledge = acted(&id, NotificationAction::Acknowledge);
    second.service.handle(&actor("ian-phone"), &acknowledge);
    assert_eq!(
        second.service.notification(&id).unwrap().section,
        Section::Settled
    );
}

#[test]
fn a_failed_repost_of_an_email_keeps_the_saved_notification() {
    let Setup { service, .. } = setup();
    let id = NotificationId("email-1".to_owned());
    let post = |mark: rusqlite::Result<()>| {
        service.post_email(
            id.clone(),
            ian_owner(),
            "email",
            "New email",
            "",
            false,
            false,
            |_| mark,
        )
    };
    post(Ok(())).unwrap();
    // The note with the email fails: the save is undone as a whole, and the
    // notification saved before stays, so the retry does not alert again.
    assert!(post(Err(rusqlite::Error::InvalidQuery)).is_err());
    assert!(service.notification(&id).is_some());
}

#[test]
fn post_to_person_makes_a_plain_notification_of_the_assistant() {
    let Setup { service, .. } = setup();
    let id = service.post_to_person(ian(), "An approved action did not happen", "Body");
    let item = service.notification(&id).unwrap();
    assert_eq!(item.owner, ian_owner());
    assert_eq!(
        item.kind,
        heem_protocol::notifications::NotificationKind::Notification
    );
    assert_eq!(item.source_name, "assistant");
    assert!(!item.needs_answer);
}

#[test]
fn a_wrong_match_report_is_stored_for_the_admins_only() {
    let db = Database::open_in_memory().unwrap();
    let Setup {
        service, inboxes, ..
    } = setup_on(db.clone());
    let mut hand_over = rule(RuleWhat::Everything, "ian-phone");
    hand_over.targets = vec![RuleTarget::Person(PersonId("sam".to_owned()))];
    service.set_rules(vec![hand_over]);

    service.post_voice_match_report(7);

    assert!(inboxes.take("sam-phone").is_empty());
    let Setup { service, .. } = setup_on(db);
    let stored = service.list_for(&ian_owner(), Some(&ian()));
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].kind, NotificationKind::VoiceMatchReport);
    assert_eq!(stored[0].notification_id.0, "voice-match-report:7:ian");
    let sam = PersonId("sam".to_owned());
    let sams = NotificationOwner::Person {
        person: sam.clone(),
    };
    assert!(service.list_for(&sams, Some(&sam)).is_empty());
}

/// A way to speak that a test steers: it keeps what it is given to say.
#[derive(Default)]
struct FakeSpeech {
    silent: Mutex<bool>,
    busy: Mutex<bool>,
    given: Mutex<Vec<(DeviceId, SpokenNotice)>>,
}

impl SpeechPath for FakeSpeech {
    fn can_speak(&self, _device: &DeviceId) -> bool {
        !*self.silent.lock().unwrap()
    }

    fn is_free(&self, _device: &DeviceId) -> bool {
        !*self.busy.lock().unwrap()
    }

    fn speak(&self, device: &DeviceId, notice: SpokenNotice) {
        self.given.lock().unwrap().push((device.clone(), notice));
    }
}

impl FakeSpeech {
    /// What is said now, taken out: the test ends it.
    fn take(&self) -> Vec<(DeviceId, SpokenNotice)> {
        std::mem::take(&mut self.given.lock().unwrap())
    }
}

fn setup_speaking() -> (Setup, Arc<FakeSpeech>) {
    let setup = setup();
    let speech = Arc::new(FakeSpeech::default());
    let path: Arc<dyn SpeechPath> = speech.clone();
    setup.service.set_speech_path(Arc::downgrade(&path));
    (setup, speech)
}

fn announce(service: &NotificationService, target: SendTarget, title: &str) {
    let request = SendRequest {
        target,
        title: title.to_owned(),
        body: String::new(),
        announcement: true,
        kind: NotificationKind::Notification,
        timer_ring: None,
        list_ref: None,
        sent_by_assistant: Some(AssistantId("juno".to_owned())),
    };
    block_on(service.send(&actor("ian-phone"), request)).unwrap();
}

fn arrivals(inboxes: &Inboxes, device: &str) -> Vec<Arrival> {
    inboxes
        .take_of::<NotificationDelivered>(device)
        .into_iter()
        .map(|delivered| delivered.arrival)
        .collect()
}

#[test]
fn an_announcement_is_spoken_once_by_its_assistant_after_the_conversation() {
    let (setup, speech) = setup_speaking();
    let Setup {
        service, inboxes, ..
    } = &setup;
    *speech.busy.lock().unwrap() = true;
    announce(service, SendTarget::Person("Ian".to_owned()), "Dinner");
    // It shows at once, without a sound, and does not cut in.
    assert_eq!(arrivals(inboxes, "ian-phone"), [Arrival::Spoken]);
    service.speak_waiting();
    assert!(speech.take().is_empty());

    *speech.busy.lock().unwrap() = false;
    service.speak_waiting();
    let (device_spoken, notice) = speech.take().remove(0);
    assert_eq!(device_spoken, device("ian-phone"));
    assert_eq!(notice.text, "Dinner.");
    assert_eq!(
        notice.sent_by_assistant,
        Some(AssistantId("juno".to_owned()))
    );
    // The loop was in the middle of something: it is tried again.
    notice.end(AnnouncementEnd::Busy);
    service.speak_waiting();
    speech.take().remove(0).1.end(AnnouncementEnd::Spoken);
    service.speak_waiting();
    assert!(speech.take().is_empty());
    assert!(inboxes.take("ian-phone").is_empty());
}

#[test]
fn what_is_not_spoken_alerts_with_a_sound() {
    let (setup, speech) = setup_speaking();
    let Setup {
        service,
        inboxes,
        clock,
    } = &setup;
    let to_ian = || SendTarget::Person("Ian".to_owned());
    // No voice path: it never arrives as spoken.
    *speech.silent.lock().unwrap() = true;
    announce(service, to_ian(), "One");
    assert_eq!(arrivals(inboxes, "ian-phone"), [Arrival::Sound]);

    // The connection closed before a word was heard.
    *speech.silent.lock().unwrap() = false;
    announce(service, to_ian(), "Two");
    drop(speech.take());
    service.speak_waiting();
    assert_eq!(
        arrivals(inboxes, "ian-phone"),
        [Arrival::Spoken, Arrival::Sound]
    );

    // The conversation went on for more than ten minutes.
    *speech.busy.lock().unwrap() = true;
    announce(service, to_ian(), "Three");
    assert_eq!(arrivals(inboxes, "ian-phone"), [Arrival::Spoken]);
    clock.advance(11 * 60_000);
    service.speak_waiting();
    assert_eq!(arrivals(inboxes, "ian-phone"), [Arrival::Sound]);
    assert!(speech.take().is_empty());

    // The device was away for longer than that.
    *speech.busy.lock().unwrap() = false;
    service.device_disconnected(&device("ian-phone"));
    announce(service, to_ian(), "Four");
    clock.advance(11 * 60_000);
    service.device_connected(&device("ian-phone"));
    assert!(!arrivals(inboxes, "ian-phone").contains(&Arrival::Spoken));
    assert!(speech.take().is_empty());
}

#[test]
fn one_that_waits_when_quiet_hours_begin_sounds_when_they_end() {
    let (setup, speech) = setup_speaking();
    let Setup {
        service,
        inboxes,
        clock,
    } = &setup;
    // START is sixteen minutes past midnight.
    let at_night = |start_minute, end_minute| WeeklySchedule {
        windows: vec![WeeklyWindow {
            weekdays: vec![Weekday::Thursday],
            start_minute,
            end_minute,
        }],
    };
    *speech.busy.lock().unwrap() = true;
    announce(service, SendTarget::Person("Ian".to_owned()), "Dinner");
    assert_eq!(arrivals(inboxes, "ian-phone"), [Arrival::Spoken]);
    service.set_person_quiet(ian(), at_night(20, 7 * 60));
    clock.advance(5 * 60_000);
    *speech.busy.lock().unwrap() = false;
    service.speak_waiting();
    assert!(speech.take().is_empty());
    assert!(arrivals(inboxes, "ian-phone").is_empty());

    clock.advance(7 * HOUR_MS as u64);
    service.tick();
    assert_eq!(arrivals(inboxes, "ian-phone"), [Arrival::Sound]);
}

#[test]
fn one_that_is_read_in_the_quiet_hours_makes_no_sound_when_they_end() {
    let (setup, speech) = setup_speaking();
    let Setup {
        service,
        inboxes,
        clock,
    } = &setup;
    *speech.busy.lock().unwrap() = true;
    announce(service, SendTarget::Person("Ian".to_owned()), "Dinner");
    let shown = inboxes.take_of::<NotificationDelivered>("ian-phone");
    let id = shown[0].notification.notification_id.clone();
    service.set_person_quiet(
        ian(),
        WeeklySchedule {
            windows: vec![WeeklyWindow {
                weekdays: vec![Weekday::Thursday],
                start_minute: 0,
                end_minute: 7 * 60,
            }],
        },
    );
    service.speak_waiting();
    let phone = actor("ian-phone");
    let taken_in = NotificationsReceived {
        delivery_ids: vec![shown[0].delivery_id.clone()],
    };
    service.handle(&phone, &Envelope::new(MessageId(1), &taken_in).unwrap());
    service.handle(&phone, &acted(&id, NotificationAction::Open));

    clock.advance(7 * HOUR_MS as u64);
    service.tick();
    assert!(arrivals(inboxes, "ian-phone").is_empty());
}

#[test]
fn a_shared_device_says_only_who_a_personal_one_is_for() {
    let (setup, speech) = setup_speaking();
    let Setup { service, .. } = &setup;
    let mut to_tablet = rule(RuleWhat::Everything, "tablet");
    to_tablet.arrival = Arrival::Spoken;
    service.set_rules(vec![to_tablet]);
    service.post_to_person_from(ian(), "email", "Dentist", "Your results are in");
    let (_, notice) = speech.take().remove(0);
    assert_eq!(notice.text, "Ian, you have a new email.");
    assert_eq!(notice.said_for_follow_up, "Ian, you have a new email.");
    notice.end(AnnouncementEnd::Spoken);

    // The household's own is said as it is.
    service.speak_waiting();
    announce(service, SendTarget::Device("tablet".to_owned()), "Dinner");
    assert_eq!(speech.take().remove(0).1.text, "Dinner.");
}

#[test]
fn a_settled_notification_leaves_for_the_history_after_the_days_kept() {
    let db = Database::open_in_memory().unwrap();
    let Setup {
        service,
        inboxes,
        clock,
    } = setup_on(db.clone());
    let id = service.post_to_person(ian(), "Backup", "Done");
    let open = service.post_to_person(ian(), "Still open", "");
    let phone = actor("ian-phone");
    assert!(service.handle(&phone, &acted(&id, NotificationAction::Acknowledge)));
    service.set_settled_kept_days(2);
    clock.advance(47 * HOUR_MS as u64);
    service.tick();
    assert!(service.notification(&id).is_some());

    inboxes.take("ian-phone");
    clock.advance(HOUR_MS as u64);
    service.tick();
    assert!(service.notification(&id).is_none());
    assert!(service.notification(&open).is_some());
    let removed = inboxes.take_of::<NotificationRemoved>("ian-phone");
    assert_eq!(removed.len(), 1);
    let kept: (String, i64) = db
        .with(|connection| {
            connection.query_row(
                "SELECT title, settled_at FROM past_notifications",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
        })
        .unwrap();
    assert_eq!(kept, ("Backup".to_owned(), START));
    // Gone after a restart too.
    let Setup { service, .. } = setup_on(db.clone());
    assert!(service.notification(&id).is_none());

    // Its source deletes it, as an email that is no longer kept: its text goes as well.
    service.remove_notification(&id).unwrap();
    let left: i64 = db
        .with(|connection| {
            connection.query_row("SELECT count(*) FROM past_notifications", [], |row| {
                row.get(0)
            })
        })
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn removing_a_wrong_match_notice_removes_the_snippet_only() {
    let db = Database::open_in_memory().unwrap();
    let sam = PersonId("sam".to_owned());
    let directory = MemoryDirectory::new()
        .add_person(ian(), "Ian", true)
        .add_person(sam.clone(), "Sam", true)
        .add_device(device("ian-phone"), "Ian's phone", Some(ian()), true)
        .add_device(device("sam-phone"), "Sam's phone", Some(sam.clone()), true);
    let clock = Arc::new(FakeClock::new(Timestamp(START)));
    let service_with = |directory: MemoryDirectory| {
        NotificationService::new(
            db.clone(),
            clock.clone(),
            Arc::new(directory),
            Arc::new(FixedOffsetCalendar { offset_minutes: 0 }),
            Arc::new(Inboxes::default()),
        )
        .unwrap()
    };
    let service = service_with(directory);
    let log = Arc::new(DatabaseWrongMatchLog::new(db.clone(), clock.clone()));
    let report = log
        .record(WrongMatchLogEntry {
            at: Timestamp(START),
            device: device("tablet"),
            assistant: AssistantId("home".to_owned()),
            matched_person: sam.clone(),
            report_method: ReportedBy::Touch,
            snippet_sent: true,
            matched_utterance: Some(Vec::new()),
            snippet_kept_until: Some(Timestamp(START + HOUR_MS)),
        })
        .unwrap();
    service.post_voice_match_report(report.0);
    let notice = NotificationId(format!("voice-match-report:{}:ian", report.0));
    let delete = acted(&notice, NotificationAction::Delete);
    let has_snippet = || log.reports().unwrap()[0].1.matched_utterance.is_some();

    // Another admin cannot remove it.
    let sams_actor = Actor {
        device: device("sam-phone"),
        person: Some(sam.clone()),
        role: Some(Role::Admin),
    };
    assert!(service.handle(&sams_actor, &delete));
    assert!(has_snippet());
    drop(service);

    // Sam is no admin any more: only Sam's own notice goes.
    let service = service_with(
        MemoryDirectory::new()
            .add_person(ian(), "Ian", true)
            .add_person(sam.clone(), "Sam", false)
            .add_device(device("ian-phone"), "Ian's phone", Some(ian()), true)
            .add_device(device("sam-phone"), "Sam's phone", Some(sam.clone()), true),
    );
    let sams = NotificationOwner::Person {
        person: sam.clone(),
    };
    let sams_notice = NotificationId(format!("voice-match-report:{}:sam", report.0));
    assert!(service.handle(
        &sams_actor,
        &acted(&sams_notice, NotificationAction::Delete)
    ));
    assert!(service.list_for(&sams, Some(&sam)).is_empty());
    assert!(has_snippet());

    assert!(service.handle(&actor("ian-phone"), &delete));

    assert!(!has_snippet());
    assert_eq!(log.reports().unwrap().len(), 1);
    assert!(service.list_for(&ian_owner(), Some(&ian())).is_empty());
}
