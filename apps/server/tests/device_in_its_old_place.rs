//! A device that is set up again takes its old place, a browser stays the same admin panel,
//! a sign-out keeps the device, and what is open without a sign-in, over the `/connection`
//! WebSocket.

mod common;

use std::collections::BTreeSet;

use common::client::{TestClient, asks_to_join, household_device};
use common::{SmtpSink, start_server};
use heem_core::settings::SettingOwner;
use heem_core::timers::{NewTimer, TimerKind, Timers};
use heem_protocol::admin::{DevicesListed, ListDevices};
use heem_protocol::devices::{
    DeviceDone, ListNotSignedIn, ListWaitingDevices, NotSignedIn, RevokeDevice,
};
use heem_protocol::ids::DeviceId;
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::{Capabilities, CapabilitiesChanged, Hello, PROTOCOL_VERSION, Welcome};
use heem_protocol::signin::{
    AskToJoin, DeviceForm, DeviceKind, ExistingDevices, Granted, JoinApproved, ListExistingDevices,
    Refused, RefusedReason, Register, WaitingForApproval, Withdraw, Withdrawn,
};
use heem_server::RunningServer;
use heem_server::assistants::{AssistantDevices, NewAssistant};
use heem_server::identity::NewDevice;
use serde_json::json;

const ADMIN: &str = "admin@example.org";
const MEMBER: &str = "member@example.org";

/// The first admin of a new server, on a desktop.
async fn first_admin(server: &RunningServer, sink: &SmtpSink) -> (TestClient, Granted) {
    let mut admin = new_client(server).await;
    admin.set_mail_account(sink).await;
    let granted = admin.sign_in_personal(sink, ADMIN).await;
    (admin, granted)
}

/// Connected and not signed in.
async fn new_client(server: &RunningServer) -> TestClient {
    let mut client = TestClient::connect(server).await;
    client.hello(None).await;
    client
}

fn personal_device(form: DeviceForm, name: &str) -> Register {
    Register {
        kind: DeviceKind::Personal,
        ..household_device(form, name)
    }
}

/// Registering in the place of a device.
fn in_place_of(device: &DeviceId, register: Register) -> Register {
    Register {
        existing_device: Some(device.clone()),
        ..register
    }
}

/// The same, once the person said that it may be done while that device is online.
fn confirmed(register: Register) -> Register {
    Register {
        confirms_online_device: true,
        ..register
    }
}

/// The device that a credential signs in now.
async fn device_of(server: &RunningServer, granted: &Granted) -> Option<DeviceId> {
    let mut client = TestClient::connect(server).await;
    client.hello(Some(&granted.credential)).await.device
}

async fn expect_not_available(client: &mut TestClient, register: &Register) {
    let refused: Refused = client.ask(register).await;
    assert_eq!(refused.reason, RefusedReason::DeviceNotAvailable);
}

