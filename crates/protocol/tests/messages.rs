//! A few checks on the wire shape of the messages.

use heem_protocol::a2ui::{CardAnswer, CardAnswerOutcome, CardAnswerResult, ComposedCard};
use heem_protocol::admin::SetPersonName;
use heem_protocol::admin_confirmation::{
    AdminConfirmationCodeRequested, AdminConfirmationRefused, AdminConfirmationRefusedReason,
};
use heem_protocol::call::{EndCall, MuteCall, StartCall};
use heem_protocol::character::TagMoment;
use heem_protocol::ids::{AssistantId, CardId, DeviceId, LogId, PersonId, TimerId};
use heem_protocol::notifications::NotificationAction;
use heem_protocol::people::{HouseholdMember, HouseholdPeople, HouseholdPeopleRead};
use heem_protocol::session::{Capabilities, Hello, PROTOCOL_VERSION};
use heem_protocol::setup::{
    MailSecurity, SetupMailAccount, SetupRefused, SetupRefusedReason, SetupSaved,
};
use heem_protocol::speaker::{ReportWrongMatch, SpeakerChipId, SpeakerGuest, SpeakerRecognised};
use heem_protocol::timers::{TimerChanged, TimerPaused, TimerRingPlace, TimerState, Weekday};
use heem_protocol::{Envelope, Message, MessageIds};

