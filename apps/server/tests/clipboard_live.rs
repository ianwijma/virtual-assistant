//! Clipboard over a real connection: a `clipboard.copied` a device pushes into its
//! person's log is found by that device's `clipboard.search`.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::clipboard::device::{fold_event, paste, read};
use heem_core::clipboard::memory::{MemoryClipboardHistory, MemorySystemClipboard};
use heem_core::clipboard::{clipboard_record_key, copied_event};
use heem_protocol::clipboard::{
    CLIPBOARD_COPIED, ClipboardCopied, ClipboardDeviceHistoryRead, ClipboardDevicePaste,
    ClipboardItemId, ClipboardSearch, ClipboardSearchResult,
};
use heem_protocol::ids::{ChangeId, LogId, Seq, Timestamp};
use heem_protocol::sync::{Change, Events, Follow, LogPosition, Push, PushResult};

#[tokio::test]
async fn a_pushed_copy_is_found_by_the_clipboard_search() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut device = TestClient::connect(&server).await;
    device.hello(None).await;
    device.set_mail_account(&sink).await;
    let granted = device.sign_in_personal(&sink, "admin@example.org").await;

    let item = ClipboardItemId("item-1".to_string());
    let copied = ClipboardCopied {
        clipboard_item_id: item.clone(),
        content_kind: "text".to_string(),
        plain_text: "the quarterly invoice number 4471".to_string(),
        content: None,
        cleaned_html: None,
        source_app_name: None,
        source_device_id: granted.device.clone(),
        copied_at: Timestamp(500),
        from_password_manager: false,
    };
    let result: PushResult = device
        .ask(&Push {
            changes: vec![Change {
                change: ChangeId("copy-1".to_string()),
                log: LogId::Person(granted.person.clone().unwrap()),
                record_key: Some(clipboard_record_key(&item)),
                based_on: None,
                kind: CLIPBOARD_COPIED.to_string(),
                data: serde_json::to_value(&copied).unwrap(),
            }],
        })
        .await;
    assert_eq!(result.accepted.len(), 1, "{result:?}");

    let found: ClipboardSearchResult = device
        .ask(&ClipboardSearch {
            query: "invoice".to_string(),
            limit: 10,
        })
        .await;
    assert_eq!(found.clipboard_items.len(), 1);
    assert_eq!(found.clipboard_items[0].clipboard_item_id, item);
}

/// The launcher's clause: a copy made on one device shows in the history of the
/// person's desktop and is pasted from it. The desktop runs the core's `fold_event`,
/// `read` and `paste`; only the operating system's clipboard is faked.
#[tokio::test]
async fn the_desktop_history_shows_a_copy_from_the_test_server_and_pastes_it() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut phone = TestClient::connect(&server).await;
    phone.hello(None).await;
    phone.set_mail_account(&sink).await;
    let granted_phone = phone.sign_in_personal(&sink, "admin@example.org").await;
    let person = granted_phone.person.clone().unwrap();

    let item = ClipboardItemId("item-launcher-1".to_string());
    let unique_text = "launcher proof 7f3a9c";
    let copied = copied_event(
        item.clone(),
        Some(unique_text),
        Some("<p onclick=\"x()\">launcher proof 7f3a9c</p><script>alert(1)</script>"),
        None,
        granted_phone.device.clone(),
        Timestamp(500),
        false,
    );
    let result: PushResult = phone
        .ask(&Push {
            changes: vec![Change {
                change: ChangeId("copy-launcher-1".to_string()),
                log: LogId::Person(person.clone()),
                record_key: Some(clipboard_record_key(&item)),
                based_on: None,
                kind: CLIPBOARD_COPIED.to_string(),
                data: serde_json::to_value(&copied).unwrap(),
            }],
        })
        .await;
    assert_eq!(result.accepted.len(), 1, "{result:?}");

    // The desktop of the same person signs in and follows the person's log.
    let mut desktop = TestClient::connect(&server).await;
    desktop.hello(None).await;
    let granted_desktop = desktop.sign_in_personal(&sink, "admin@example.org").await;
    desktop
        .send(&Follow {
            from: vec![LogPosition {
                log: LogId::Person(person.clone()),
                after: Seq(0),
            }],
        })
        .await;

    // Every event the desktop receives is folded as the desktop folds it.
    let history = MemoryClipboardHistory::default();
    let mut folded = false;
    while !folded {
        let (page, _) = desktop.expect::<Events>().await;
        for event in &page.events {
            fold_event(&history, Some(&granted_desktop.device), event).unwrap();
            folded |= event.kind == CLIPBOARD_COPIED;
        }
    }

    // The launcher's clipboard view asks for the history: the copy is first.
    let shown = read(
        &history,
        &ClipboardDeviceHistoryRead {
            query: None,
            limit: 50,
        },
    )
    .unwrap();
    assert_eq!(shown.clipboard_items[0].clipboard_item_id, item);
    assert_eq!(shown.clipboard_items[0].plain_text, unique_text);

    // Enter on it pastes it onto the system clipboard.
    let system_clipboard = MemorySystemClipboard::default();
    let pasted = paste(
        &history,
        &system_clipboard,
        &ClipboardDevicePaste {
            plain_text_only: false,
            clipboard_item_id: item.clone(),
        },
    )
    .unwrap();
    assert_eq!(pasted.clipboard_item_id, item);
    let (text, html) = system_clipboard.written().unwrap();
    assert_eq!(text, unique_text);
    let html = html.unwrap();
    assert!(html.contains(unique_text));
    assert!(
        !html.contains("script") && !html.contains("onclick"),
        "{html}"
    );
}
