//! First-run set-up, signing in, and pairing, over the `/connection` WebSocket.

mod common;

use std::time::Duration;

use common::client::{TestClient, code_sent_to};
use common::{SmtpSink, start_server};
use heem_core::settings::{INTERFACE_LANGUAGE, SettingOwner};
use heem_core::timers::{NewTimer, TimerKind, Timers};
use heem_protocol::admin::{DeviceInvitesListed, DevicesListed, ListDeviceInvites, ListDevices};
use heem_protocol::assistants::AssistantsAssigned;
use heem_protocol::devices::{
    ApproveDevice, CreateDeviceInvite, DeviceDone, DeviceInviteCreated, ListWaitingDevices,
    RevokeDevice, WaitingDevices,
};
use heem_protocol::enrolment::EnrolmentState;
use heem_protocol::figure_files::AssistantFigures;
use heem_protocol::glance::GlanceBarsChanged;
use heem_protocol::health::{Ping, Pong};
use heem_protocol::ids::{ChangeId, Credential, LogId, Seq, Version};
use heem_protocol::models::{ModelsList, ModelsStates};
use heem_protocol::people::{ListPeople, PeopleListed, Role};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::{Capabilities, CapabilitiesChanged, Hello, PROTOCOL_VERSION, Welcome};
use heem_protocol::setup::{SetupAiProvider, SetupHousehold, SetupNeeded, SetupSaved};
use heem_protocol::signin::{
    CodeSent, DeviceForm, DeviceKind, Granted, Refused, RefusedReason, Register, SignInAccepted,
    SignInCode, SignInEmail, SignInInvite, WaitingForApproval, Withdraw, Withdrawn,
};
use heem_protocol::sync::{Change, Events, Follow, NOT_ALLOWED, Push, PushResult};
use heem_server::RunningServer;
use serde_json::json;

/// Answer a ping, so that everything the server sent before has been received.
async fn settle(client: &mut TestClient) {
    let _: Pong = client.ask(&Ping {}).await;
}

/// Set up a new server and sign in its first admin. Gives the admin's connection.
async fn first_admin(server: &RunningServer, sink: &SmtpSink) -> (TestClient, Granted) {
    let mut admin = TestClient::connect(server).await;
    admin.hello(None).await;
    admin.set_mail_account(sink).await;
    let granted = admin.sign_in_personal(sink, "admin@example.org").await;
    (admin, granted)
}

fn household_change(change: &str) -> Push {
    Push {
        changes: vec![Change {
            change: ChangeId(change.to_string()),
            log: LogId::Household,
            record_key: None,
            based_on: None,
            creates_record: false,
            kind: "note.added".to_string(),
            data: json!({ "text": change }),
        }],
    }
}

#[tokio::test]
async fn the_first_admin_sets_up_the_server() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut client = TestClient::connect(&server).await;
    let welcome = client.hello(None).await;
    assert_eq!(welcome.household_name, "Heem");
    assert_eq!(welcome.device, None);
    let (needed, _) = client.expect::<SetupNeeded>().await;
    assert!(!needed.mail_account_set);

    // Without a mail account no code can be sent.
    let refused = client
        .ask::<_, heem_protocol::setup::SetupRefused>(&SignInEmail {
            email: "admin@example.org".to_string(),
        })
        .await;
    assert_eq!(
        refused.reason,
        heem_protocol::setup::SetupRefusedReason::MailFailed
    );

    client.set_mail_account(&sink).await;
    let _: SetupSaved = client
        .ask(&SetupHousehold {
            household_name: "Casa Test".to_string(),
            interface_language: "en".to_string(),
            time_zone: None,
            household_address: "casa.invalid".to_string(),
            household_address_confirmed: true,
        })
        .await;
    // Nobody is signed in yet, so the change names no person and no device.
    let mut changes = server
        .state
        .settings
        .audit()
        .list(&Default::default())
        .unwrap();
    changes.retain(|change| change.setting_key == INTERFACE_LANGUAGE);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].changed_by, None);
    assert_eq!(changes[0].changed_from_device, None);
    let _: CodeSent = client
        .ask(&SignInEmail {
            email: "Admin@Example.org".to_string(),
        })
        .await;
    assert_eq!(sink.messages().len(), 1);
    assert_eq!(code_sent_to(&sink, "admin@example.org").len(), 6);

    let granted = client.sign_in_personal(&sink, "admin@example.org").await;
    assert_eq!(granted.role, Some(Role::Admin));
    let person = granted
        .person
        .clone()
        .expect("a personal device has a person");
    let admin = server
        .state
        .identity
        .person_by_email("admin@example.org")
        .unwrap()
        .expect("the person exists");
    assert_eq!(admin.id, person);
    assert_eq!(admin.role, Role::Admin);

    // The admin who signed in is told that the set-up is not finished, and so is
    // one who reloads before the AI provider is saved.
    let _ = client.expect::<SetupNeeded>().await;
    let mut early = TestClient::connect(&server).await;
    early.hello(Some(&granted.credential)).await;
    let _ = early.expect::<SetupNeeded>().await;

    // The admin was told its assistants right after being granted (none yet).
    // The AI provider save makes the default assistant. The model may be empty.
    let _: SetupSaved = client
        .ask(&SetupAiProvider {
            assistant_name: "Heem".to_string(),
            language: "en".to_string(),
            provider_name: "openrouter".to_string(),
            model_name: String::new(),
            api_key: "sk-test-key".to_string(),
            household_address: "casa.invalid".to_string(),
        })
        .await;
    assert!(client.has_seen::<AssistantsAssigned>());

    // The device comes back with its credential and is told its assistants.
    let mut again = TestClient::connect(&server).await;
    let welcome: Welcome = again.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.device, Some(granted.device.clone()));
    assert_eq!(welcome.person, Some(person));
    assert_eq!(welcome.role, Some(Role::Admin));
    assert_eq!(welcome.household_name, "Casa Test");
    let (assigned, envelope) = again.expect::<AssistantsAssigned>().await;
    assert_eq!(envelope.re, None);
    assert_eq!(assigned.assistants.len(), 1);
    assert_eq!(assigned.assistants[0].name, "Heem");
    settle(&mut again).await;
    assert!(!again.has_seen::<SetupNeeded>());

    // Once there is an admin, set-up is for admins only.
    let mut stranger = TestClient::connect(&server).await;
    stranger.hello(None).await;
    settle(&mut stranger).await;
    assert!(!stranger.has_seen::<SetupNeeded>());
    let refused: heem_protocol::setup::SetupRefused = stranger
        .ask(&SetupHousehold {
            household_name: "Mine".to_string(),
            interface_language: "en".to_string(),
            time_zone: None,
            household_address: "mine.invalid".to_string(),
            household_address_confirmed: true,
        })
        .await;
    assert_eq!(
        refused.reason,
        heem_protocol::setup::SetupRefusedReason::AlreadySetUp
    );
    assert_eq!(server.state.identity.household_name().unwrap(), "Casa Test");

    server.shutdown().await;
}

