//! The rooms list for a device that is not signed in yet, over the
//! `/connection` WebSocket.

mod common;

use common::client::{TestClient, code_sent_to};
use common::{SmtpSink, start_server};
use heem_protocol::admin::{PersonChanged, RemovePerson};
use heem_protocol::devices::{
    ApproveDevice, CreateDeviceInvite, DeviceDone, DeviceInviteCreated, ListWaitingDevices,
    WaitingDevices, WithdrawDeviceInvite,
};
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::rooms::{ListRooms, RoomsListed};
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{
    CodeSent, DeviceForm, DeviceKind, Register, SignInAccepted, SignInCode, SignInEmail,
    SignInInvite, WaitingForApproval,
};

#[tokio::test]
async fn a_device_with_a_confirmed_email_may_list_the_rooms() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, "admin@example.org").await;

    // A household device is paired with a room.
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
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: waiting.devices[0].device.clone(),
        })
        .await;

    // A new device confirms its email, and is not registered yet.
    let mut newcomer = TestClient::connect(&server).await;
    newcomer.hello(None).await;
    let mails_before = sink.messages().len();
    let _: CodeSent = newcomer
        .ask(&SignInEmail {
            email: "admin@example.org".to_string(),
        })
        .await;
    // The mail is sent after the answer.
    for _ in 0..100 {
        if sink.messages().len() > mails_before {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let code = code_sent_to(&sink, "admin@example.org");
    let _: SignInAccepted = newcomer
        .ask(&SignInCode {
            email: "admin@example.org".to_string(),
            code,
        })
        .await;
    let listed: RoomsListed = newcomer.ask(&ListRooms {}).await;
    assert!(listed.rooms.iter().any(|room| room.room_name == "Kitchen"));

    server.shutdown().await;
}

#[tokio::test]
async fn a_device_waiting_for_approval_is_denied_the_rooms() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, "admin@example.org").await;
    let invite: DeviceInviteCreated = admin
        .ask(&CreateDeviceInvite {
            max_devices: None,
            valid_until: None,
        })
        .await;

    // With an accepted invite the rooms may be read before registering.
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let _: SignInAccepted = tablet.ask(&SignInInvite { code: invite.code }).await;
    let _: RoomsListed = tablet.ask(&ListRooms {}).await;

    // Once registered, the device waits for approval and may not.
    let _: WaitingForApproval = tablet
        .ask(&Register {
            kind: DeviceKind::Household,
            form: DeviceForm::Desktop,
            name: "Hall tablet".to_string(),
            room: None,
            capabilities: Capabilities::default(),
            waiting_token: None,
        })
        .await;
    let id = tablet.send(&ListRooms {}).await;
    let (_, envelope) = tablet.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));

    server.shutdown().await;
}

#[tokio::test]
async fn a_removed_person_is_denied_the_rooms_after_confirming_a_code() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, "admin@example.org").await;
    let member = admin
        .invite_person("member@example.org", Role::Member)
        .await;

    let mut newcomer = TestClient::connect(&server).await;
    newcomer.hello(None).await;
    let mails_before = sink.messages().len();
    let _: CodeSent = newcomer
        .ask(&SignInEmail {
            email: "member@example.org".to_string(),
        })
        .await;
    // The mail is sent after the answer.
    for _ in 0..100 {
        if sink.messages().len() > mails_before {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let code = code_sent_to(&sink, "member@example.org");
    let _: SignInAccepted = newcomer
        .ask(&SignInCode {
            email: "member@example.org".to_string(),
            code,
        })
        .await;
    let _: RoomsListed = newcomer.ask(&ListRooms {}).await;

    let _: PersonChanged = admin.ask(&RemovePerson { person: member }).await;
    let id = newcomer.send(&ListRooms {}).await;
    let (_, envelope) = newcomer.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));

    server.shutdown().await;
}

#[tokio::test]
async fn a_withdrawn_invite_stops_the_rooms_list() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, "admin@example.org").await;
    let invite: DeviceInviteCreated = admin
        .ask(&CreateDeviceInvite {
            max_devices: None,
            valid_until: None,
        })
        .await;

    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    tablet
        .send(&SignInInvite {
            code: invite.code.clone(),
        })
        .await;
    let _: RoomsListed = tablet.ask(&ListRooms {}).await;

    let _: DeviceDone = admin.ask(&WithdrawDeviceInvite { code: invite.code }).await;
    let id = tablet.send(&ListRooms {}).await;
    let (_, envelope) = tablet.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));

    server.shutdown().await;
}

#[tokio::test]
async fn a_device_that_is_not_signed_in_is_denied_the_rooms() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;

    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    let id = client.send(&ListRooms {}).await;
    let (denied, envelope) = client.expect::<PermissionDenied>().await;
    assert_eq!(envelope.re, Some(id));
    assert!(!denied.reason.is_empty());

    server.shutdown().await;
}
