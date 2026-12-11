//! A few checks on the wire shape of the messages.

use heem_protocol::ids::{DeviceId, ListId, LogId, PersonId, TimerId, Timestamp, Version};
use heem_protocol::lists::{ListEntry, ListItemEntry, ListsList, ListsListed};
use heem_protocol::notifications::{
    Notification, NotificationAction, NotificationId, NotificationKind, NotificationOwner, Section,
    TimerRing,
};
use heem_protocol::session::{Capabilities, Hello, PROTOCOL_VERSION};
use heem_protocol::setup::{
    MailSecurity, SetupMailAccount, SetupRefused, SetupRefusedReason, SetupSaved,
};
use heem_protocol::timers::{
    TimerChanged, TimerEntry, TimerKind, TimerRingPlace, TimerSet, TimerState, TimersList,
    TimersListed,
};
use heem_protocol::{Envelope, Message, MessageIds};

#[test]
fn hello_round_trips_through_the_envelope() {
    let hello = Hello {
        version: PROTOCOL_VERSION,
        app_version: "0.1.0".into(),
        credential: None,
        capabilities: Capabilities::default(),
    };
    let envelope = Envelope::new(MessageIds::new().next(), &hello).unwrap();
    let json = envelope.to_json().unwrap();
    // The keys of the body come out in the order of the fields.
    assert_eq!(
        json,
        r#"{"type":"session.hello","id":1,"body":{"version":{"major":1,"minor":0},"app_version":"0.1.0","capabilities":{"screen":false,"text_input":false,"microphone":false,"speaker":false,"wake_word_on_device":false,"media":false,"notifications_source":false,"notifications_actions":false,"clipboard":false,"window_control":false,"start_applications":false,"always_on":false,"idle_screen":false}}}"#
    );
    let back = Envelope::from_json(&json).unwrap();
    assert_eq!(back.decode::<Hello>().unwrap().unwrap(), hello);
}

