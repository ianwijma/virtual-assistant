//! The rooms list for a device that is not signed in yet, over the
//! `/connection` WebSocket.

mod common;

use common::client::{TestClient, asks_to_join, household_device};
use common::{SmtpSink, start_server};
use heem_protocol::admin::{PersonChanged, RemovePerson};
use heem_protocol::devices::{CreateDeviceInvite, DeviceInviteCreated};
use heem_protocol::people::Role;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::rooms::{ListRooms, RoomsListed};
use heem_protocol::signin::{
    DeviceForm, JoinApproved, Register, SignInAccepted, SignInInvite, WaitingForApproval,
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
    let register = Register {
        room: Some("Kitchen".to_string()),
        ..household_device(DeviceForm::Desktop, "Kitchen tablet")
    };
    kitchen.join_household(&mut admin, register).await;

    // A new device confirms its email, and is not registered yet.
    let mut newcomer = TestClient::connect(&server).await;
    newcomer.hello(None).await;
    newcomer.confirm_email(&sink, "admin@example.org").await;
    let listed: RoomsListed = newcomer.ask(&ListRooms {}).await;
    assert!(listed.rooms.iter().any(|room| room.room_name == "Kitchen"));

    server.shutdown().await;
}

#[tokio::test]
async fn a_household_device_is_denied_the_rooms_until_it_is_approved() {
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

    // An accepted invite is not enough: a stranger may have it.
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let _: SignInAccepted = tablet.ask(&SignInInvite { code: invite.code }).await;
    let _: PermissionDenied = tablet.ask(&ListRooms {}).await;

    // Nor is asking to join.
    let asks = asks_to_join(&household_device(DeviceForm::Desktop, "Hall tablet"));
    let waiting: WaitingForApproval = tablet.ask(&asks).await;
    let _: PermissionDenied = tablet.ask(&ListRooms {}).await;

    admin.approve(waiting.match_number).await;
    tablet.expect::<JoinApproved>().await;
    let _: RoomsListed = tablet.ask(&ListRooms {}).await;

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
    newcomer.confirm_email(&sink, "member@example.org").await;
    let _: RoomsListed = newcomer.ask(&ListRooms {}).await;

    let _: PersonChanged = admin.ask(&RemovePerson { person: member }).await;
    let id = newcomer.send(&ListRooms {}).await;
    let (_, envelope) = newcomer.expect::<PermissionDenied>().await;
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