#[tokio::test]
async fn the_language_of_the_welcome_becomes_the_households_and_an_unknown_one_is_english() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let household = |name: &str, language: &str| SetupHousehold {
        household_name: name.to_string(),
        interface_language: language.to_string(),
        time_zone: None,
        household_address: "casa.invalid".to_string(),
        household_address_confirmed: true,
    };
    let stored = || {
        server
            .state
            .settings
            .values()
            .value(&SettingOwner::Household, INTERFACE_LANGUAGE)
            .unwrap()
    };

    // A language the interface does not have becomes English. A set-up that is
    // started again saves again, and changes the language once.
    assert_eq!(stored(), None);
    for (name, language) in [("Casa Test", "xx"), ("Casa Nova", "en")] {
        let _: SetupSaved = admin.ask(&household(name, language)).await;
        assert_eq!(stored(), Some(json!("en")));
        assert_eq!(server.state.identity.household_name().unwrap(), name);
    }
    let mut changes = server
        .state
        .settings
        .audit()
        .list(&Default::default())
        .unwrap();
    changes.retain(|change| change.setting_key == INTERFACE_LANGUAGE);
    assert_eq!(changes.len(), 1);
    assert!(changes[0].changed_by.is_some());

    server.shutdown().await;
}

#[tokio::test]
async fn an_admins_device_fills_in_a_time_zone_that_was_never_set() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, granted) = first_admin(&server, &sink).await;
    let zone = || server.state.notification_calendar.zone_name();
    assert_eq!(zone(), "UTC");

    // A household from before the set-up asked for it. A second device changes nothing.
    for said in ["Europe/Amsterdam", "Asia/Tokyo"] {
        let mut device = TestClient::connect(&server).await;
        let _: Welcome = device
            .ask(&Hello {
                version: PROTOCOL_VERSION,
                app_version: "test".to_string(),
                credential: Some(granted.credential.clone()),
                capabilities: Capabilities::default(),
                time_zone: Some(said.to_string()),
            })
            .await;
        assert_eq!(zone(), "Europe/Amsterdam");
    }

    let guessed = || {
        server
            .state
            .settings
            .values()
            .value(&SettingOwner::Household, "household_time_zone_from_device")
            .unwrap()
    };
    assert_eq!(guessed(), Some(json!(true)));

    // The set-up refuses a name that is no zone, and its choice wins, also when it is
    // the one the device named.
    let choice = |name: &str| SetupHousehold {
        household_name: "Casa Test".to_string(),
        interface_language: "en".to_string(),
        time_zone: Some(name.to_string()),
        household_address: "casa.invalid".to_string(),
        household_address_confirmed: true,
    };
    let refused: heem_protocol::setup::SetupRefused = admin.ask(&choice("Mars/Olympus")).await;
    assert_eq!(
        refused.reason,
        heem_protocol::setup::SetupRefusedReason::TimeZoneNotKnown
    );
    for name in ["Europe/Amsterdam", "Europe/Lisbon"] {
        let _: SetupSaved = admin.ask(&choice(name)).await;
        assert_eq!(zone(), name);
        assert_eq!(guessed(), Some(json!(false)));
    }

    // The reload of each minute leaves the zone alone, also when it reads another one.
    let settings = &server.state.settings;
    settings
        .values()
        .put_value(
            &SettingOwner::Household,
            "household_time_zone",
            &json!("UTC"),
        )
        .unwrap();
    heem_server::bootstrap::load_notification_settings(&server.state);
    assert_eq!(zone(), "Europe/Lisbon");

    // When the alarms cannot be moved, the save fails and nothing of it is kept.
    let entries = settings.audit().list(&Default::default()).unwrap().len();
    server
        .state
        .database
        .with(|connection| connection.execute_batch("DROP TABLE timer_time_zone"))
        .unwrap();
    let saved = settings
        .save_in_setup(None, None, "household_time_zone", json!("Asia/Tokyo"))
        .await;
    assert!(saved.is_err());
    assert_eq!(zone(), "Europe/Lisbon");
    assert_eq!(
        settings
            .values()
            .value(&SettingOwner::Household, "household_time_zone")
            .unwrap(),
        Some(json!("UTC"))
    );
    assert_eq!(
        settings.audit().list(&Default::default()).unwrap().len(),
        entries
    );

    server.shutdown().await;
}

#[tokio::test]
async fn models_are_listed_during_set_up_for_the_confirmed_first_admin_only() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut stranger = TestClient::connect(&server).await;
    stranger.hello(None).await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;

    // No admin has confirmed an address yet.
    let _: PermissionDenied = stranger.ask(&ModelsList {}).await;
    let _: PermissionDenied = admin.ask(&ModelsList {}).await;

    // The first admin confirms an address and has not registered a device yet.
    let _: CodeSent = admin
        .ask(&SignInEmail {
            email: "admin@example.org".to_string(),
        })
        .await;
    let _: SignInAccepted = admin
        .ask(&SignInCode {
            email: "admin@example.org".to_string(),
            code: code_sent_to(&sink, "admin@example.org"),
        })
        .await;
    let states: ModelsStates = admin.ask(&ModelsList {}).await;
    assert!(!states.models.is_empty());

    // Another connection of the household is still refused.
    let _: PermissionDenied = stranger.ask(&ModelsList {}).await;

    server.shutdown().await;
}