#[tokio::test]
async fn a_personal_device_that_is_set_up_again_is_the_same_device() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    admin.invite_person(MEMBER, Role::Member).await;

    let mut old = new_client(&server).await;
    old.confirm_email(&sink, MEMBER).await;
    let phone = Register {
        room: Some("Study".to_string()),
        ..personal_device(DeviceForm::Phone, "Phone")
    };
    let first: Granted = old.ask(&phone).await;
    // What is stored for the device.
    server
        .state
        .settings
        .values()
        .put_value(
            &SettingOwner::Device(first.device.clone()),
            "other_sounds",
            &json!(false),
        )
        .unwrap();
    let actor = server
        .state
        .identity
        .actor(&first.device, first.person.as_ref())
        .unwrap();
    let alarm = NewTimer {
        kind: TimerKind::Alarm,
        label: "wake".to_string(),
        duration_ms: None,
        minute_of_day: Some(420),
        due_date: None,
        repeat_days: Vec::new(),
        ring_on: None,
    };
    server.state.timers.set(&actor, alarm).await.unwrap();
    let assistant = NewAssistant {
        devices: AssistantDevices::Named(BTreeSet::from([first.device.clone()])),
        ..NewAssistant::default_household("Jeff", "scripted", "test-model")
    };
    server.state.assistants.create(assistant).unwrap();

    // Nothing is listed before the sign-in, and then only their own devices.
    let mut new = new_client(&server).await;
    let _: PermissionDenied = new.ask(&ListExistingDevices::default()).await;
    new.confirm_email(&sink, MEMBER).await;
    let existing: ExistingDevices = new.ask(&ListExistingDevices::default()).await;
    assert_eq!(existing.devices.len(), 1, "{existing:?}");
    let listed = &existing.devices[0];
    assert_eq!(listed.device, first.device);
    assert_eq!(listed.device_name, "Phone");
    assert_eq!(listed.room_name.as_deref(), Some("Study"));
    assert_eq!(listed.form, Some(DeviceForm::Phone));
    assert!(listed.connected);

    let again = in_place_of(
        &first.device,
        personal_device(DeviceForm::Tablet, "Tablet now"),
    );
    // It is online: the person is asked first, and until then nothing changes.
    let refused: Refused = new.ask(&again).await;
    assert_eq!(refused.reason, RefusedReason::DeviceIsOnline);
    let _: DevicesListed = old.ask(&ListDevices {}).await;
    let untouched = server.state.identity.device_record(&first.device);
    assert_eq!(untouched.unwrap().unwrap().name, "Phone");

    let second: Granted = new.ask(&confirmed(again)).await;
    assert_eq!(second.device, first.device);
    assert_eq!(second.person, first.person);
    // The old installation is signed out, and the new one goes on.
    old.expect_closed().await;
    assert_eq!(device_of(&server, &first).await, None);
    assert_eq!(
        device_of(&server, &second).await,
        Some(first.device.clone())
    );
    let _: DevicesListed = new.ask(&ListDevices {}).await;

    let identity = &server.state.identity;
    let record = identity.device_record(&first.device).unwrap().unwrap();
    assert_eq!(record.name, "Tablet now");
    assert_eq!(record.room_name, None);
    assert_eq!(
        identity.device_form(&first.device).unwrap(),
        Some(DeviceForm::Tablet)
    );
    let kept = server
        .state
        .settings
        .values()
        .value(&SettingOwner::Device(first.device.clone()), "other_sounds")
        .unwrap();
    assert_eq!(kept, Some(json!(false)));
    let alarms = server.state.timers.list(&actor).await.unwrap();
    assert_eq!(alarms.len(), 1);
    assert_eq!(alarms[0].rings_on(), &first.device);
    let assistants = server.state.assistants.assigned_to(&first.device).unwrap();
    assert_eq!(assistants.len(), 1);

    server.shutdown().await;
}

#[tokio::test]
async fn an_old_credential_changes_nothing_of_the_device_once_it_is_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut old, granted) = first_admin(&server, &sink).await;
    let with_screen = Capabilities {
        screen: true,
        ..Capabilities::default()
    };

    // The old installation speaks up, and connects again, while another one takes its
    // place under the write lock.
    let held = server.state.write_lock.clone().lock_owned().await;
    let changed = CapabilitiesChanged {
        capabilities: with_screen.clone(),
    };
    old.send(&changed).await;
    let mut reconnect = TestClient::connect(&server).await;
    reconnect
        .send(&Hello {
            version: PROTOCOL_VERSION,
            app_version: "test".to_string(),
            credential: Some(granted.credential.clone()),
            capabilities: with_screen,
            time_zone: None,
        })
        .await;
    let new = NewDevice {
        id: granted.device.clone(),
        kind: DeviceKind::Personal,
        person: granted.person.clone(),
        name: "New".to_string(),
        room: None,
        capabilities: Capabilities::default(),
    };
    let identity = &server.state.identity;
    let taken = identity.take_device_place(&new, DeviceForm::Desktop, None, false);
    assert!(taken.unwrap().is_ok());
    drop(held);

    let (welcome, _) = reconnect.expect::<Welcome>().await;
    assert_eq!(welcome.device, None);
    old.expect_closed().await;
    let record = identity.device_record(&granted.device).unwrap().unwrap();
    assert_eq!(record.capabilities, Capabilities::default());

    server.shutdown().await;
}

