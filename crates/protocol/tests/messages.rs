//! A few checks on the wire shape of the messages.

use heem_protocol::ids::{LogId, PersonId};
use heem_protocol::notifications::NotificationAction;
use heem_protocol::session::{Capabilities, Hello, PROTOCOL_VERSION};
use heem_protocol::setup::{
    MailSecurity, SetupMailAccount, SetupRefused, SetupRefusedReason, SetupSaved,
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