#[tokio::test]
async fn an_emailed_code_works_on_a_new_connection_and_keeps_its_count_of_tries() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let email = "admin@example.org".to_string();
    let mut asked = TestClient::connect(&server).await;
    asked.hello(None).await;
    asked.set_mail_account(&sink).await;
    let ask = SignInEmail {
        email: email.clone(),
    };
    let _: CodeSent = asked.ask(&ask).await;
    let enter = |code: String| SignInCode {
        email: email.clone(),
        code,
    };

    async fn wrong_try(server: &RunningServer, wrong: &SignInCode) {
        let mut other = TestClient::connect(server).await;
        other.hello(None).await;
        let refused: Refused = other.ask(wrong).await;
        assert_eq!(refused.reason, RefusedReason::Wrong);
    }
    let first = code_sent_to(&sink, &email);
    for _ in 0..4 {
        wrong_try(&server, &enter("wrong".to_string())).await;
    }

    // Asking again mails the same code. The connection that asked for it is gone
    // when it is entered.
    let _: CodeSent = asked.ask(&ask).await;
    assert_eq!(code_sent_to(&sink, &email), first);
    drop(asked);
    let mut back = TestClient::connect(&server).await;
    back.hello(None).await;
    let _: SignInAccepted = back.ask(&enter(first)).await;

    // The fifth wrong try makes this place wait, whatever connection each came on:
    // the right code is refused there too.
    let _: CodeSent = back.ask(&ask).await;
    wrong_try(&server, &enter("wrong".to_string())).await;
    let refused: Refused = back.ask(&enter(code_sent_to(&sink, &email))).await;
    assert_eq!(refused.reason, RefusedReason::TooManyTries);

    server.shutdown().await;
}

#[tokio::test]
async fn codes_asked_for_too_often_are_refused_for_known_and_unknown_addresses_alike() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, granted) = first_admin(&server, &sink).await;
    admin
        .invite_person("member@example.org", Role::Member)
        .await;
    for address in ["member@example.org", "stranger@example.org"] {
        let ask = SignInEmail {
            email: address.to_string(),
        };
        for _ in 0..10 {
            let mut device = TestClient::connect(&server).await;
            device.hello(None).await;
            let _: CodeSent = device.ask(&ask).await;
        }
        let mut device = TestClient::connect(&server).await;
        device.hello(None).await;
        let refused: Refused = device.ask(&ask).await;
        assert_eq!(refused.reason, RefusedReason::TooManyTries);
    }
    // A device that is signed in is never shut out.
    let mut back = TestClient::connect(&server).await;
    let welcome: Welcome = back.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.device, Some(granted.device));

    server.shutdown().await;
}

#[tokio::test]
async fn the_admin_panel_is_not_told_the_assistants() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let _: SetupSaved = admin
        .ask(&SetupHousehold {
            household_name: "Casa Test".to_string(),
            interface_language: "en".to_string(),
            time_zone: None,
            household_address: "casa.invalid".to_string(),
            household_address_confirmed: true,
        })
        .await;
    admin
        .invite_person("member@example.org", Role::Member)
        .await;
    let mut panel = TestClient::connect(&server).await;
    panel.hello(None).await;
    let capabilities = Capabilities {
        screen: true,
        admin_panel: true,
        ..Capabilities::default()
    };
    panel
        .sign_in_personal_with(&sink, "member@example.org", capabilities)
        .await;
    let mut phone = TestClient::connect(&server).await;
    phone.hello(None).await;
    phone.sign_in_personal(&sink, "member@example.org").await;
    // Made after both signed in: the change goes to the phone only.
    let _: SetupSaved = admin
        .ask(&SetupAiProvider {
            assistant_name: "Heem".to_string(),
            language: "en".to_string(),
            provider_name: "openrouter".to_string(),
            model_name: String::new(),
            api_key: "sk-test-key".to_string(),
            household_address: "casa.invalid".to_string(),
        })
        .await;
    settle(&mut phone).await;
    settle(&mut panel).await;
    assert!(phone.has_seen::<AssistantsAssigned>());
    assert!(phone.has_seen::<EnrolmentState>());
    assert!(!panel.has_seen::<AssistantsAssigned>());
    assert!(!panel.has_seen::<AssistantFigures>());
    assert!(!panel.has_seen::<EnrolmentState>());

    server.shutdown().await;
}

#[tokio::test]
async fn a_member_signs_in_and_may_not_approve_devices() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;

    let member = admin
        .invite_person("member@example.org", Role::Member)
        .await;

    // A code is sent to a known address only, and the answer is the same for both.
    let mut device = TestClient::connect(&server).await;
    device.hello(None).await;
    let before = sink.messages().len();
    let _: CodeSent = device
        .ask(&SignInEmail {
            email: "stranger@example.org".to_string(),
        })
        .await;
    assert_eq!(sink.messages().len(), before);

    let granted = device.sign_in_personal(&sink, "member@example.org").await;
    assert_eq!(granted.person, Some(member.clone()));
    assert_eq!(granted.role, Some(Role::Member));
    assert!(!device.has_seen::<SetupNeeded>());

    // The member's next session is welcomed with the member role.
    let mut again = TestClient::connect(&server).await;
    let welcome: Welcome = again.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.person, Some(member));
    assert_eq!(welcome.role, Some(Role::Member));

    let id = device
        .send(&ApproveDevice {
            device: heem_protocol::ids::DeviceId("anything".to_string()),
        })
        .await;
    let (denied, envelope) = device.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));
    assert!(!denied.reason.is_empty());

    // An admin lists the people, oldest first; a member may not.
    let listed: PeopleListed = admin.ask(&ListPeople {}).await;
    let emails: Vec<_> = listed.people.iter().map(|p| p.email.as_str()).collect();
    assert_eq!(emails, ["admin@example.org", "member@example.org"]);
    assert_eq!(listed.people[0].role, Role::Admin);
    let id = device.send(&ListPeople {}).await;
    let (_, envelope) = device.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));

    server.shutdown().await;
}