#[tokio::test]
async fn a_request_that_another_connection_took_over_is_not_removed_by_the_first() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let hall = household_device(DeviceForm::Tablet, "Hall");
    let mut first = new_client(&server).await;
    let waiting: WaitingForApproval = first.ask(&asks_to_join(&hall)).await;
    let mut second = new_client(&server).await;
    let resumed = Register {
        waiting_token: Some(waiting.waiting_token.clone()),
        ..hall.clone()
    };
    let _: WaitingForApproval = second.ask(&asks_to_join(&resumed)).await;

    // The first asks anew, without the token.
    let _: WaitingForApproval = first.ask(&asks_to_join(&hall)).await;
    admin.approve(waiting.match_number).await;
    let (approved, _) = second.expect::<JoinApproved>().await;
    assert_eq!(approved.waiting_token, waiting.waiting_token);

    server.shutdown().await;
}

#[tokio::test]
async fn a_place_that_cannot_be_taken_is_refused_and_the_person_chooses_again() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, of_admin) = first_admin(&server, &sink).await;
    admin.invite_person(MEMBER, Role::Member).await;
    let mut tablet = new_client(&server).await;
    let of_household = tablet
        .join_household(&mut admin, household_device(DeviceForm::Tablet, "Tablet"))
        .await;
    let mut phone = new_client(&server).await;
    phone.confirm_email(&sink, MEMBER).await;
    let existing: ExistingDevices = phone.ask(&ListExistingDevices::default()).await;
    assert!(existing.devices.is_empty(), "{existing:?}");
    let register = personal_device(DeviceForm::Phone, "Phone");
    for other in [&of_admin, &of_household] {
        let in_place = in_place_of(&other.device, register.clone());
        expect_not_available(&mut phone, &in_place).await;
        assert_eq!(device_of(&server, other).await, Some(other.device.clone()));
    }
    // The sign-in still counts.
    let _: Granted = phone.ask(&register).await;

    // Nor does a household device take a person's.
    let mut hall = new_client(&server).await;
    let register = household_device(DeviceForm::Tablet, "Hall");
    let token = hall.ask_and_get_approved(&mut admin, &register).await;
    let register = Register {
        waiting_token: Some(token),
        ..register
    };
    expect_not_available(&mut hall, &in_place_of(&of_admin.device, register.clone())).await;
    let _: Granted = hall.ask(&register).await;

    server.shutdown().await;
}

#[tokio::test]
async fn a_household_device_takes_a_place_again_until_its_hello_and_gives_it_back() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    let kitchen = household_device(DeviceForm::Tablet, "Kitchen");
    let mut old = new_client(&server).await;
    let first = old.join_household(&mut admin, kitchen.clone()).await;
    let mut hall = new_client(&server).await;
    let of_hall = hall
        .join_household(&mut admin, household_device(DeviceForm::Tablet, "Hall"))
        .await;

    // Nothing is listed while it waits.
    let mut new = new_client(&server).await;
    let waiting: WaitingForApproval = new.ask(&asks_to_join(&kitchen)).await;
    let _: PermissionDenied = new.ask(&ListExistingDevices::default()).await;
    admin.approve(waiting.match_number).await;
    new.expect::<JoinApproved>().await;
    let existing: ExistingDevices = new.ask(&ListExistingDevices::default()).await;
    let names: Vec<&str> = existing
        .devices
        .iter()
        .map(|device| device.device_name.as_str())
        .collect();
    assert_eq!(names, ["Hall", "Kitchen"]);

    let register = Register {
        waiting_token: Some(waiting.waiting_token.clone()),
        ..in_place_of(&first.device, kitchen)
    };
    // The approval still counts after the refusal.
    let refused: Refused = new.ask(&register).await;
    assert_eq!(refused.reason, RefusedReason::DeviceIsOnline);
    let register = confirmed(register);
    let second: Granted = new.ask(&register).await;
    assert_eq!(second.device, first.device);
    old.expect_closed().await;
    drop(new);

    // The answer was lost: with its token it is the same device again, and no other.
    let mut back = new_client(&server).await;
    let _: JoinApproved = back.ask(&asks_to_join(&register)).await;
    let existing: ExistingDevices = back.ask(&ListExistingDevices::default()).await;
    assert_eq!(existing.devices.len(), 1);
    expect_not_available(&mut back, &in_place_of(&of_hall.device, register.clone())).await;
    let third: Granted = back.ask(&register).await;
    assert_eq!(third.device, first.device);
    assert_eq!(server.state.identity.list_devices().unwrap().len(), 3);

    // Started over: the device stays, without a sign-in.
    let mut again = new_client(&server).await;
    let _: Withdrawn = again
        .ask(&Withdraw {
            waiting_token: waiting.waiting_token,
        })
        .await;
    back.expect_closed().await;
    assert_eq!(device_of(&server, &third).await, None);
    let record = server.state.identity.device_record(&first.device);
    assert!(!record.unwrap().unwrap().revoked);

    server.shutdown().await;
}

