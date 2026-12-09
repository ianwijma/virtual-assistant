//! Layouts in the real server: a device reports its catalog and what it holds
//! when it connects, and gets the newer layout, signed in or not.

mod common;

use std::time::Duration;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::layouts::{LayoutUpdate, LayoutsHeld, ScreenLayoutVersion};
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

/// A device that knows A2UI catalog 1 and holds `layout_version` of timers.
fn holding_timers(layout_version: u32) -> LayoutsHeld {
    LayoutsHeld {
        a2ui_catalog: Some(1),
        layouts: vec![ScreenLayoutVersion {
            screen: "timers".to_string(),
            layout_version,
        }],
    }
}

/// A device that signed in.
async fn signed_in_device(server: &heem_server::RunningServer) -> TestClient {
    let sink = SmtpSink::start().await;
    let mut device = TestClient::connect(server).await;
    device.hello(None).await;
    device.set_mail_account(&sink).await;
    device.sign_in_personal(&sink, ADMIN).await;
    device
}

#[tokio::test]
async fn a_device_holding_an_older_layout_gets_the_newer_one() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    server.state.layouts.publish(timers_layout(2)).unwrap();
    let mut device = signed_in_device(&server).await;

    device.send(&holding_timers(1)).await;

    let (update, _) = device.expect::<LayoutUpdate>().await;
    assert_eq!(update.screen, "timers");
    assert_eq!(update.layout_version, 2);
}

#[tokio::test]
async fn a_device_holding_the_newest_layout_gets_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    server.state.layouts.publish(timers_layout(2)).unwrap();
    let mut device = signed_in_device(&server).await;

    device.send(&holding_timers(2)).await;

    let waited =
        tokio::time::timeout(Duration::from_millis(500), device.expect::<LayoutUpdate>()).await;
    assert!(waited.is_err(), "a device holding the newest got an update");
    assert!(!device.has_seen::<LayoutUpdate>());
}

#[tokio::test]
async fn a_device_that_is_not_signed_in_also_gets_the_newer_layout() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    server.state.layouts.publish(timers_layout(2)).unwrap();
    let mut device = TestClient::connect(&server).await;
    device.hello(None).await;

    device.send(&holding_timers(1)).await;

    let (update, _) = device.expect::<LayoutUpdate>().await;
    assert_eq!(update.layout_version, 2);
}