#[tokio::test]
async fn wrong_codes_get_the_same_answers_for_known_and_unknown_addresses() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    admin
        .invite_person("member@example.org", Role::Member)
        .await;

    for address in ["stranger@example.org", "member@example.org"] {
        let mut device = TestClient::connect(&server).await;
        device.hello(None).await;
        let _: CodeSent = device
            .ask(&SignInEmail {
                email: address.to_string(),
            })
            .await;
        for _ in 0..4 {
            device
                .send(&SignInCode {
                    email: address.to_string(),
                    code: "xxxxxx".to_string(),
                })
                .await;
            let (refused, _) = device.expect::<Refused>().await;
            assert_eq!(refused.reason, RefusedReason::Wrong);
        }
        device
            .send(&SignInCode {
                email: address.to_string(),
                code: "xxxxxx".to_string(),
            })
            .await;
        let (refused, _) = device.expect::<Refused>().await;
        assert_eq!(refused.reason, RefusedReason::TooManyTries);
    }

    server.shutdown().await;
}

fn push_of(kinds: &[(&str, &str)]) -> Push {
    Push {
        changes: kinds
            .iter()
            .map(|(change, kind)| Change {
                change: ChangeId(change.to_string()),
                log: LogId::Household,
                record_key: None,
                based_on: None,
                creates_record: false,
                kind: kind.to_string(),
                data: json!({}),
            })
            .collect(),
    }
}

#[tokio::test]
async fn a_member_may_not_push_admin_areas_or_list_waiting_devices() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    admin
        .invite_person("member@example.org", Role::Member)
        .await;
    let mut member = TestClient::connect(&server).await;
    member.hello(None).await;
    member.sign_in_personal(&sink, "member@example.org").await;

    // Only the change the member may not make is refused, without the value that
    // stands. The others of the push are stored, also the one after it.
    let result: PushResult = member
        .ask(&push_of(&[
            ("c1", "lists.item_added"),
            ("c2", "role.changed"),
            ("c3", "lists.item_added"),
        ]))
        .await;
    // Seq 1 of the household log is the Shopping list, made at first start.
    let accepted: Vec<_> = result
        .accepted
        .iter()
        .map(|accepted| (accepted.change.0.as_str(), accepted.seq))
        .collect();
    assert_eq!(accepted, [("c1", Seq(2)), ("c3", Seq(3))]);
    assert_eq!(result.refused.len(), 1);
    let refused = &result.refused[0];
    assert_eq!(refused.change, ChangeId("c2".to_string()));
    assert_eq!(refused.reason.as_deref(), Some(NOT_ALLOWED));
    assert!(refused.current.is_null());
    assert_eq!(refused.version, Version(0));

    let id = member.send(&ListWaitingDevices {}).await;
    let (_, envelope) = member.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));

    server.shutdown().await;
}

#[tokio::test]
async fn a_members_device_that_revokes_itself_is_told_and_closed() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    admin
        .invite_person("member@example.org", Role::Member)
        .await;
    let mut member = TestClient::connect(&server).await;
    member.hello(None).await;
    let granted = member.sign_in_personal(&sink, "member@example.org").await;

    let _: DeviceDone = member
        .ask(&RevokeDevice {
            device: granted.device.clone(),
        })
        .await;
    member.expect_closed().await;

    let mut back = TestClient::connect(&server).await;
    let welcome = back.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.device, None);

    server.shutdown().await;
}

#[tokio::test]
async fn a_waiting_device_that_is_revoked_is_told_and_closed() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;

    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let register = Register {
        kind: DeviceKind::Household,
        form: DeviceForm::Desktop,
        name: "Tablet".to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token: None,
    };
    let register_id = tablet.send(&register).await;
    let (_, _) = tablet.expect::<WaitingForApproval>().await;
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let _: DeviceDone = admin
        .ask(&RevokeDevice {
            device: waiting.devices[0].device.clone(),
        })
        .await;
    let (refused, envelope) = tablet.expect::<Refused>().await;
    assert_eq!(refused.reason, RefusedReason::NotApproved);
    assert_eq!(envelope.re, Some(register_id));
    tablet.expect_closed().await;

    server.shutdown().await;
}

#[tokio::test]
async fn a_device_approved_while_away_is_granted_when_it_returns_with_its_token() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let register = |waiting_token: Option<String>| Register {
        kind: DeviceKind::Household,
        form: DeviceForm::Desktop,
        name: "Tablet".to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token,
    };

    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let waiting: WaitingForApproval = tablet.ask(&register(None)).await;
    drop(tablet);
    // Let the server see the connection go.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    assert_eq!(listed.devices.len(), 1);
    let device = listed.devices[0].device.clone();
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: device.clone(),
        })
        .await;

    // A wrong token is a new request, never someone else's.
    let mut stranger = TestClient::connect(&server).await;
    stranger.hello(None).await;
    let _: WaitingForApproval = stranger.ask(&register(Some("wrong".to_string()))).await;

    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let granted: Granted = tablet
        .ask(&register(Some(waiting.waiting_token.clone())))
        .await;
    assert_eq!(granted.device, device);

    server.shutdown().await;
}

