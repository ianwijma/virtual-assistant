//! Glance bars over a real connection: an idle household tablet with an alarm set
//! is sent at most three bars, and the alarm is one of them. A personal device is
//! sent none.

mod common;

use std::time::Duration;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::timers::{NewTimer, TimerKind as CoreKind, Timers};
use heem_protocol::devices::{ApproveDevice, DeviceDone, ListWaitingDevices, WaitingDevices};
use heem_protocol::glance::{GlanceBarsChanged, GlanceFact};
use heem_protocol::session::{Capabilities, Hello, PROTOCOL_VERSION, Welcome};
use heem_protocol::signin::{DeviceForm, DeviceKind, Granted, Register, WaitingForApproval};

fn idle_screen() -> Capabilities {
    Capabilities {
        screen: true,
        idle_screen: true,
        ..Capabilities::default()
    }
}

#[tokio::test]
async fn an_idle_household_tablet_is_sent_at_most_three_bars_with_the_alarm() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    // An admin whose own device also has an idle screen, but is personal.
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted = admin
        .sign_in_personal_with(&sink, "admin@example.org", idle_screen())
        .await;

    // A household tablet with an idle screen, approved by the admin.
    let mut tablet = TestClient::connect(&server).await;
    tablet.hello(None).await;
    let _: WaitingForApproval = tablet
        .ask(&Register {
            kind: DeviceKind::Household,
            form: DeviceForm::Tablet,
            name: "Kitchen tablet".to_string(),
            room: None,
            capabilities: idle_screen(),
            waiting_token: None,
        })
        .await;
    let waiting: WaitingDevices = admin.ask(&ListWaitingDevices {}).await;
    let _: DeviceDone = admin
        .ask(&ApproveDevice {
            device: waiting.devices[0].device.clone(),
        })
        .await;
    let (tablet_granted, _) = tablet.expect::<Granted>().await;
    drop(tablet);
    let mut tablet = TestClient::connect(&server).await;
    // The device tells its capabilities again in its hello.
    let _: Welcome = tablet
        .ask(&Hello {
            version: PROTOCOL_VERSION,
            app_version: "test".to_string(),
            credential: Some(tablet_granted.credential.clone()),
            capabilities: idle_screen(),
        })
        .await;

    // An alarm is set.
    let actor = server
        .state
        .identity
        .actor(&granted.device, granted.person.as_ref())
        .unwrap();
    let alarm = server
        .state
        .timers
        .set(
            &actor,
            NewTimer {
                kind: CoreKind::Alarm,
                label: "wake".to_string(),
                duration_ms: None,
                minute_of_day: Some(420),
                repeat_days: Vec::new(),
                ring_on: None,
            },
        )
        .await
        .unwrap();

    // The tablet is sent bars until one holds the alarm.
    let found = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let (message, _) = tablet.expect::<GlanceBarsChanged>().await;
            assert!(message.bars.len() <= 3, "{message:?}");
            if message.bars.iter().any(|bar| {
                matches!(&bar.fact, GlanceFact::Alarm { timer_id, .. } if timer_id.0 == alarm.id.0)
            }) {
                return message;
            }
        }
    })
    .await
    .expect("the tablet is sent the alarm");
    assert_eq!(found.bars.len(), 1);

    // The personal device was sent nothing.
    let _ = tokio::time::timeout(Duration::from_millis(1500), admin.next_envelope()).await;
    assert!(!admin.has_seen::<GlanceBarsChanged>());

    server.shutdown().await;
}
