//! The device's copy of the clipboard history: the saved `clipboard.*` events of
//! the person's log are folded into the `device_clipboard_*` tables, read back for
//! the launcher, and put on the system clipboard on a paste. The fold, the read and
//! the paste are the core's (`heem_core::clipboard::device`); this file is the
//! SQLite store and the system clipboard they run on.
//!
//! The fold takes only the events after each log's applied position, in one
//! transaction with the new position, so it is safe to run again at any time.

use heem_bridge::relay::DeviceCopyReply;
use heem_core::clipboard::device::{self, DeviceClipboardHistory, SystemClipboard};
use heem_core::ports::PortError;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::sync::SyncClient;
use heem_protocol::clipboard::{
    CLIPBOARD_EVENT_PREFIX, ClipboardContent, ClipboardCopied, ClipboardDeviceHistoryRead,
    ClipboardDevicePaste, ClipboardDevicePasted, ClipboardHistoryLimit, ClipboardItemId,
    ClipboardItemSummary,
};
use heem_protocol::ids::{DeviceId, LogId, Seq, Timestamp};
use heem_protocol::{Envelope, sync::LogEvent};

use crate::figures::ConnectionSource;
use crate::storage::DeviceStore;
use crate::storage::clipboard::{StoredClipboardContent, StoredClipboardItem, StoredClipboardRow};

/// The item as the device keeps it.
pub fn stored_item(copied: &ClipboardCopied) -> StoredClipboardItem {
    StoredClipboardItem {
        clipboard_item_id: copied.clipboard_item_id.0.clone(),
        content_kind: copied.content_kind.clone(),
        plain_text: copied.plain_text.clone(),
        cleaned_html: copied.cleaned_html.clone(),
        source_app_name: copied.source_app_name.clone(),
        source_device_id: copied.source_device_id.0.clone(),
        copied_at_ms: copied.copied_at.0,
        from_password_manager: copied.from_password_manager,
        arrived_at_ms: None,
        content: copied
            .content
            .as_ref()
            .map(|content| StoredClipboardContent {
                media_type: content.media_type.clone(),
                file_name: content.file_name.clone(),
                size_bytes: content.size_bytes,
                content_sha256: content.content_sha256.clone(),
                local_file_name: None,
                uploaded_at_ms: None,
            }),
    }
}

fn summary(row: StoredClipboardRow) -> ClipboardItemSummary {
    let StoredClipboardRow {
        item,
        pinned,
        local_only,
    } = row;
    let content_on_device = item
        .content
        .as_ref()
        .is_some_and(|content| content.local_file_name.is_some());
    ClipboardItemSummary {
        clipboard_item_id: ClipboardItemId(item.clipboard_item_id),
        content_kind: item.content_kind,
        plain_text: item.plain_text,
        content: item.content.map(|content| ClipboardContent {
            media_type: content.media_type,
            file_name: content.file_name,
            size_bytes: content.size_bytes,
            content_sha256: content.content_sha256,
        }),
        content_on_device,
        arrived_at: item.arrived_at_ms.map(Timestamp),
        cleaned_html: item.cleaned_html,
        source_app_name: item.source_app_name,
        source_device_id: DeviceId(item.source_device_id),
        copied_at: Timestamp(item.copied_at_ms),
        pinned,
        from_password_manager: item.from_password_manager,
        local_only,
    }
}

impl DeviceClipboardHistory for DeviceStore {
    fn upsert_copied(&self, copied: &ClipboardCopied) -> Result<(), PortError> {
        self.insert_clipboard_item(&stored_item(copied))
    }

    fn set_pinned(
        &self,
        clipboard_item_id: &ClipboardItemId,
        pinned: bool,
        at: Timestamp,
    ) -> Result<(), PortError> {
        self.set_clipboard_pin(&clipboard_item_id.0, pinned, at.0)
    }

    fn delete(&self, clipboard_item_id: &ClipboardItemId) -> Result<(), PortError> {
        self.delete_clipboard_item(&clipboard_item_id.0)
    }