#[tokio::test]
async fn an_approved_web_app_is_listed_as_one_also_while_it_is_away() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    finish_set_up(&mut admin).await;
    let register = |waiting_token: Option<String>| Register {
        kind: DeviceKind::Household,
        form: DeviceForm::Desktop,
        name: "Hall screen".to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token,
    };

    // Only its hello says that it is the web app: that is enough, and stored so.
    let mut screen = TestClient::connect(&server).await;
    web_app_hello(&mut screen, None).await;
    let waiting: WaitingForApproval = screen.ask(&register(None)).await;
    drop(screen);
    // Let the server see the connection go.
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    assert_eq!(listed.devices[0].form, DeviceForm::WebApp);
    let device = listed.devices[0].device.clone();
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: device.clone(),
        })
        .await;
    let form_in = |listed: DevicesListed| {
        listed
            .devices
            .into_iter()
            .find(|listed| listed.device == device)
            .and_then(|listed| listed.form)
    };
    let away: DevicesListed = admin.ask(&ListDevices {}).await;
    assert_eq!(form_in(away), Some(DeviceForm::WebApp));

    let mut screen = TestClient::connect(&server).await;
    screen.hello(None).await;
    let _: Granted = screen
        .ask(&register(Some(waiting.waiting_token.clone())))
        .await;
    let back: DevicesListed = admin.ask(&ListDevices {}).await;
    assert_eq!(form_in(back), Some(DeviceForm::WebApp));
    // It gets the glance bars on this connection, not only after a reload.
    let stored = server.state.identity.device_record(&device);
    assert!(stored.unwrap().unwrap().capabilities.idle_screen);
    let (_, bars_go_to) = server.state.connections.idle_screen_connections().remove(0);
    assert_eq!(bars_go_to, device);

    server.shutdown().await;
}

/// Say hello as the web app.
async fn web_app_hello(client: &mut TestClient, credential: Option<&Credential>) -> Welcome {
    client
        .ask(&Hello {
            version: PROTOCOL_VERSION,
            app_version: "test".to_string(),
            credential: credential.cloned(),
            capabilities: Capabilities {
                web_app: true,
                ..Capabilities::default()
            },
            time_zone: None,
        })
        .await
}

/// Finish the first set-up: choose the household's address and make its assistant.
async fn finish_set_up(admin: &mut TestClient) {
    let _: SetupSaved = admin
        .ask(&SetupHousehold {
            household_name: "Casa Test".to_string(),
            interface_language: "en".to_string(),
            time_zone: None,
            household_address: "casa.invalid".to_string(),
            household_address_confirmed: true,
        })
        .await;
    let _: SetupSaved = admin
        .ask(&SetupAiProvider {
            assistant_name: "Heem".to_string(),
            language: "en".to_string(),
            provider_name: "openrouter".to_string(),
            model_name: String::new(),
            api_key: "sk-test-key".to_string(),
            household_address: "casa.invalid".to_string(),
        })
        .await;
}

#[tokio::test]
async fn only_a_household_web_app_is_given_an_idle_screen_it_did_not_state() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, first) = first_admin(&server, &sink).await;
    finish_set_up(&mut admin).await;
    let actor = server
        .state
        .identity
        .actor(&first.device, first.person.as_ref())
        .unwrap();
    let set_alarm = async |minute_of_day| {
        let alarm = NewTimer {
            kind: TimerKind::Alarm,
            label: format!("wake {minute_of_day}"),
            duration_ms: None,
            minute_of_day: Some(minute_of_day),
            due_date: None,
            repeat_days: Vec::new(),
            ring_on: None,
        };
        server.state.timers.set(&actor, alarm).await.unwrap();
    };
    set_alarm(420).await;
    // What a browser page says: nothing about being on the wall.
    let page = CapabilitiesChanged {
        capabilities: Capabilities {
            screen: true,
            web_app: true,
            ..Capabilities::default()
        },
    };

    let mut screen = TestClient::connect(&server).await;
    web_app_hello(&mut screen, None).await;
    let _: WaitingForApproval = screen
        .ask(&Register {
            kind: DeviceKind::Household,
            form: DeviceForm::WebApp,
            name: "Hall screen".to_string(),
            room: None,
            capabilities: page.capabilities.clone(),
            waiting_token: None,
        })
        .await;
    screen.send(&page).await;
    settle(&mut screen).await;
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: waiting.devices[0].device.clone(),
        })
        .await;
    let (granted, _) = screen.expect::<Granted>().await;
    let stored = server.state.identity.device_record(&granted.device);
    assert!(stored.unwrap().unwrap().capabilities.idle_screen);
    screen.expect::<GlanceBarsChanged>().await;
    drop(screen);

    // After a reload, and after the page says its capabilities again.
    let mut screen = TestClient::connect(&server).await;
    web_app_hello(&mut screen, Some(&granted.credential)).await;
    screen.expect::<GlanceBarsChanged>().await;
    screen.send(&page).await;
    settle(&mut screen).await;
    set_alarm(430).await;
    screen.expect::<GlanceBarsChanged>().await;
    let stored = server.state.identity.device_record(&granted.device);
    let stored = stored.unwrap().unwrap().capabilities;
    assert!(stored.always_on && stored.idle_screen);

    // A personal web app is taken at its word.
    let mut personal = TestClient::connect(&server).await;
    web_app_hello(&mut personal, None).await;
    let own = personal
        .sign_in_personal_as(
            &sink,
            "admin@example.org",
            DeviceForm::WebApp,
            page.capabilities.clone(),
        )
        .await;
    drop(personal);
    let mut personal = TestClient::connect(&server).await;
    let welcome = web_app_hello(&mut personal, Some(&own.credential)).await;
    assert_eq!(welcome.device.as_ref(), Some(&own.device));
    let stored = server.state.identity.device_record(&own.device);
    assert!(!stored.unwrap().unwrap().capabilities.idle_screen);
    personal.send(&page).await;
    let _ = tokio::time::timeout(Duration::from_millis(1500), personal.next_envelope()).await;
    settle(&mut personal).await;
    assert!(!personal.has_seen::<GlanceBarsChanged>());
    let stored = server.state.identity.device_record(&own.device);
    let stored = stored.unwrap().unwrap().capabilities;
    assert!(!stored.always_on && !stored.idle_screen);

    server.shutdown().await;
}

