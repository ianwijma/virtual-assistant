//! The names of the household's devices, over a real connection: for a person on a
//! device of their own, to choose which of them may say more of their notifications.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::conversations::{ConversationsList, ConversationsPage};
use heem_protocol::devices::{
    ApproveDevice, DeviceDone, HouseholdDevices, HouseholdDevicesRead, ListWaitingDevices,
    RevokeDevice, WaitingDevices,
};
use heem_protocol::permission::PermissionDenied;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind, Granted, Register, WaitingForApproval};

#[tokio::test]
async fn a_person_gets_the_names_of_the_households_devices_and_a_shared_device_does_not() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, "admin@example.org").await;

    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let _: WaitingForApproval = tablet
        .ask(&Register {
            kind: DeviceKind::Household,
            form: DeviceForm::Tablet,
            name: "Kitchen tablet".to_string(),
            room: None,
            capabilities: Capabilities::default(),
            waiting_token: None,
        })
        .await;
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let tablet_id = waiting.devices[0].device.clone();
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: tablet_id.clone(),
        })
        .await;
    let (granted, _) = tablet.expect::<Granted>().await;
    drop(tablet);
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(Some(&granted.credential)).await;

    // The admin's own device is not among them.
    let household: HouseholdDevices = admin.ask(&HouseholdDevicesRead {}).await;
    assert_eq!(household.household_devices.len(), 1, "{household:?}");
    assert_eq!(household.household_devices[0].device_id, tablet_id);
    assert_eq!(household.household_devices[0].device_name, "Kitchen tablet");

    let denied: PermissionDenied = tablet.ask(&HouseholdDevicesRead {}).await;
    assert!(!denied.reason.is_empty());

    // Nor does it get anybody's kept conversations.
    let own: ConversationsPage = admin.ask(&ConversationsList { after: None }).await;
    assert!(own.conversations.is_empty() && !own.has_more);
    let denied: PermissionDenied = tablet.ask(&ConversationsList { after: None }).await;
    assert!(denied.reason.contains("own device"), "{}", denied.reason);

    let _: DeviceDone = admin.ask(&RevokeDevice { device: tablet_id }).await;
    let household: HouseholdDevices = admin.ask(&HouseholdDevicesRead {}).await;
    assert!(household.household_devices.is_empty(), "{household:?}");

    server.shutdown().await;
}