    fn mark_arrived(
        &self,
        clipboard_item_id: &ClipboardItemId,
        at: Timestamp,
    ) -> Result<(), PortError> {
        self.mark_clipboard_arrived(&clipboard_item_id.0, at.0)
    }

    fn set_history_limit(&self, history_limit: ClipboardHistoryLimit) -> Result<(), PortError> {
        self.set_clipboard_history_limit(history_limit)
    }

    fn list(
        &self,
        query: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ClipboardItemSummary>, PortError> {
        Ok(self
            .clipboard_rows(query, limit)?
            .into_iter()
            .map(summary)
            .collect())
    }

    fn get(
        &self,
        clipboard_item_id: &ClipboardItemId,
    ) -> Result<Option<ClipboardItemSummary>, PortError> {
        Ok(self.clipboard_item(&clipboard_item_id.0)?.map(summary))
    }
}

/// The operating system's clipboard, written through arboard.
pub struct ArboardClipboard;

impl SystemClipboard for ArboardClipboard {
    fn write(&self, plain_text: &str, html: Option<&str>) -> Result<(), PortError> {
        crate::clipboard_watch::write_to_system(plain_text, html).map_err(PortError::other)
    }

    fn write_image(&self, png_bytes: &[u8]) -> Result<(), PortError> {
        crate::clipboard_watch::write_image_to_system(png_bytes).map_err(PortError::other)
    }

    fn write_files(&self, paths: &[std::path::PathBuf]) -> Result<(), PortError> {
        crate::clipboard_watch::write_files_to_system(paths).map_err(PortError::other)
    }
}

/// Take the saved clipboard events of the person's log that come after the
/// applied position into the tables. Each log's batch is written in one
/// transaction with its new position, only when no reset happened since the
/// start. True when a clipboard event was folded.
pub async fn fold_saved(store: &DeviceStore, sync: &SyncClient) -> Result<bool, PortError> {
    let generation = store.reset_generation();
    let own_device = store.signed_in_generation()?.map(|kept| kept.device);
    let mut folded = false;
    for position in ReadPositionStore::all(store).await? {
        // The person's log holds the copies; the household's holds the history limit.
        if !matches!(position.log, LogId::Person(_) | LogId::Household) {
            continue;
        }
        let applied = store
            .clipboard_applied_seq(&position.log)?
            .unwrap_or(Seq(0));
        let events = sync.events(&position.log, applied).await?;
        let Some(last) = events.iter().map(|event| event.seq).max() else {
            continue;
        };
        let clipboard_events: Vec<LogEvent> = events
            .into_iter()
            .filter(|event| event.kind.starts_with(CLIPBOARD_EVENT_PREFIX))
            .collect();
        let written = store.apply_clipboard_events(
            generation,
            &position.log,
            &clipboard_events,
            own_device.as_ref(),
            last,
        )?;
        if !written {
            return Ok(false);
        }
        folded |= !clipboard_events.is_empty();
    }
    Ok(folded)
}

/// Answer the page's clipboard messages. `None`: not a clipboard message.
pub async fn answer(
    store: &DeviceStore,
    sync: &SyncClient,
    connection: &ConnectionSource,
    message: &Envelope,
) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
    answer_with(store, sync, connection, &ArboardClipboard, message).await
}

/// Put an item on the system clipboard. An image or file item has its bytes
/// fetched first when they are not on this device.
async fn paste_item<C: SystemClipboard + Sync>(
    store: &DeviceStore,
    connection: &ConnectionSource,
    system_clipboard: &C,
    request: &ClipboardDevicePaste,
) -> Result<ClipboardDevicePasted, PortError> {
    let row = store
        .clipboard_item(&request.clipboard_item_id.0)?
        .ok_or_else(|| PortError::other("clipboard item not found"))?;
    if row.item.content.is_none() {
        return device::paste(store, system_clipboard, request);
    }
    crate::clipboard_contents::paste(store, connection, system_clipboard, &row).await?;
    Ok(ClipboardDevicePasted {
        clipboard_item_id: request.clipboard_item_id.clone(),
    })
}