#[tokio::test]
async fn no_web_app_is_signed_in_until_the_first_set_up_is_finished() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let register = |kind: DeviceKind| Register {
        kind,
        form: DeviceForm::WebApp,
        name: "Browser".to_string(),
        room: None,
        capabilities: Capabilities {
            web_app: true,
            ..Capabilities::default()
        },
        waiting_token: None,
    };

    // Told that the set-up is needed, also with an admin there.
    let mut screen = TestClient::connect(&server).await;
    web_app_hello(&mut screen, None).await;
    let (needed, _) = screen.expect::<SetupNeeded>().await;
    assert!(!needed.mail_account_set);
    assert_eq!(needed.suggested_household_address, None);
    let refused: Refused = screen.ask(&register(DeviceKind::Household)).await;
    assert_eq!(refused.reason, RefusedReason::SetupNotFinished);
    // What it can do says it too, whatever form it names.
    let as_desktop = Register {
        form: DeviceForm::Desktop,
        ..register(DeviceKind::Household)
    };
    let refused: Refused = screen.ask(&as_desktop).await;
    assert_eq!(refused.reason, RefusedReason::SetupNotFinished);
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    assert!(waiting.devices.is_empty());

    let mut phone = TestClient::connect(&server).await;
    web_app_hello(&mut phone, None).await;
    let _: CodeSent = phone
        .ask(&SignInEmail {
            email: "admin@example.org".to_string(),
        })
        .await;
    for _ in 0..100 {
        if sink.messages().len() > 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let _: SignInAccepted = phone
        .ask(&SignInCode {
            email: "admin@example.org".to_string(),
            code: code_sent_to(&sink, "admin@example.org"),
        })
        .await;
    let refused: Refused = phone.ask(&register(DeviceKind::Personal)).await;
    assert_eq!(refused.reason, RefusedReason::SetupNotFinished);

    finish_set_up(&mut admin).await;
    // The code that was accepted before still signs this connection in.
    let _: Granted = phone.ask(&register(DeviceKind::Personal)).await;
    let mut late = TestClient::connect(&server).await;
    web_app_hello(&mut late, None).await;
    settle(&mut late).await;
    assert!(!late.has_seen::<SetupNeeded>());

    server.shutdown().await;
}

#[tokio::test]
async fn a_web_app_that_signs_in_again_ends_its_older_connection() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    finish_set_up(&mut admin).await;
    let register = |waiting_token: Option<String>| Register {
        kind: DeviceKind::Household,
        form: DeviceForm::WebApp,
        name: "Hall screen".to_string(),
        room: None,
        capabilities: Capabilities {
            web_app: true,
            ..Capabilities::default()
        },
        waiting_token,
    };

    // The waiting request moves to the newer tab.
    let mut first = TestClient::connect(&server).await;
    web_app_hello(&mut first, None).await;
    let waiting: WaitingForApproval = first.ask(&register(None)).await;
    let mut second = TestClient::connect(&server).await;
    web_app_hello(&mut second, None).await;
    // It says another form now. The one it asked with holds, or the server would rely on
    // timers that a desktop app keeps.
    let _: WaitingForApproval = second
        .ask(&Register {
            form: DeviceForm::Desktop,
            capabilities: Capabilities::default(),
            ..register(Some(waiting.waiting_token.clone()))
        })
        .await;
    first.expect_closed().await;

    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let device = listed.devices[0].device.clone();
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: device.clone(),
        })
        .await;
    let (granted, _) = second.expect::<Granted>().await;
    assert_eq!(
        server.state.identity.device_form(&device).unwrap(),
        Some(DeviceForm::WebApp)
    );

    // So does the signed-in device, which stays connected. What is stored says that it
    // is a web app, not the hello.
    let mut third = TestClient::connect(&server).await;
    let welcome = third.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.device, Some(device.clone()));
    second.expect_closed().await;
    settle(&mut third).await;
    assert!(
        server
            .state
            .connections
            .connected_devices()
            .contains(&device)
    );

    server.shutdown().await;
}

#[tokio::test]
async fn a_newer_tab_gives_up_when_the_older_one_does_not_end_in_time() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    finish_set_up(&mut admin).await;
    let mut older = TestClient::connect(&server).await;
    older.hello(None).await;
    let granted = older
        .sign_in_personal_as(
            &sink,
            "admin@example.org",
            DeviceForm::WebApp,
            Capabilities::default(),
        )
        .await;
    let hello = Hello {
        version: PROTOCOL_VERSION,
        app_version: "test".to_string(),
        credential: Some(granted.credential.clone()),
        capabilities: Capabilities::default(),
        time_zone: None,
    };
    let pause = std::time::Duration::from_millis(200);

    // The older tab's handler waits for the write lock, so that tab cannot end.
    let held = server.state.write_lock.clone().lock_owned().await;
    older.send(&ListWaitingDevices {}).await;
    tokio::time::sleep(pause).await;
    let mut second = TestClient::connect(&server).await;
    second.send(&hello).await;
    tokio::time::sleep(pause).await;
    let started = std::time::Instant::now();
    let mut third = TestClient::connect(&server).await;
    third.send(&hello).await;
    // The second is replaced while it waits and stops at once, the third at its deadline.
    second.expect_closed().await;
    assert!(started.elapsed() < std::time::Duration::from_secs(4));
    third.expect_closed().await;
    assert!(!second.has_seen::<Welcome>() && !third.has_seen::<Welcome>());

    // The older one ends once its handler is done, and the next try gets in.
    drop(held);
    older.expect_closed().await;
    let mut next = TestClient::connect(&server).await;
    let welcome = next.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.device, Some(granted.device));

    server.shutdown().await;
}