#[test]
fn hello_round_trips_through_the_envelope() {
    let hello = Hello {
        version: PROTOCOL_VERSION,
        app_version: "0.1.0".into(),
        credential: None,
        capabilities: Capabilities::default(),
        time_zone: None,
    };
    let envelope = Envelope::new(MessageIds::new().next(), &hello).unwrap();
    let json = envelope.to_json().unwrap();
    // The keys of the body come out in the order of the fields.
    assert_eq!(
        json,
        r#"{"type":"session.hello","id":1,"body":{"version":{"major":1,"minor":0},"app_version":"0.1.0","capabilities":{"screen":false,"text_input":false,"microphone":false,"speaker":false,"wake_word_on_device":false,"media":false,"notifications_source":false,"notifications_actions":false,"clipboard":false,"window_control":false,"open_settings":false,"start_applications":false,"always_on":false,"idle_screen":false,"admin_panel":false,"web_app":false,"can_ring_now":false}}}"#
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
fn timer_changed_wire_shape() {
    let changed = TimerChanged {
        timer_id: TimerId("t".into()),
        label: Some("tea".into()),
        duration_ms: None,
        minute_of_day: None,
        due_date: None,
        repeat_days: Some(vec![Weekday::Monday]),
        ring_on: Some(TimerRingPlace::Device {
            device_id: DeviceId("d".into()),
        }),
        next_due_at: None,
        remaining_ms: Some(5),
        switched_on: None,
        made_on: None,
    };
    let json = serde_json::to_string(&changed).unwrap();
    assert_eq!(
        json,
        r#"{"timer_id":"t","label":"tea","repeat_days":["monday"],"ring_on":{"kind":"device","device_id":"d"},"remaining_ms":5}"#
    );
    assert_eq!(
        serde_json::from_str::<TimerChanged>(&json).unwrap(),
        changed
    );
    assert_eq!(
        serde_json::to_string(&TimerRingPlace::SetOnDevice).unwrap(),
        r#"{"kind":"set_on_device"}"#
    );
}

#[test]
fn timer_paused_wire_shape() {
    let paused = TimerPaused {
        timer_id: TimerId("t".into()),
        remaining_ms: 60000,
        made_on: None,
    };
    assert_eq!(
        serde_json::to_string(&paused).unwrap(),
        r#"{"timer_id":"t","remaining_ms":60000}"#
    );
    assert_eq!(
        serde_json::to_string(&TimerState::Paused).unwrap(),
        r#""paused""#
    );
}

#[test]
fn call_messages_round_trip() {
    let start = StartCall {
        assistant: AssistantId("a".into()),
    };
    let json = serde_json::to_string(&start).unwrap();
    assert_eq!(json, r#"{"assistant":"a"}"#);
    assert_eq!(serde_json::from_str::<StartCall>(&json).unwrap(), start);
    assert_eq!(StartCall::TYPE, "call.start");

    let mute = MuteCall { muted: true };
    let json = serde_json::to_string(&mute).unwrap();
    assert_eq!(json, r#"{"muted":true}"#);
    assert_eq!(serde_json::from_str::<MuteCall>(&json).unwrap(), mute);
    assert_eq!(MuteCall::TYPE, "call.mute");

    assert_eq!(serde_json::to_string(&EndCall {}).unwrap(), "{}");
    assert_eq!(serde_json::from_str::<EndCall>("{}").unwrap(), EndCall {});
    assert_eq!(EndCall::TYPE, "call.end");
}

#[test]
fn speaker_messages_round_trip() {
    let recognised = SpeakerRecognised {
        chip: SpeakerChipId(7),
        person: PersonId("p".into()),
        name: None,
        has_photo: true,
        accent: Some(serde_json::json!("teal")),
    };
    let json = serde_json::to_string(&recognised).unwrap();
    assert_eq!(
        json,
        r#"{"chip":7,"person":"p","has_photo":true,"accent":"teal"}"#
    );
    assert_eq!(
        serde_json::from_str::<SpeakerRecognised>(&json).unwrap(),
        recognised
    );
    assert_eq!(SpeakerRecognised::TYPE, "speaker.recognised");

    assert_eq!(serde_json::to_string(&SpeakerGuest {}).unwrap(), "{}");
    assert_eq!(SpeakerGuest::TYPE, "speaker.guest");
    let report = ReportWrongMatch {
        chip: SpeakerChipId(7),
    };
    let json = serde_json::to_string(&report).unwrap();
    assert_eq!(json, r#"{"chip":7}"#);
    assert_eq!(
        serde_json::from_str::<ReportWrongMatch>(&json).unwrap(),
        report
    );
    assert_eq!(ReportWrongMatch::TYPE, "speaker.wrong_match");
}

#[test]
fn set_person_name_round_trips() {
    let set = SetPersonName {
        person: PersonId("p".into()),
        name: "Ada".into(),
    };
    let json = serde_json::to_string(&set).unwrap();
    assert_eq!(json, r#"{"person":"p","name":"Ada"}"#);
    assert_eq!(serde_json::from_str::<SetPersonName>(&json).unwrap(), set);
    assert_eq!(SetPersonName::TYPE, "people.set_name");
}

#[test]
fn household_people_round_trips() {
    let people = HouseholdPeople {
        people: vec![
            HouseholdMember {
                person: PersonId("p".into()),
                name: Some("Ada".into()),
                accent: Some(serde_json::json!("blue")),
                has_photo: true,
            },
            HouseholdMember {
                person: PersonId("q".into()),
                name: None,
                accent: None,
                has_photo: false,
            },
        ],
    };
    let json = serde_json::to_string(&people).unwrap();
    assert_eq!(
        json,
        r#"{"people":[{"person":"p","name":"Ada","accent":"blue","has_photo":true},{"person":"q","has_photo":false}]}"#
    );
    assert_eq!(
        serde_json::from_str::<HouseholdPeople>(&json).unwrap(),
        people
    );
    assert_eq!(HouseholdPeople::TYPE, "people.household");
    assert_eq!(HouseholdPeopleRead::TYPE, "people.household_read");
}

#[test]
fn a_tag_at_a_text_offset_round_trips() {
    let moment = TagMoment::AtTextOffset {
        text_offset_chars: 7,
    };
    let json = serde_json::to_string(&moment).unwrap();
    assert_eq!(json, r#"{"kind":"at_text_offset","text_offset_chars":7}"#);
    assert_eq!(serde_json::from_str::<TagMoment>(&json).unwrap(), moment);
}

#[test]
fn composed_card_round_trips() {
    let card = ComposedCard {
        card_id: CardId("c".into()),
        assistant: AssistantId("a".into()),
        a2ui_messages: vec![serde_json::json!({"version": "v1.0"})],
    };
    let json = serde_json::to_string(&card).unwrap();
    assert_eq!(
        json,
        r#"{"card_id":"c","assistant":"a","a2ui_messages":[{"version":"v1.0"}]}"#
    );
    assert_eq!(serde_json::from_str::<ComposedCard>(&json).unwrap(), card);
    assert_eq!(ComposedCard::TYPE, "a2ui.card");
}

#[test]
fn card_answer_round_trips_and_its_debug_form_has_no_values() {
    let json = r#"{"card_id":"c","assistant":"a","action_name":"send","action_values":{"choice":"private-choice"},"entered_values":{"note":"private-note"}}"#;
    let answer: CardAnswer = serde_json::from_str(json).unwrap();
    assert_eq!(answer.action_values["choice"], "private-choice");
    assert_eq!(answer.entered_values["note"], "private-note");
    assert_eq!(serde_json::to_string(&answer).unwrap(), json);
    assert_eq!(CardAnswer::TYPE, "a2ui.answer");

    let debug = format!("{answer:?}");
    assert!(debug.contains("send"));
    assert!(!debug.contains("private"));
    assert!(!debug.contains("note"));

    let envelope = Envelope::new(MessageIds::new().next(), &answer).unwrap();
    let debug = format!("{envelope:?}");
    assert!(debug.contains("a2ui.answer"));
    assert!(!debug.contains("private"));
    assert!(!debug.contains("note"));
}

#[test]
fn card_answer_result_round_trips() {
    for (outcome, name) in [
        (CardAnswerOutcome::Accepted, "accepted"),
        (CardAnswerOutcome::CardUnknown, "card_unknown"),
        (CardAnswerOutcome::AlreadyAnswered, "already_answered"),
        (CardAnswerOutcome::UnknownAction, "unknown_action"),
        (CardAnswerOutcome::TooLarge, "too_large"),
        (CardAnswerOutcome::Busy, "busy"),
    ] {
        let result = CardAnswerResult {
            card_id: CardId("c".into()),
            outcome,
        };
        let json = serde_json::to_string(&result).unwrap();
        assert_eq!(json, format!(r#"{{"card_id":"c","outcome":"{name}"}}"#));
        assert_eq!(
            serde_json::from_str::<CardAnswerResult>(&json).unwrap(),
            result
        );
    }
    assert_eq!(CardAnswerResult::TYPE, "a2ui.answer_result");
}

#[test]
fn admin_confirmation_refused_wire_shape() {
    let refused = AdminConfirmationRefused {
        reason: AdminConfirmationRefusedReason::TooManyTries,
    };
    assert_eq!(
        serde_json::to_string(&refused).unwrap(),
        r#"{"reason":"too_many_tries"}"#
    );
    assert_eq!(AdminConfirmationRefused::TYPE, "admin_confirmation.refused");
    assert_eq!(
        serde_json::to_string(&AdminConfirmationCodeRequested {}).unwrap(),
        "{}"
    );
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