/// The admin panel that a person gets with this key, on a connection that stays open.
async fn admin_panel(
    server: &RunningServer,
    sink: &SmtpSink,
    email: &str,
    browser_key: &str,
) -> (TestClient, Granted) {
    let mut panel = new_client(server).await;
    panel.confirm_email(sink, email).await;
    let granted: Granted = panel
        .ask(&Register {
            browser_key: Some(browser_key.to_string()),
            ..personal_device(DeviceForm::AdminPanel, "Admin panel")
        })
        .await;
    (panel, granted)
}

#[tokio::test]
async fn a_browser_stays_the_same_admin_panel_for_the_same_person() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    admin.invite_person(MEMBER, Role::Member).await;
    let key = "k".repeat(32);

    let (mut tab, first) = admin_panel(&server, &sink, ADMIN, &key).await;
    let (_newer, second) = admin_panel(&server, &sink, ADMIN, &key).await;
    assert_eq!(second.device, first.device);
    assert_ne!(second.credential, first.credential);
    tab.expect_closed().await;
    assert_eq!(device_of(&server, &first).await, None);

    // Somebody else in that browser has a device of their own, and a short key is none.
    let (_, of_member) = admin_panel(&server, &sink, MEMBER, &key).await;
    assert_ne!(of_member.device, first.device);
    assert_eq!(
        device_of(&server, &second).await,
        Some(first.device.clone())
    );
    let (_, short) = admin_panel(&server, &sink, ADMIN, "short").await;
    let (_, short_again) = admin_panel(&server, &sink, ADMIN, "short").await;
    assert_ne!(short.device, short_again.device);

    // The key alone signs nobody in.
    let mut thief = new_client(&server).await;
    let refused: Refused = thief
        .ask(&Register {
            browser_key: Some(key.clone()),
            ..personal_device(DeviceForm::AdminPanel, "Admin panel")
        })
        .await;
    assert_eq!(refused.reason, RefusedReason::Wrong);

    // A removed panel does not come back.
    let _: DeviceDone = admin
        .ask(&RevokeDevice {
            device: first.device.clone(),
            keeps_device: false,
        })
        .await;
    let (_, fresh) = admin_panel(&server, &sink, ADMIN, &key).await;
    assert_ne!(fresh.device, first.device);

    server.shutdown().await;
}

/// The devices that are marked as the browser with this key.
async fn of_this_browser(client: &mut TestClient, browser_key: &str) -> Vec<DeviceId> {
    let list = ListExistingDevices {
        browser_key: Some(browser_key.to_string()),
    };
    let existing: ExistingDevices = client.ask(&list).await;
    existing
        .devices
        .into_iter()
        .filter(|device| device.is_this_browser)
        .map(|device| device.device)
        .collect()
}