#[tokio::test]
async fn a_tab_that_stopped_waiting_is_not_ended_by_one_that_takes_its_request() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    finish_set_up(&mut admin).await;
    let register = |waiting_token: Option<String>| Register {
        kind: DeviceKind::Household,
        form: DeviceForm::WebApp,
        name: "Hall screen".to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token,
    };

    let mut first = TestClient::connect(&server).await;
    web_app_hello(&mut first, None).await;
    let waiting: WaitingForApproval = first.ask(&register(None)).await;
    // The person goes back and signs in by email: this tab waits for nothing.
    let _: CodeSent = first
        .ask(&SignInEmail {
            email: "somebody@example.org".to_string(),
        })
        .await;
    let mut second = TestClient::connect(&server).await;
    web_app_hello(&mut second, None).await;
    let _: WaitingForApproval = second.ask(&register(Some(waiting.waiting_token))).await;
    settle(&mut first).await;

    server.shutdown().await;
}

#[tokio::test]
async fn a_grant_for_a_request_no_longer_waited_for_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let created: DeviceInviteCreated = admin
        .ask(&CreateDeviceInvite {
            max_devices: None,
            valid_until: None,
        })
        .await;
    let register = |waiting_token: Option<String>| Register {
        kind: DeviceKind::Household,
        form: DeviceForm::Tablet,
        name: "Tablet".to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token,
    };
    let pause = std::time::Duration::from_millis(200);
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let _: SignInAccepted = tablet.ask(&SignInInvite { code: created.code }).await;
    let waiting: WaitingForApproval = tablet.ask(&register(None)).await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let device = listed.devices[0].device.clone();

    // The approval is first in line for the write lock, then the tablet announcing
    // itself again without its token: the grant reaches it when it waits no more.
    let held = server.state.write_lock.clone().lock_owned().await;
    admin
        .send(&ApproveDevice {
            device: device.clone(),
        })
        .await;
    tokio::time::sleep(pause).await;
    tablet.send(&register(None)).await;
    tokio::time::sleep(pause).await;
    drop(held);
    let _ = admin.expect::<DeviceDone>().await;
    let _ = tablet.expect::<WaitingForApproval>().await;
    tokio::time::sleep(pause).await;
    settle(&mut tablet).await;
    assert!(!tablet.has_seen::<Granted>());

    // The approval stands: the invite stays used, and the old token still gets it.
    let invites: DeviceInvitesListed = admin.ask(&ListDeviceInvites {}).await;
    assert_eq!(invites.invites[0].devices_added, 1);
    let mut back = TestClient::connect(&server).await;
    back.hello(None).await;
    let granted: Granted = back.ask(&register(Some(waiting.waiting_token))).await;
    assert_eq!(granted.device, device);

    server.shutdown().await;
}

#[tokio::test]
async fn a_token_retry_replaced_while_it_waited_changes_no_credential() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    finish_set_up(&mut admin).await;
    let register = |waiting_token: Option<String>| Register {
        kind: DeviceKind::Household,
        form: DeviceForm::WebApp,
        name: "Hall screen".to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token,
    };
    let pause = std::time::Duration::from_millis(200);
    // Granted, and gone before it said hello: the request is still there.
    let mut tab = TestClient::connect(&server).await;
    web_app_hello(&mut tab, None).await;
    let waiting: WaitingForApproval = tab.ask(&register(None)).await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let device = listed.devices[0].device.clone();
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: device.clone(),
        })
        .await;
    let (granted, _) = tab.expect::<Granted>().await;
    drop(tab);
    tokio::time::sleep(pause).await;

    // A retry with the token waits for the write lock, and a newer tab has the
    // credential meanwhile.
    let mut older = TestClient::connect(&server).await;
    web_app_hello(&mut older, None).await;
    let held = server.state.write_lock.clone().lock_owned().await;
    older.send(&register(Some(waiting.waiting_token))).await;
    tokio::time::sleep(pause).await;
    let mut newer = TestClient::connect(&server).await;
    newer
        .send(&Hello {
            version: PROTOCOL_VERSION,
            app_version: "test".to_string(),
            credential: Some(granted.credential),
            capabilities: Capabilities::default(),
            time_zone: None,
        })
        .await;
    tokio::time::sleep(pause).await;
    drop(held);
    older.expect_closed().await;
    assert!(!older.has_seen::<Granted>());
    let (welcome, _) = newer.expect::<Welcome>().await;
    assert_eq!(welcome.device, Some(device));

    server.shutdown().await;
}

#[tokio::test]
async fn a_grant_that_is_lost_is_given_again_until_the_device_says_hello_with_it() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let created: DeviceInviteCreated = admin
        .ask(&CreateDeviceInvite {
            max_devices: None,
            valid_until: None,
        })
        .await;
    let register = |waiting_token: Option<String>| Register {
        kind: DeviceKind::Household,
        form: DeviceForm::Tablet,
        name: "Tablet".to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token,
    };
    // A tablet with the invite is approved, and its connection goes before it says
    // hello with what it got.
    let granted_and_cut = async |admin: &mut TestClient| {
        let mut tablet = TestClient::connect(&server).await;
        tablet.hello(None).await;
        let _: SignInAccepted = tablet
            .ask(&SignInInvite {
                code: created.code.clone(),
            })
            .await;
        let waiting: WaitingForApproval = tablet.ask(&register(None)).await;
        let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
        let _: DeviceDone = admin
            .ask(&ApproveDevice {
                device: listed.devices[0].device.clone(),
            })
            .await;
        let (granted, _) = tablet.expect::<Granted>().await;
        (waiting.waiting_token, granted)
    };

    let (token, lost) = granted_and_cut(&mut admin).await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    assert!(listed.devices.is_empty());
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let again: Granted = tablet.ask(&register(Some(token.clone()))).await;
    assert_eq!(again.device, lost.device);
    assert_ne!(again.credential, lost.credential);
    let invites: DeviceInvitesListed = admin.ask(&ListDeviceInvites {}).await;
    assert_eq!(invites.invites[0].devices_added, 1);

    // Once it said hello with its credential, the token is no request any more.
    let mut tablet = TestClient::connect(&server).await;
    let welcome = tablet.hello(Some(&again.credential)).await;
    assert_eq!(welcome.device, Some(again.device));
    let mut stranger = TestClient::connect(&server).await;
    stranger.hello(None).await;
    let _: WaitingForApproval = stranger.ask(&register(Some(token))).await;
    drop(stranger);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let _: DeviceDone = admin
        .ask(&RevokeDevice {
            device: listed.devices[0].device.clone(),
        })
        .await;

    // A removed device's request goes with it.
    let (token, granted) = granted_and_cut(&mut admin).await;
    let _: DeviceDone = admin
        .ask(&RevokeDevice {
            device: granted.device.clone(),
        })
        .await;
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let _: WaitingForApproval = tablet.ask(&register(Some(token))).await;

    server.shutdown().await;
}

