//! What a device is told about its invite code, over the `/connection` WebSocket.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::devices::{
    ApproveDevice, CreateDeviceInvite, DeviceDone, DeviceInviteCreated, ListWaitingDevices,
    WaitingDevices, WithdrawDeviceInvite,
};
use heem_protocol::ids::Timestamp;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{
    DeviceForm, DeviceKind, Granted, Refused, RefusedReason, Register, SignInAccepted,
    SignInInvite, WaitingForApproval,
};
use heem_server::RunningServer;

/// The first admin of a new server.
async fn first_admin(server: &RunningServer) -> TestClient {
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, "admin@example.org").await;
    admin
}

/// A new device, connected and not signed in.
async fn new_device(server: &RunningServer) -> TestClient {
    let mut device = TestClient::connect(server).await;
    device.hello(None).await;
    device
}

async fn invite(
    admin: &mut TestClient,
    max_devices: Option<u32>,
    valid_until: Option<Timestamp>,
) -> SignInInvite {
    let created: DeviceInviteCreated = admin
        .ask(&CreateDeviceInvite {
            max_devices,
            valid_until,
        })
        .await;
    SignInInvite { code: created.code }
}

fn household_device(name: &str) -> Register {
    Register {
        kind: DeviceKind::Household,
        form: DeviceForm::Tablet,
        name: name.to_string(),
        room: None,
        capabilities: Capabilities::default(),
        waiting_token: None,
    }
}

#[tokio::test]
async fn a_right_invite_is_accepted_and_any_other_is_refused_with_its_reason() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let mut admin = first_admin(&server).await;
    let open = invite(&mut admin, Some(1), None).await;
    let expired = invite(&mut admin, None, Some(Timestamp(1))).await;
    let withdrawn = invite(&mut admin, None, None).await;
    let _: DeviceDone = admin
        .ask(&WithdrawDeviceInvite {
            code: withdrawn.code.clone(),
        })
        .await;

    let mut tablet = new_device(&server).await;
    let _: SignInAccepted = tablet.ask(&open).await;
    let refused: Refused = tablet.ask(&expired).await;
    assert_eq!(refused.reason, RefusedReason::Expired);
    let refused: Refused = tablet.ask(&withdrawn).await;
    assert_eq!(refused.reason, RefusedReason::Wrong);

    // The fifth wrong try locks the connection, for the right code too.
    let unknown = SignInInvite {
        code: "no such code".to_string(),
    };
    for reason in [
        RefusedReason::Wrong,
        RefusedReason::Wrong,
        RefusedReason::TooManyTries,
    ] {
        let refused: Refused = tablet.ask(&unknown).await;
        assert_eq!(refused.reason, reason);
    }
    let refused: Refused = tablet.ask(&open).await;
    assert_eq!(refused.reason, RefusedReason::TooManyTries);

    // The connection dropped after the success, before the last pane: the code
    // is not used up and is accepted again.
    let mut dropped = new_device(&server).await;
    let _: SignInAccepted = dropped.ask(&open).await;
    drop(dropped);
    let mut back = new_device(&server).await;
    let _: SignInAccepted = back.ask(&open).await;
    let _: WaitingForApproval = back.ask(&household_device("Hall tablet")).await;

    server.shutdown().await;
}

#[tokio::test]
async fn of_two_devices_with_one_invite_for_one_the_first_approved_gets_in() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let mut admin = first_admin(&server).await;
    let one = invite(&mut admin, Some(1), None).await;

    // Both are accepted: the use is counted when an admin approves.
    let mut kitchen = new_device(&server).await;
    let mut hall = new_device(&server).await;
    let _: SignInAccepted = kitchen.ask(&one).await;
    let _: SignInAccepted = hall.ask(&one).await;
    let _: WaitingForApproval = kitchen.ask(&household_device("Kitchen")).await;
    let _: WaitingForApproval = hall.ask(&household_device("Hall")).await;

    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let approve = |name: &str| ApproveDevice {
        device: waiting
            .devices
            .iter()
            .find(|device| device.name == name)
            .expect("the device waits")
            .device
            .clone(),
    };
    let _: DeviceDone = admin.ask(&approve("Kitchen")).await;
    kitchen.expect::<Granted>().await;
    let _: PermissionDenied = admin.ask(&approve("Hall")).await;
    let (refused, _) = hall.expect::<Refused>().await;
    assert_eq!(refused.reason, RefusedReason::Expired);

    // Used up: a third device is refused at the code.
    let mut third = new_device(&server).await;
    let refused: Refused = third.ask(&one).await;
    assert_eq!(refused.reason, RefusedReason::Wrong);

    server.shutdown().await;
}
