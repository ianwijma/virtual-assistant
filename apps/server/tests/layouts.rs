//! Layouts in the real server: a signed-in device reports what it holds and
//! gets the newer layout, now or when it is published.

mod common;

use std::time::Duration;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::health::{Ping, Pong};
use heem_protocol::layouts::{LayoutUpdate, LayoutsHeld, ScreenLayoutVersion};
use heem_protocol::session::{Capabilities, CapabilitiesChanged};
use heem_server::RunningServer;
use heem_server::layouts::ScreenLayout;
use serde_json::json;

const ADMIN: &str = "admin@example.org";

fn timers_layout(layout_version: u32) -> ScreenLayout {
    ScreenLayout {
        screen: "timers".to_string(),
        layout_version,
        min_a2ui_catalog: 1,
        a2ui_layout: json!({ "version": layout_version }),
    }
}

/// A signed-in device with a screen that knows A2UI catalog 1.
async fn screen_device(server: &RunningServer) -> TestClient {
    let sink = SmtpSink::start().await;
    let mut device = TestClient::connect(server).await;
    device.hello(None).await;
    device.set_mail_account(&sink).await;
    device.sign_in_personal(&sink, ADMIN).await;
    device
        .send(&CapabilitiesChanged {
            capabilities: Capabilities {
                screen: true,
                a2ui_catalog: Some(1),
                ..Capabilities::default()
            },
        })
        .await;
    device
}

async fn hold_timers(device: &mut TestClient, layout_version: u32) {
    device
        .send(&LayoutsHeld {
            layouts: vec![ScreenLayoutVersion {
                screen: "timers".to_string(),
                layout_version,
            }],
        })
        .await;
}

#[tokio::test]
async fn a_device_holding_an_older_layout_gets_the_newer_one() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    server.state.layouts.publish(timers_layout(2)).unwrap();
    let mut device = screen_device(&server).await;

    hold_timers(&mut device, 1).await;

    let (update, _) = device.expect::<LayoutUpdate>().await;
    assert_eq!(update.screen, "timers");
    assert_eq!(update.layout_version, 2);
}

#[tokio::test]
async fn a_device_holding_the_newest_layout_gets_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    server.state.layouts.publish(timers_layout(2)).unwrap();
    let mut device = screen_device(&server).await;

    hold_timers(&mut device, 2).await;

    let waited =
        tokio::time::timeout(Duration::from_millis(500), device.expect::<LayoutUpdate>()).await;
    assert!(waited.is_err(), "a device holding the newest got an update");
    assert!(!device.has_seen::<LayoutUpdate>());
}

#[tokio::test]
async fn a_published_layout_reaches_a_connected_device_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let mut device = screen_device(&server).await;
    hold_timers(&mut device, 1).await;
    // The server handles messages in order: once the pong is back, it has
    // handled `layouts.held`, and nothing newer existed to send.
    let _: Pong = device.ask(&Ping {}).await;
    assert!(!device.has_seen::<LayoutUpdate>());

    server.state.layouts.publish(timers_layout(3)).unwrap();

    let (update, _) = device.expect::<LayoutUpdate>().await;
    assert_eq!(update.layout_version, 3);
}