#[test]
fn approve_and_refuse_actions_round_trip() {
    for (action, json) in [
        (NotificationAction::Approve, r#"{"type":"approve"}"#),
        (NotificationAction::Refuse, r#"{"type":"refuse"}"#),
    ] {
        assert_eq!(serde_json::to_string(&action).unwrap(), json);
        assert_eq!(
            serde_json::from_str::<NotificationAction>(json).unwrap(),
            action
        );
    }
}

#[test]
fn capabilities_default_and_ignore_unknown_fields() {
    let empty: Capabilities = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, Capabilities::default());

    let future: Capabilities = serde_json::from_str(r#"{"screen":true,"hologram":true}"#).unwrap();
    assert!(future.screen);
    assert!(!future.speaker);
}

#[test]
fn setup_messages_wire_shape() {
    let refused = SetupRefused {
        reason: SetupRefusedReason::AlreadySetUp,
        detail: None,
    };
    assert_eq!(
        serde_json::to_string(&refused).unwrap(),
        r#"{"reason":"already_set_up"}"#
    );
    let mail: SetupMailAccount = serde_json::from_str(
        r#"{"host":"h","port":465,"security":"start_tls","username":"u","password":"p","from_address":"a@b"}"#,
    )
    .unwrap();
    assert_eq!(mail.security, MailSecurity::StartTls);
    assert_eq!(SetupSaved::TYPE, "setup.saved");
    assert_eq!(serde_json::to_string(&SetupSaved {}).unwrap(), "{}");
}

#[test]
fn timers_list_and_listed_round_trip() {
    let list = TimersList {};
    assert_eq!(TimersList::TYPE, "timers.list");
    let envelope = Envelope::new(MessageIds::new().next(), &list).unwrap();
    assert_eq!(
        envelope.to_json().unwrap(),
        r#"{"type":"timers.list","id":1,"body":{}}"#
    );

    let listed = TimersListed {
        timers: vec![TimerEntry {
            timer_id: TimerId("t1".into()),
            timer_kind: TimerKind::Timer,
            label: "pasta".into(),
            owner_person_id: None,
            set_by_person_id: Some(PersonId("p".into())),
            set_on_device_id: DeviceId("d".into()),
            ring_on_device_id: None,
            duration_ms: Some(600_000),
            minute_of_day: None,
            repeat_weekdays: vec![],
            next_due_at: None,
            created_at: Timestamp(1000),
            timer_state: TimerState::Paused,
            remaining_ms: Some(5000),
            timer_version: Version(3),
        }],
    };
    let envelope = Envelope::new(MessageIds::new().next(), &listed).unwrap();
    let json = envelope.to_json().unwrap();
    assert_eq!(
        json,
        r#"{"type":"timers.listed","id":1,"body":{"timers":[{"timer_id":"t1","timer_kind":"timer","label":"pasta","set_by_person_id":"p","set_on_device_id":"d","duration_ms":600000,"repeat_weekdays":[],"created_at":1000,"timer_state":"paused","remaining_ms":5000,"timer_version":3}]}}"#
    );
    let back = Envelope::from_json(&json).unwrap();
    assert_eq!(back.decode::<TimersListed>().unwrap().unwrap(), listed);
}

#[test]
fn timer_set_payload_json() {
    let set = TimerSet {
        timer_id: TimerId("t1".into()),
        temporary_timer_id: Some("tmp1".into()),
        timer_kind: TimerKind::Alarm,
        label: "wake".into(),
        owner_person_id: Some(PersonId("p".into())),
        set_by_person_id: None,
        set_on_device_id: DeviceId("d".into()),
        ring_on_device_id: None,
        duration_ms: None,
        minute_of_day: Some(450),
        repeat_weekdays: vec![0, 1],
        next_due_at: Some(Timestamp(2000)),
        created_at: Timestamp(1000),
    };
    let json = serde_json::to_string(&set).unwrap();
    assert_eq!(
        json,
        r#"{"timer_id":"t1","temporary_timer_id":"tmp1","timer_kind":"alarm","label":"wake","owner_person_id":"p","set_on_device_id":"d","minute_of_day":450,"repeat_weekdays":[0,1],"next_due_at":2000,"created_at":1000}"#
    );
    assert_eq!(serde_json::from_str::<TimerSet>(&json).unwrap(), set);
}

#[test]
fn timer_changed_ring_place_json() {
    let mut changed = TimerChanged {
        timer_id: TimerId("t1".into()),
        label: None,
        duration_ms: None,
        minute_of_day: None,
        repeat_weekdays: None,
        ring_place: Some(TimerRingPlace::SetOnDevice),
        next_due_at: None,
        remaining_ms: None,
    };
    let json = serde_json::to_string(&changed).unwrap();
    assert_eq!(
        json,
        r#"{"timer_id":"t1","ring_place":{"ring_place_kind":"set_on_device"}}"#
    );
    assert_eq!(
        serde_json::from_str::<TimerChanged>(&json).unwrap(),
        changed
    );
    changed.ring_place = Some(TimerRingPlace::Device {
        device_id: DeviceId("d2".into()),
    });
    let json = serde_json::to_string(&changed).unwrap();
    assert_eq!(
        json,
        r#"{"timer_id":"t1","ring_place":{"ring_place_kind":"device","device_id":"d2"}}"#
    );
    assert_eq!(
        serde_json::from_str::<TimerChanged>(&json).unwrap(),
        changed
    );
}

#[test]
fn notification_with_timer_ring_json() {
    let notification = Notification {
        notification_id: NotificationId("n1".into()),
        owner: NotificationOwner::Household,
        kind: NotificationKind::Timer,
        source_name: "assistant".into(),
        title: "Eggs".into(),
        body: "Time is up".into(),
        arrived_at: Timestamp(3000),
        section: Section::NeedsAttention,
        needs_answer: false,
        seen_by: vec![],
        snoozed_until: None,
        answer_text: None,
        forwarded_from: None,
        waiting_for_source: false,
        timer_ring: Some(TimerRing {
            timer_id: TimerId("t1".into()),
            due_at: Timestamp(2000),
        }),
    };
    let json = serde_json::to_string(&notification).unwrap();
    assert_eq!(
        json,
        r#"{"notification_id":"n1","owner":{"type":"household"},"kind":"timer","source_name":"assistant","title":"Eggs","body":"Time is up","arrived_at":3000,"section":"needs_attention","needs_answer":false,"seen_by":[],"waiting_for_source":false,"timer_ring":{"timer_id":"t1","due_at":2000}}"#
    );
    assert_eq!(
        serde_json::from_str::<Notification>(&json).unwrap(),
        notification
    );
}

#[test]
fn lists_list_and_listed_round_trip() {
    let list = ListsList {};
    assert_eq!(ListsList::TYPE, "lists.list");
    let envelope = Envelope::new(MessageIds::new().next(), &list).unwrap();
    assert_eq!(
        envelope.to_json().unwrap(),
        r#"{"type":"lists.list","id":1,"body":{}}"#
    );

    let listed = ListsListed {
        lists: vec![ListEntry {
            list_id: ListId("shopping".into()),
            list_name: "Shopping".into(),
            list_kind: "checklist".into(),
            owner_person_id: Some(PersonId("p".into())),
            list_version: Version(2),
            list_items: vec![ListItemEntry {
                item_id: "i1".into(),
                item_text: "milk".into(),
                ticked: false,
                added_by_person_id: None,
                added_at: Timestamp(1000),
            }],
        }],
    };
    let envelope = Envelope::new(MessageIds::new().next(), &listed).unwrap();
    let json = envelope.to_json().unwrap();
    assert_eq!(
        json,
        r#"{"type":"lists.listed","id":1,"body":{"lists":[{"list_id":"shopping","list_name":"Shopping","list_kind":"checklist","owner_person_id":"p","list_version":2,"list_items":[{"item_id":"i1","item_text":"milk","ticked":false,"added_at":1000}]}]}}"#
    );
    let back = Envelope::from_json(&json).unwrap();
    assert_eq!(back.decode::<ListsListed>().unwrap().unwrap(), listed);
}

#[test]
fn log_id_json() {
    assert_eq!(
        serde_json::to_string(&LogId::Household).unwrap(),
        r#""household""#
    );
    assert_eq!(
        serde_json::to_string(&LogId::Person(PersonId("p".into()))).unwrap(),
        r#"{"person":"p"}"#
    );
}