#[tokio::test]
async fn a_web_app_finds_the_device_that_its_browser_was_and_the_person_chooses() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    server
        .state
        .assistants
        .create(NewAssistant::default_household(
            "Jeff",
            "scripted",
            "test-model",
        ))
        .unwrap();
    admin.invite_person(MEMBER, Role::Member).await;
    let key = "k".repeat(32);
    let in_browser = |register: Register| Register {
        browser_key: Some(key.clone()),
        ..register
    };
    let web_app = in_browser(personal_device(DeviceForm::WebApp, "iPad"));

    let mut tab = new_client(&server).await;
    tab.confirm_email(&sink, MEMBER).await;
    assert!(of_this_browser(&mut tab, &key).await.is_empty());
    let first: Granted = tab.ask(&web_app).await;
    // The admin panel in the same browser is a device of its own.
    let (_panel, panel) = admin_panel(&server, &sink, MEMBER, &key).await;
    assert_ne!(panel.device, first.device);

    let mut again = new_client(&server).await;
    again.confirm_email(&sink, MEMBER).await;
    let found = of_this_browser(&mut again, &key).await;
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.contains(&first.device) && found.contains(&panel.device));
    assert!(
        of_this_browser(&mut again, &"o".repeat(32))
            .await
            .is_empty()
    );
    assert!(of_this_browser(&mut again, "short").await.is_empty());
    let back: Granted = again
        .ask(&confirmed(in_place_of(&first.device, web_app.clone())))
        .await;
    assert_eq!(back.device, first.device);

    // "Create new device" makes one, and the browser is that one from then on.
    let mut other = new_client(&server).await;
    other.confirm_email(&sink, MEMBER).await;
    let second: Granted = other.ask(&web_app).await;
    assert_ne!(second.device, first.device);
    let mut last = new_client(&server).await;
    last.confirm_email(&sink, MEMBER).await;
    let found = of_this_browser(&mut last, &key).await;
    assert!(found.contains(&second.device) && !found.contains(&first.device));

    // The same browser as a household device: it sees no device of a person.
    let hall = in_browser(household_device(DeviceForm::WebApp, "Hall"));
    let mut page = new_client(&server).await;
    let token = page.ask_and_get_approved(&mut admin, &hall).await;
    assert!(of_this_browser(&mut page, &key).await.is_empty());
    let of_hall: Granted = page
        .ask(&Register {
            waiting_token: Some(token),
            ..hall.clone()
        })
        .await;
    let mut page = new_client(&server).await;
    page.ask_and_get_approved(&mut admin, &hall).await;
    assert_eq!(of_this_browser(&mut page, &key).await, [of_hall.device]);

    server.shutdown().await;
}

#[tokio::test]
async fn an_admin_panel_becomes_the_new_device_and_its_browser_gets_another() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    admin.invite_person(MEMBER, Role::Member).await;
    let key = "k".repeat(32);
    let (mut tab, panel) = admin_panel(&server, &sink, MEMBER, &key).await;

    // No household device takes it, nor sees it, nor is one.
    let mut hall = new_client(&server).await;
    let as_panel = asks_to_join(&household_device(DeviceForm::AdminPanel, "Hall"));
    let _: PermissionDenied = hall.ask(&as_panel).await;
    let register = household_device(DeviceForm::Tablet, "Hall");
    let token = hall.ask_and_get_approved(&mut admin, &register).await;
    let existing: ExistingDevices = hall.ask(&ListExistingDevices::default()).await;
    assert!(existing.devices.is_empty(), "{existing:?}");
    let register = Register {
        waiting_token: Some(token),
        ..register
    };
    expect_not_available(&mut hall, &in_place_of(&panel.device, register)).await;

    let mut phone = new_client(&server).await;
    phone.confirm_email(&sink, MEMBER).await;
    let existing: ExistingDevices = phone.ask(&ListExistingDevices::default()).await;
    assert_eq!(existing.devices.len(), 1, "{existing:?}");
    assert_eq!(existing.devices[0].device, panel.device);
    assert_eq!(existing.devices[0].form, Some(DeviceForm::AdminPanel));
    let with_screen = Register {
        capabilities: Capabilities {
            screen: true,
            ..Capabilities::default()
        },
        ..personal_device(DeviceForm::Phone, "Phone")
    };
    let register = confirmed(in_place_of(&panel.device, with_screen));
    let became: Granted = phone.ask(&register).await;
    assert_eq!(became.device, panel.device);
    tab.expect_closed().await;
    assert_eq!(device_of(&server, &panel).await, None);
    let identity = &server.state.identity;
    let form = identity.device_form(&panel.device).unwrap();
    assert_eq!(form, Some(DeviceForm::Phone));
    let record = identity.device_record(&panel.device).unwrap().unwrap();
    assert!(record.capabilities.screen);

    // The browser cannot take it back.
    let (_, next) = admin_panel(&server, &sink, MEMBER, &key).await;
    assert_ne!(next.device, panel.device);
    assert_eq!(device_of(&server, &became).await, Some(panel.device));

    server.shutdown().await;
}

