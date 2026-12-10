//! A setting saved over the `/connection` WebSocket reaches the settings service.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::settings::{SETTING_CHANGED, SettingOwner};
use heem_protocol::devices::{ApproveDevice, DeviceDone, ListWaitingDevices, WaitingDevices};
use heem_protocol::ids::{ChangeId, LogId, Version};
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind, Granted, Register, WaitingForApproval};
use heem_protocol::sync::{Change, Events, Follow, Push, PushResult};
use heem_server::audit::AuditFilter;
use serde_json::{Value, json};

fn save(change: &str, value: i64, based_on: Option<Version>) -> Push {
    Push {
        changes: vec![Change {
            change: ChangeId(change.to_string()),
            log: LogId::Household,
            record_key: None,
            based_on,
            kind: SETTING_CHANGED.to_string(),
            data: json!({
                "owner": "household",
                "setting_key": "card_large_seconds",
                "value": value,
            }),
        }],
    }
}

/// The next `setting.changed` value the device receives.
async fn next_value(device: &mut TestClient) -> Value {
    loop {
        let (events, _) = device.expect::<Events>().await;
        if let Some(event) = events.events.iter().find(|e| e.kind == SETTING_CHANGED) {
            return event.data["value"].clone();
        }
    }
}

// There is no client message for undo yet, so the undo is called on the service.
#[tokio::test]
async fn a_saved_setting_reaches_a_second_device_a_stale_field_is_refused_and_undone() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted = admin.sign_in_personal(&sink, "admin@example.org").await;

    // A second device: the kitchen tablet, approved and following.
    let mut kitchen = TestClient::connect(&server).await;
    kitchen.hello(None).await;
    let _: WaitingForApproval = kitchen
        .ask(&Register {
            kind: DeviceKind::Household,
            form: DeviceForm::Desktop,
            name: "Kitchen tablet".to_string(),
            room: None,
            capabilities: Capabilities::default(),
            waiting_token: None,
        })
        .await;
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let device = waiting.devices[0].device.clone();
    let _: DeviceDone = admin.ask(&ApproveDevice { device }).await;
    let (kitchen_granted, _) = kitchen.expect::<Granted>().await;
    drop(kitchen);
    let mut kitchen = TestClient::connect(&server).await;
    kitchen.hello(Some(&kitchen_granted.credential)).await;
    kitchen.send(&Follow { from: vec![] }).await;

    // The first save is stored and reaches the other device.
    let first: PushResult = admin.ask(&save("s1", 1, None)).await;
    assert_eq!(first.accepted.len(), 1);
    assert_eq!(next_value(&mut kitchen).await, json!(1));
    let seen = Version(first.accepted[0].seq.0);

    // A second save based on it is stored.
    let second: PushResult = admin.ask(&save("s2", 2, Some(seen))).await;
    assert_eq!(second.accepted.len(), 1);
    assert_eq!(next_value(&mut kitchen).await, json!(2));

    // A field still based on the first value is stale: refused with the value now.
    let stale: PushResult = admin.ask(&save("s3", 3, Some(seen))).await;
    assert!(stale.accepted.is_empty());
    assert_eq!(stale.refused.len(), 1);
    assert_eq!(stale.refused[0].change, ChangeId("s3".to_string()));
    assert_eq!(stale.refused[0].current["value"], json!(2));

    // Both saves are in the audit log, and the second is undone from it.
    let service = &server.state.settings;
    let entries = service.audit().list(&AuditFilter::default()).unwrap();
    assert_eq!(entries.len(), 2);
    let save_two = entries
        .iter()
        .find(|entry| entry.new_value == json!(2))
        .unwrap();
    assert_eq!(save_two.old_value, Some(json!(1)));
    assert_eq!(save_two.owner, SettingOwner::Household);
    let actor = server
        .state
        .identity
        .actor(&granted.device, granted.person.as_ref())
        .unwrap();
    service
        .undo(&actor, save_two.setting_change_id)
        .await
        .unwrap();
    server.state.connections.wake_all();
    assert_eq!(next_value(&mut kitchen).await, json!(1));

    // The tablet, with no admin at it, saves its own volume: the service allows it.
    let volume = Push {
        changes: vec![Change {
            change: ChangeId("v1".to_string()),
            log: LogId::Household,
            record_key: None,
            based_on: None,
            kind: SETTING_CHANGED.to_string(),
            data: json!({
                "owner": { "device": kitchen_granted.device.0 },
                "setting_key": "volume",
                "value": 7,
            }),
        }],
    };
    let result: PushResult = kitchen.ask(&volume).await;
    assert_eq!(result.accepted.len(), 1);
    assert!(result.refused.is_empty());

    // It may not change another household setting.
    let refused: PushResult = kitchen.ask(&save("n1", 9, None)).await;
    assert!(refused.accepted.is_empty());
    assert_eq!(refused.refused.len(), 1);
    assert!(refused.refused[0].reason.is_some());

    server.shutdown().await;
}