/// `answer` with the system clipboard it writes to.
async fn answer_with<C: SystemClipboard + Sync>(
    store: &DeviceStore,
    sync: &SyncClient,
    connection: &ConnectionSource,
    system_clipboard: &C,
    message: &Envelope,
) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceHistoryRead>() {
        // Events saved by an earlier run are folded in before the read.
        let history = fold_saved(store, sync)
            .await
            .and_then(|_| device::read(store, &request));
        return Some(history.map(|history| DeviceCopyReply::of(&history)));
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDevicePaste>() {
        let pasted = paste_item(store, connection, system_clipboard, &request).await;
        return Some(pasted.map(|pasted| DeviceCopyReply::of(&pasted)));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use heem_protocol::clipboard::{
        CLIPBOARD_COPIED, CLIPBOARD_DELETED, CLIPBOARD_PINNED, ClipboardDeviceHistoryRead,
    };
    use serde_json::json;

    fn event(seq: u64, kind: &str, data: serde_json::Value) -> LogEvent {
        LogEvent {
            seq: Seq(seq),
            kind: kind.to_owned(),
            record_key: None,
            by: None,
            at: Timestamp(1_000 + i64::try_from(seq).unwrap()),
            data,
        }
    }

    fn copied(id: &str, text: &str, at: i64) -> serde_json::Value {
        serde_json::to_value(ClipboardCopied {
            clipboard_item_id: ClipboardItemId(id.to_owned()),
            content_kind: "text".to_owned(),
            plain_text: text.to_owned(),
            content: None,
            cleaned_html: None,
            source_app_name: None,
            source_device_id: DeviceId("d1".to_owned()),
            copied_at: Timestamp(at),
            from_password_manager: false,
        })
        .unwrap()
    }

    struct FakeSystemClipboard(std::sync::Mutex<Option<String>>);

    impl SystemClipboard for FakeSystemClipboard {
        fn write(&self, plain_text: &str, _html: Option<&str>) -> Result<(), PortError> {
            *self.0.lock().unwrap() = Some(plain_text.to_owned());
            Ok(())
        }

        fn write_image(&self, _png_bytes: &[u8]) -> Result<(), PortError> {
            Ok(())
        }

        fn write_files(&self, _paths: &[std::path::PathBuf]) -> Result<(), PortError> {
            Ok(())
        }
    }

    /// No connection: nothing is fetched from the server.
    fn offline() -> ConnectionSource {
        std::sync::Arc::new(|| None)
    }

    #[test]
    fn the_launcher_reads_the_history_and_pastes_from_it() {
        use heem_protocol::Message;
        use heem_protocol::MessageId;
        use heem_protocol::clipboard::{
            CLIPBOARD_COPIED, ClipboardDeviceHistory, ClipboardDevicePasted,
        };
        use heem_protocol::ids::PersonId;
        use heem_protocol::sync::Events;
        use std::sync::Arc;

        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(DeviceStore::open(directory.path().join("device.db")).unwrap());
        let sync = SyncClient::new(store.sync_stores());
        let fake = FakeSystemClipboard(std::sync::Mutex::new(None));
        // The sync client holds the person's saved event, as after a connection.
        futures::executor::block_on(sync.on_events(Events {
            log: LogId::Person(PersonId("p1".to_owned())),
            events: vec![event(
                1,
                CLIPBOARD_COPIED,
                copied("a", "the grocery code 8812", 10),
            )],
        }))
        .unwrap();

        let read = ClipboardDeviceHistoryRead {
            query: None,
            limit: 10,
        };
        let answered = futures::executor::block_on(answer_with(
            &store,
            &sync,
            &offline(),
            &fake,
            &Envelope::new(MessageId(1), &read).unwrap(),
        ))
        .unwrap()
        .unwrap()
        .unwrap();
        let history: ClipboardDeviceHistory = serde_json::from_value(answered.body).unwrap();
        assert_eq!(history.clipboard_items.len(), 1);
        assert_eq!(
            history.clipboard_items[0].plain_text,
            "the grocery code 8812"
        );

        let paste = ClipboardDevicePaste {
            clipboard_item_id: ClipboardItemId("a".to_owned()),
            plain_text_only: false,
        };
        let pasted = futures::executor::block_on(answer_with(
            &store,
            &sync,
            &offline(),
            &fake,
            &Envelope::new(MessageId(2), &paste).unwrap(),
        ))
        .unwrap()
        .unwrap()
        .unwrap();
        assert_eq!(pasted.kind, ClipboardDevicePasted::TYPE);
        assert_eq!(
            fake.0.lock().unwrap().as_deref(),
            Some("the grocery code 8812")
        );
        // A second read finds the events already applied.
        assert_eq!(
            store
                .clipboard_applied_seq(&LogId::Person(PersonId("p1".to_owned())))
                .unwrap(),
            Some(Seq(1))
        );
    }

    /// A device that joined the real test server and signed a person in.
    #[cfg(desktop)]
    async fn device(
        address: &str,
        key: &str,
        sink: &crate::discovery::joined::SmtpSink,
        name: &str,
        first: bool,
    ) -> (
        crate::discovery::joined::Ui,
        std::sync::Arc<DeviceStore>,
        heem_protocol::signin::Granted,
        tempfile::TempDir,
    ) {
        use crate::discovery::joined::Ui;
        use heem_protocol::signin::Granted;
        use std::sync::Arc;

        let dir = tempfile::tempdir().unwrap();
        let (core, store, _copy) =
            crate::relay_core_with_copy(dir.path(), crate::VoiceTaps::default()).unwrap();
        let mut ui = Ui::over(Arc::new(core));
        ui.connect(address, Some(key)).await;
        if first {
            let _: heem_protocol::setup::SetupSaved = ui
                .ask(
                    "setup.mail_account",
                    json!({
                        "host": "127.0.0.1", "port": sink.port, "security": "none",
                        "username": "", "password": "", "from_address": "heem@example.org",
                    }),
                )
                .await;
        }
        ui.sign_in(sink).await;
        let granted: Granted = ui
            .ask(
                "signin.register",
                json!({
                    "kind": "personal", "form": "desktop", "name": name,
                    "capabilities": { "screen": true, "text_input": true },
                }),
            )
            .await;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        store
            .keep_signed_in_device(&granted.device, i64::try_from(now.as_millis()).unwrap())
            .unwrap();
        (ui, store, granted, dir)
    }

    /// The connection of a device of the test server, as the app builds it.
    #[cfg(desktop)]
    fn connection_of(
        store: &std::sync::Arc<DeviceStore>,
        address: &str,
        key: &str,
    ) -> ConnectionSource {
        let store = store.clone();
        let server = crate::stored_server::StoredServer {
            address: address.to_owned(),
            pin: Some(key.to_owned()),
        };
        std::sync::Arc::new(move || {
            crate::figures::current_connection(&server, store.kept_now().ok().flatten())
        })
    }

    /// The whole chain: a phone's `clipboard.copied` goes through the real server
    /// to the desktop's saved events; the launcher reads it and pastes it.
    #[cfg(desktop)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_phone_copy_reaches_the_desktop_launcher_history_and_pastes() {
        use crate::discovery::joined::SmtpSink;
        use heem_protocol::Message;
        use heem_protocol::MessageId;
        use heem_protocol::clipboard::{ClipboardDeviceHistory, ClipboardDevicePasted};
        use heem_protocol::sync::Change;
        use heem_server::{ServerConfig, start};

        let data = tempfile::tempdir().unwrap();
        let mut config = ServerConfig::new(data.path());
        config.https_port = 0;
        config.http_port = 0;
        config.announce_on_mdns = false;
        let server = start(config).await.expect("the server starts");
        let sink = SmtpSink::start().await;
        let address = format!("127.0.0.1:{}", server.https_addr.port());
        let key = server.server_key_fingerprint.clone();

        let (_phone_ui, phone_store, phone, _phone_dir) =
            device(&address, &key, &sink, "Phone", true).await;
        let (_desk_ui, desk_store, _desk, _desk_dir) =
            device(&address, &key, &sink, "Desk", false).await;
        let person = phone
            .person
            .clone()
            .expect("a personal device has a person");

        // The phone queues its copy; its relay pushes the outbox.
        let item_id = ClipboardItemId("phone-1".to_owned());
        let copied = heem_core::clipboard::copied_event(
            item_id.clone(),
            Some("the grocery code 8812"),
            None,
            None,
            phone.device.clone(),
            Timestamp(10),
            false,
        );
        SyncClient::new(phone_store.sync_stores())
            .change(Change {
                change: heem_protocol::ids::ChangeId("clipboard-chain-1".to_owned()),
                log: LogId::Person(person),
                record_key: Some(heem_core::clipboard::clipboard_record_key(&item_id)),
                based_on: None,
                kind: CLIPBOARD_COPIED.to_owned(),
                data: serde_json::to_value(&copied).unwrap(),
            })
            .await
            .unwrap();

        // The desktop's relay saves the events; the launcher reads them.
        let sync = SyncClient::new(desk_store.sync_stores());
        let fake = FakeSystemClipboard(std::sync::Mutex::new(None));
        let read = ClipboardDeviceHistoryRead {
            query: None,
            limit: 10,
        };
        let mut history = ClipboardDeviceHistory {
            clipboard_items: vec![],
        };
        for _ in 0..100 {
            let answered = answer_with(
                &desk_store,
                &sync,
                &offline(),
                &fake,
                &Envelope::new(MessageId(1), &read).unwrap(),
            )
            .await
            .unwrap()
            .unwrap()
            .unwrap();
            history = serde_json::from_value(answered.body).unwrap();
            if !history.clipboard_items.is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert_eq!(history.clipboard_items.len(), 1);
        assert_eq!(
            history.clipboard_items[0].plain_text,
            "the grocery code 8812"
        );

        let paste = ClipboardDevicePaste {
            clipboard_item_id: item_id,
            plain_text_only: false,
        };
        let pasted = answer_with(
            &desk_store,
            &sync,
            &offline(),
            &fake,
            &Envelope::new(MessageId(2), &paste).unwrap(),
        )
        .await
        .unwrap()
        .unwrap()
        .unwrap();
        assert_eq!(pasted.kind, ClipboardDevicePasted::TYPE);
        assert_eq!(
            fake.0.lock().unwrap().as_deref(),
            Some("the grocery code 8812")
        );
    }

    /// The whole chain for an image: a phone's copy and its bytes go to the real
    /// server; the desktop folds the copy, and a paste fetches the bytes and puts
    /// the image on the system clipboard.
    #[cfg(desktop)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_phone_image_copy_is_fetched_and_pasted_on_the_desktop() {
        use crate::discovery::joined::SmtpSink;
        use heem_protocol::MessageId;
        use heem_protocol::clipboard::ClipboardDeviceHistory;
        use heem_protocol::sync::Change;
        use heem_server::{ServerConfig, start};

        let data = tempfile::tempdir().unwrap();
        let mut config = ServerConfig::new(data.path());
        config.https_port = 0;
        config.http_port = 0;
        config.announce_on_mdns = false;
        let server = start(config).await.expect("the server starts");
        let sink = SmtpSink::start().await;
        let address = format!("127.0.0.1:{}", server.https_addr.port());
        let key = server.server_key_fingerprint.clone();

        let (_phone_ui, phone_store, phone, _phone_dir) =
            device(&address, &key, &sink, "Phone", true).await;
        let (_desk_ui, desk_store, _desk, _desk_dir) =
            device(&address, &key, &sink, "Desk", false).await;
        let person = phone
            .person
            .clone()
            .expect("a personal device has a person");

        // The phone copies an image: the event says what the bytes are.
        let png_bytes =
            crate::clipboard_contents::png_from_rgba(1, 2, &[1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        let item_id = ClipboardItemId("phone-image-1".to_owned());
        let mut copied = heem_core::clipboard::copied_event(
            item_id.clone(),
            Some("Image"),
            None,
            None,
            phone.device.clone(),
            Timestamp(10),
            false,
        );
        copied.content_kind = "image".to_owned();
        copied.content = Some(heem_protocol::clipboard::ClipboardContent {
            media_type: "image/png".to_owned(),
            file_name: None,
            size_bytes: png_bytes.len() as u64,
            content_sha256: crate::clipboard_contents::sha256_hex(&png_bytes),
        });
        SyncClient::new(phone_store.sync_stores())
            .change(Change {
                change: heem_protocol::ids::ChangeId("clipboard-chain-image".to_owned()),
                log: LogId::Person(person),
                record_key: Some(heem_core::clipboard::clipboard_record_key(&item_id)),
                based_on: None,
                kind: CLIPBOARD_COPIED.to_owned(),
                data: serde_json::to_value(&copied).unwrap(),
            })
            .await
            .unwrap();

        // The bytes follow once the server has recorded the copy.
        let phone_connection = connection_of(&phone_store, &address, &key);
        let fetcher = crate::figures::SnapshotFetcher::new(&phone_connection().unwrap()).unwrap();
        let mut uploaded = false;
        for _ in 0..100 {
            if fetcher
                .put_clipboard_content(&item_id.0, "image/png", png_bytes.clone())
                .await
                .is_ok()
            {
                uploaded = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(uploaded, "the server took the bytes");

        // The desktop reads its history: the image is there, its bytes are not.
        let desk_connection = connection_of(&desk_store, &address, &key);
        let sync = SyncClient::new(desk_store.sync_stores());
        let system_clipboard = heem_core::clipboard::memory::MemorySystemClipboard::default();
        let read = ClipboardDeviceHistoryRead {
            query: None,
            limit: 10,
        };
        let mut history = ClipboardDeviceHistory {
            clipboard_items: vec![],
        };
        for _ in 0..100 {
            let answered = answer_with(
                &desk_store,
                &sync,
                &desk_connection,
                &system_clipboard,
                &Envelope::new(MessageId(1), &read).unwrap(),
            )
            .await
            .unwrap()
            .unwrap()
            .unwrap();
            history = serde_json::from_value(answered.body).unwrap();
            if !history.clipboard_items.is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert_eq!(history.clipboard_items.len(), 1);
        assert_eq!(history.clipboard_items[0].content_kind, "image");
        assert!(!history.clipboard_items[0].content_on_device);

        // A paste fetches the bytes, checks them and puts the image on the clipboard.
        let paste = ClipboardDevicePaste {
            clipboard_item_id: item_id,
            plain_text_only: false,
        };
        answer_with(
            &desk_store,
            &sync,
            &desk_connection,
            &system_clipboard,
            &Envelope::new(MessageId(2), &paste).unwrap(),
        )
        .await
        .unwrap()
        .unwrap()
        .unwrap();
        assert_eq!(system_clipboard.written_image(), Some(png_bytes));
        let kept = device::read(&*desk_store, &read).unwrap();
        assert!(kept.clipboard_items[0].content_on_device);
    }

    #[test]
    fn folded_clipboard_events_are_found_pinned_and_deleted_ones_are_gone() {
        let directory = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(directory.path().join("device.db")).unwrap();
        let events = [
            event(
                1,
                CLIPBOARD_COPIED,
                copied("a", "the quarterly invoice number 4471", 10),
            ),
            event(2, CLIPBOARD_COPIED, copied("b", "hello there", 20)),
            event(
                3,
                CLIPBOARD_PINNED,
                json!({"clipboard_item_id": "a", "pinned": true}),
            ),
            event(4, CLIPBOARD_DELETED, json!({"clipboard_item_id": "b"})),
            event(5, CLIPBOARD_COPIED, copied("c", "second note", 30)),
        ];
        for event in &events {
            device::fold_event(&store, None, event).unwrap();
        }
        let found = device::read(
            &store,
            &ClipboardDeviceHistoryRead {
                query: Some("invoice".to_owned()),
                limit: 10,
            },
        )
        .unwrap();
        assert_eq!(found.clipboard_items.len(), 1);
        assert!(found.clipboard_items[0].pinned);
        let all = device::read(
            &store,
            &ClipboardDeviceHistoryRead {
                query: None,
                limit: 10,
            },
        )
        .unwrap();
        let ids: Vec<_> = all
            .clipboard_items
            .iter()
            .map(|item| item.clipboard_item_id.0.as_str())
            .collect();
        assert_eq!(ids, ["c", "a"]);
    }
}