#[tokio::test]
async fn a_sign_out_keeps_a_personal_device_in_the_list() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    admin.invite_person(MEMBER, Role::Member).await;
    let mut phone = new_client(&server).await;
    let granted = phone
        .sign_in_personal_as(&sink, MEMBER, DeviceForm::Phone, Capabilities::default())
        .await;
    let mut tablet = new_client(&server).await;
    let of_household = tablet
        .join_household(&mut admin, household_device(DeviceForm::Tablet, "Tablet"))
        .await;

    let sign_out = |device: &DeviceId| RevokeDevice {
        device: device.clone(),
        keeps_device: true,
    };
    let _: PermissionDenied = admin.ask(&sign_out(&of_household.device)).await;
    let _: PermissionDenied = phone.ask(&sign_out(&of_household.device)).await;
    let _: DeviceDone = phone.ask(&sign_out(&granted.device)).await;
    phone.expect_closed().await;
    assert_eq!(device_of(&server, &granted).await, None);

    let mut laptop = new_client(&server).await;
    laptop.sign_in_personal(&sink, MEMBER).await;
    let listed: DevicesListed = laptop.ask(&ListDevices {}).await;
    let kept = listed
        .devices
        .iter()
        .find(|device| device.device == granted.device);
    assert!(kept.is_some_and(|device| !device.revoked && !device.connected));

    // It can be chosen again.
    let mut again = new_client(&server).await;
    again.confirm_email(&sink, MEMBER).await;
    let register = in_place_of(&granted.device, personal_device(DeviceForm::Phone, "Phone"));
    let back: Granted = again.ask(&register).await;
    assert_eq!(back.device, granted.device);

    // And its person can still remove it once it is signed out.
    let _: DeviceDone = admin.ask(&sign_out(&back.device)).await;
    again.expect_closed().await;
    let _: DeviceDone = laptop
        .ask(&RevokeDevice {
            device: back.device.clone(),
            keeps_device: false,
        })
        .await;
    let listed: DevicesListed = laptop.ask(&ListDevices {}).await;
    assert_eq!(listed.devices.len(), 1);

    server.shutdown().await;
}

#[tokio::test]
async fn an_admin_sees_what_is_open_without_a_sign_in() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let (mut admin, _) = first_admin(&server, &sink).await;
    admin.invite_person(MEMBER, Role::Member).await;

    let hello = |capabilities: Capabilities| Hello {
        version: PROTOCOL_VERSION,
        app_version: "test".to_string(),
        credential: None,
        capabilities,
        time_zone: None,
    };
    let mut panel = TestClient::connect(&server).await;
    let _: Welcome = panel
        .ask(&hello(Capabilities {
            admin_panel: true,
            ..Capabilities::default()
        }))
        .await;
    let mut app = new_client(&server).await;
    let mut tablet = new_client(&server).await;
    let asks: AskToJoin = asks_to_join(&household_device(DeviceForm::Tablet, "Tablet"));
    let _: WaitingForApproval = tablet.ask(&asks).await;

    let open: NotSignedIn = admin.ask(&ListNotSignedIn {}).await;
    let forms: Vec<Option<DeviceForm>> = open
        .open_without_sign_in
        .iter()
        .map(|open| open.form)
        .collect();
    assert_eq!(forms, [Some(DeviceForm::AdminPanel), None]);

    // One that signs in goes, and a member sees none of it.
    app.sign_in_personal(&sink, MEMBER).await;
    let open: NotSignedIn = admin.ask(&ListNotSignedIn {}).await;
    assert_eq!(open.open_without_sign_in.len(), 1);
    let _: PermissionDenied = app.ask(&ListNotSignedIn {}).await;
    let _: PermissionDenied = panel.ask(&ListNotSignedIn {}).await;
    let _: PermissionDenied = app.ask(&ListWaitingDevices {}).await;

    server.shutdown().await;
}