/// A household tablet announcing itself.
fn tablet_register(waiting_token: Option<String>) -> Register {
    Register {
        kind: DeviceKind::Household,
        form: DeviceForm::Tablet,
        name: "Tablet".to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token,
    }
}

#[tokio::test]
async fn a_device_rejected_while_it_was_away_is_told_once_when_it_is_back() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let waiting: WaitingForApproval = tablet.ask(&tablet_register(None)).await;
    drop(tablet);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let device = listed.devices[0].device.clone();
    let _: DeviceDone = admin
        .ask(&RevokeDevice {
            device: device.clone(),
        })
        .await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    assert!(listed.devices.is_empty());
    let _: PermissionDenied = admin.ask(&ApproveDevice { device }).await;

    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let announce = tablet_register(Some(waiting.waiting_token.clone()));
    let refused: Refused = tablet.ask(&announce).await;
    assert_eq!(refused.reason, RefusedReason::NotApproved);
    tablet.expect_closed().await;
    // The request went with that answer: the token is one the server does not know.
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let _: WaitingForApproval = tablet.ask(&announce).await;

    server.shutdown().await;
}

#[tokio::test]
async fn a_request_that_is_taken_back_goes_also_after_an_approval() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let withdraw = |waiting_token: &str| Withdraw {
        waiting_token: waiting_token.to_string(),
    };

    // While it waits.
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let waiting: WaitingForApproval = tablet.ask(&tablet_register(None)).await;
    let _: Withdrawn = tablet.ask(&withdraw(&waiting.waiting_token)).await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    assert!(listed.devices.is_empty());
    let _: Withdrawn = tablet.ask(&withdraw("not a token")).await;

    // After an approval that the device never heard of: its device goes too.
    let created: DeviceInviteCreated = admin
        .ask(&CreateDeviceInvite {
            max_devices: None,
            valid_until: None,
        })
        .await;
    let _: SignInAccepted = tablet.ask(&SignInInvite { code: created.code }).await;
    let waiting: WaitingForApproval = tablet.ask(&tablet_register(None)).await;
    let listed: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: listed.devices[0].device.clone(),
        })
        .await;
    let (granted, _) = tablet.expect::<Granted>().await;
    drop(tablet);
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let _: Withdrawn = tablet.ask(&withdraw(&waiting.waiting_token)).await;
    let invites: DeviceInvitesListed = admin.ask(&ListDeviceInvites {}).await;
    assert_eq!(invites.invites[0].devices_added, 0);
    let mut removed = TestClient::connect(&server).await;
    let welcome = removed.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.device, None);

    server.shutdown().await;
}

#[tokio::test]
async fn a_household_device_waits_for_approval_and_can_be_revoked() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;

    // The household log holds an event.
    let result: PushResult = admin.ask(&household_change("first")).await;
    assert_eq!(result.accepted.len(), 1);

    let mut kitchen = TestClient::connect(&server).await;
    kitchen.hello(None).await;
    let _: WaitingForApproval = kitchen
        .ask(&Register {
            kind: DeviceKind::Household,
            form: DeviceForm::Desktop,
            name: "Kitchen tablet".to_string(),
            room: Some("Kitchen".to_string()),
            capabilities: Capabilities::default(),
            waiting_token: None,
        })
        .await;
    // While it waits it gets no household data.
    kitchen.send(&Follow { from: vec![] }).await;
    settle(&mut kitchen).await;
    assert!(!kitchen.has_seen::<Events>());

    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    assert_eq!(waiting.devices.len(), 1);
    assert_eq!(waiting.devices[0].name, "Kitchen tablet");
    assert_eq!(waiting.devices[0].room.as_deref(), Some("Kitchen"));
    let device = waiting.devices[0].device.clone();
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: device.clone(),
        })
        .await;

    let (granted, _) = kitchen.expect::<Granted>().await;
    assert_eq!(granted.device, device);
    assert_eq!(granted.person, None);
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    assert!(waiting.devices.is_empty());
    drop(kitchen);

    // It comes back with its credential and now gets the household event.
    let mut kitchen = TestClient::connect(&server).await;
    let welcome = kitchen.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.device, Some(device.clone()));
    assert_eq!(welcome.person, None);
    kitchen.send(&Follow { from: vec![] }).await;
    let (events, _) = kitchen.expect::<Events>().await;
    assert_eq!(events.log, LogId::Household);
    // The first event is the Shopping list, made at first start.
    assert_eq!(events.events.len(), 2);
    assert_eq!(events.events[0].kind, "list.created");
    assert_eq!(events.events[1].kind, "note.added");

    // A later change reaches it at once.
    let _: PushResult = admin.ask(&household_change("second")).await;
    let (events, _) = kitchen.expect::<Events>().await;
    assert_eq!(events.events.len(), 1);
    assert_eq!(events.events[0].data, json!({ "text": "second" }));

    // Revoking closes its connection and cancels its credential.
    let _: DeviceDone = admin
        .ask(&RevokeDevice {
            device: device.clone(),
        })
        .await;
    kitchen.expect_closed().await;
    let mut back = TestClient::connect(&server).await;
    let welcome = back.hello(Some(&granted.credential)).await;
    assert_eq!(welcome.device, None);
    back.send(&Follow { from: vec![] }).await;
    settle(&mut back).await;
    assert!(!back.has_seen::<Events>());

    server.shutdown().await;
}
