//! Clipboard over a real connection: a `clipboard.copied` a device pushes into its
//! person's log is found by that device's `clipboard.search`.

mod common;

use common::client::TestClient;
use common::{SmtpSink, https_request, start_server};
use heem_core::clipboard::device::{fold_event, paste, read};
use heem_core::clipboard::memory::{MemoryClipboardHistory, MemorySystemClipboard};
use heem_core::clipboard::{clipboard_record_key, copied_event};
use heem_protocol::clipboard::{
    CLIPBOARD_CONTENT_ROUTE, CLIPBOARD_COPIED, ClipboardContent, ClipboardCopied,
    ClipboardDeviceHistoryRead, ClipboardDevicePaste, ClipboardItemId, ClipboardSearch,
    ClipboardSearchResult,
};
use heem_protocol::ids::{ChangeId, LogId, Seq, Timestamp};
use heem_protocol::people::Role;
use heem_protocol::sync::{Change, Events, Follow, LogPosition, Push, PushResult};
use sha2::{Digest, Sha256};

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
                creates_record: false,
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
                creates_record: false,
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

/// An image copy: device A pushes the event with its content metadata and uploads the
/// bytes over HTTP; device B of the same person downloads the same bytes; a device of
/// another person is refused, and the bytes may not be altered.
#[tokio::test]
async fn an_image_copy_travels_between_two_devices_of_one_person_and_not_to_another_person() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;

    let mut a = TestClient::connect(&server).await;
    a.hello(None).await;
    a.set_mail_account(&sink).await;
    let granted_a = a.sign_in_personal(&sink, "admin@example.org").await;
    let person = granted_a.person.clone().unwrap();
    a.invite_person("member@example.org", Role::Member).await;

    let mut b = TestClient::connect(&server).await;
    b.hello(None).await;
    let granted_b = b.sign_in_personal(&sink, "admin@example.org").await;
    assert_eq!(granted_b.person.as_ref(), Some(&person));

    let mut other = TestClient::connect(&server).await;
    other.hello(None).await;
    let granted_other = other.sign_in_personal(&sink, "member@example.org").await;

    let png: Vec<u8> = (0..=255u8).cycle().take(5000).collect();
    let content_sha256 = Sha256::digest(&png)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let item = ClipboardItemId("image-1".to_string());
    let copied = ClipboardCopied {
        clipboard_item_id: item.clone(),
        content_kind: "image".to_string(),
        plain_text: "Image".to_string(),
        content: Some(ClipboardContent {
            media_type: "image/png".to_string(),
            file_name: None,
            size_bytes: png.len() as u64,
            content_sha256,
        }),
        cleaned_html: None,
        source_app_name: None,
        source_device_id: granted_a.device.clone(),
        copied_at: Timestamp(500),
        from_password_manager: false,
    };
    let result: PushResult = a
        .ask(&Push {
            changes: vec![Change {
                change: ChangeId("copy-image-1".to_string()),
                log: LogId::Person(person.clone()),
                record_key: Some(clipboard_record_key(&item)),
                based_on: None,
                creates_record: false,
                kind: CLIPBOARD_COPIED.to_string(),
                data: serde_json::to_value(&copied).unwrap(),
            }],
        })
        .await;
    assert_eq!(result.accepted.len(), 1, "{result:?}");

    let path = CLIPBOARD_CONTENT_ROUTE.replace("{clipboard_item_id}", &item.0);
    let ca = server.ca_certificate_pem.clone();
    let bearer =
        |granted: &heem_protocol::signin::Granted| format!("Bearer {}", granted.credential.0);

    // The bytes are not there until they are uploaded.
    let early = https_request(
        &server,
        &ca,
        "GET",
        &path,
        &[("Authorization", &bearer(&granted_b))],
        &[],
    )
    .await;
    assert_eq!(early.status, 404);

    // The other person's device cannot upload or fetch.
    let refused = https_request(
        &server,
        &ca,
        "PUT",
        &path,
        &[
            ("Authorization", &bearer(&granted_other)),
            ("Content-Type", "image/png"),
        ],
        &png,
    )
    .await;
    assert_eq!(refused.status, 404);

    // Bytes that do not match the announced hash are refused.
    let mut altered = png.clone();
    altered[0] ^= 1;
    let mismatch = https_request(
        &server,
        &ca,
        "PUT",
        &path,
        &[
            ("Authorization", &bearer(&granted_a)),
            ("Content-Type", "image/png"),
        ],
        &altered,
    )
    .await;
    assert_eq!(mismatch.status, 422);

    // Device A uploads, device B downloads the same bytes.
    let put = https_request(
        &server,
        &ca,
        "PUT",
        &path,
        &[
            ("Authorization", &bearer(&granted_a)),
            ("Content-Type", "image/png"),
        ],
        &png,
    )
    .await;
    assert_eq!(put.status, 204);
    let got = https_request(
        &server,
        &ca,
        "GET",
        &path,
        &[("Authorization", &bearer(&granted_b))],
        &[],
    )
    .await;
    assert_eq!(got.status, 200);
    assert_eq!(got.body_bytes, png);
    assert!(
        got.headers
            .to_lowercase()
            .contains("content-type: image/png")
    );

    let refused = https_request(
        &server,
        &ca,
        "GET",
        &path,
        &[("Authorization", &bearer(&granted_other))],
        &[],
    )
    .await;
    assert_eq!(refused.status, 404);

    // The search shows the content metadata.
    let found: ClipboardSearchResult = b
        .ask(&ClipboardSearch {
            query: String::new(),
            limit: 10,
        })
        .await;
    assert_eq!(
        found.clipboard_items[0]
            .content
            .as_ref()
            .unwrap()
            .size_bytes,
        png.len() as u64
    );
}
