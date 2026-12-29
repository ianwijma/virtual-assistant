//! The device's copy of the clipboard history: the saved `clipboard.*` events of
//! the person's log are folded into the `device_clipboard_*` tables and read back
//! for the page, which pins, deletes, sends and previews the items. The fold and
//! the read are the core's (`heem_core::clipboard::device`). What needs the
//! system clipboard or a program is the host's.
//!
//! The fold takes only the events after each log's applied position, in one
//! transaction with the new position, so it is safe to run again at any time.

use base64::Engine as _;
use heem_bridge::relay::DeviceCopyReply;
use heem_core::clipboard::device;
use heem_core::ports::PortError;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::sync::SyncClient;
use heem_protocol::Envelope;
use heem_protocol::clipboard::{
    CLIPBOARD_DELETED, CLIPBOARD_EVENT_PREFIX, CLIPBOARD_PINNED, CLIPBOARD_SENT, ClipboardDeleted,
    ClipboardDeviceActionDone, ClipboardDeviceDelete, ClipboardDeviceHistoryRead,
    ClipboardDevicePin, ClipboardDevicePreview, ClipboardDevicePreviewRead, ClipboardDeviceSend,
    ClipboardItemId, ClipboardPinned, ClipboardSent,
};
use heem_protocol::ids::{ChangeId, LogId, Seq};
use heem_protocol::sync::{Change, LogEvent};
use sha2::{Digest, Sha256};

use crate::host::{HomeFiles, Host};
use crate::once_stored;
use crate::storage::clipboard::{ClipboardEffect, StoredClipboardRow};
use crate::storage::{DeviceStore, now};

/// The SHA-256 of bytes, in lower-case hex.
pub fn sha256_hex(content_bytes: &[u8]) -> String {
    Sha256::digest(content_bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Queue a change in the person's log for an item and apply what it does here.
/// False when the item stays on this device and nothing was queued.
async fn queue_action<T: serde::Serialize>(
    store: &DeviceStore,
    clipboard_item_id: &ClipboardItemId,
    kind: &str,
    payload: &T,
    effect: ClipboardEffect,
) -> Result<bool, PortError> {
    // Read before the sign-in, so a sign-out in between makes the write do nothing.
    let generation = store.reset_generation();
    let person = store
        .signed_in_person()?
        .ok_or_else(|| PortError::other("not signed in"))?;
    let change = Change {
        change: ChangeId(format!("clipboard-{}", uuid::Uuid::new_v4())),
        log: LogId::Person(person),
        record_key: Some(heem_core::clipboard::clipboard_record_key(
            clipboard_item_id,
        )),
        based_on: None,
        creates_record: false,
        kind: kind.to_owned(),
        data: serde_json::to_value(payload)
            .map_err(|error| PortError::other(format!("clipboard event: {error}")))?,
    };
    let queued = store.capture_clipboard_action(generation, &effect, &change, &clipboard_item_id.0);
    once_stored(store, queued).await
}

fn done(clipboard_item_id: &ClipboardItemId, action_name: &str) -> Option<DeviceCopyReply> {
    DeviceCopyReply::of(&ClipboardDeviceActionDone {
        clipboard_item_id: clipboard_item_id.clone(),
        action_name: action_name.to_owned(),
    })
}

/// Answer the page's clipboard messages. `None`: not a clipboard message.
pub(crate) async fn answer(
    store: &DeviceStore,
    sync: &SyncClient,
    host: &dyn Host,
    message: &Envelope,
) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceHistoryRead>() {
        // Events saved by an earlier run are folded in before the read. When
        // that fails, the rows that stand are answered.
        if let Err(error) = fold_saved(store, sync).await {
            eprintln!("heem: could not take in the saved clipboard events: {error}");
        }
        let history = device::read(store, &request);
        return Some(history.map(|history| DeviceCopyReply::of(&history)));
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDevicePin>() {
        let effect = if request.pinned {
            ClipboardEffect::Pin {
                pinned_at_ms: now().0,
            }
        } else {
            ClipboardEffect::Unpin
        };
        let item_id = &request.clipboard_item_id;
        let payload = ClipboardPinned {
            clipboard_item_id: item_id.clone(),
            pinned: request.pinned,
        };
        let queued = queue_action(store, item_id, CLIPBOARD_PINNED, &payload, effect).await;
        return Some(queued.map(|_| done(item_id, "pin")));
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceDelete>() {
        let item_id = &request.clipboard_item_id;
        let payload = ClipboardDeleted {
            clipboard_item_id: item_id.clone(),
        };
        let effect = ClipboardEffect::Delete;
        let queued = queue_action(store, item_id, CLIPBOARD_DELETED, &payload, effect).await;
        return Some(queued.map(|_| done(item_id, "delete")));
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDeviceSend>() {
        let item_id = &request.clipboard_item_id;
        let payload = ClipboardSent {
            clipboard_item_id: item_id.clone(),
            to_device_id: request.to_device_id.clone(),
            // The server fills in the sending device.
            sending_device_id: None,
            sent_at: now(),
        };
        let effect = ClipboardEffect::Nothing;
        let sent = queue_action(store, item_id, CLIPBOARD_SENT, &payload, effect).await;
        return Some(match sent {
            Ok(true) => Ok(done(item_id, "send")),
            Ok(false) => Err(PortError::other("this item stays on this device")),
            Err(error) => Err(error),
        });
    }
    if let Some(Ok(request)) = message.decode::<ClipboardDevicePreviewRead>() {
        let image_data_url = preview_item(store, host, &request.clipboard_item_id).await;
        return Some(image_data_url.map(|image_data_url| {
            DeviceCopyReply::of(&ClipboardDevicePreview {
                clipboard_item_id: request.clipboard_item_id.clone(),
                image_data_url,
            })
        }));
    }
    host.answer_system_clipboard(store, message).await
}

/// The biggest image the preview sends to the page.
const MAX_PREVIEW_BYTES: usize = 8_000_000;

/// An image item as a data URL. `None` for anything else, or for a very big image.
async fn preview_item(
    store: &DeviceStore,
    host: &dyn Host,
    clipboard_item_id: &ClipboardItemId,
) -> Result<Option<String>, PortError> {
    let row = store
        .clipboard_item(&clipboard_item_id.0)?
        .ok_or_else(|| PortError::other("clipboard item not found"))?;
    let Some(content) = &row.item.content else {
        return Ok(None);
    };
    if row.item.content_kind != "image" || !content.media_type.starts_with("image/") {
        return Ok(None);
    }
    let generation = store.reset_generation();
    let kept = match &content.local_file_name {
        Some(name) => store.clipboard_content_bytes(name).await?,
        None => None,
    };
    let content_bytes = match kept {
        Some(content_bytes) => content_bytes,
        None => {
            let files = host
                .home_files()?
                .ok_or_else(|| PortError::unavailable("not connected"))?;
            fetch_clipboard_content(store, &*files, &row).await?
        }
    };
    // Home may have removed the device while it was fetched.
    store.may_still_hand_out(generation)?;
    if content_bytes.len() > MAX_PREVIEW_BYTES {
        return Ok(None);
    }
    Ok(Some(format!(
        "data:{};base64,{}",
        content.media_type,
        base64::engine::general_purpose::STANDARD.encode(content_bytes)
    )))
}

/// The bytes of an item that are not on this device: fetched from home and
/// kept. They must match the item's SHA-256.
pub async fn fetch_clipboard_content(
    store: &DeviceStore,
    files: &dyn HomeFiles,
    row: &StoredClipboardRow,
) -> Result<Vec<u8>, PortError> {
    let id = &row.item.clipboard_item_id;
    let content = row
        .item
        .content
        .as_ref()
        .ok_or_else(|| PortError::other("clipboard item has no content"))?;
    // Read before the fetch: a sign-out during it must not get the bytes kept.
    let generation = store.reset_generation();
    let content_bytes = files
        .clipboard_content(id)
        .await?
        .ok_or_else(|| PortError::unavailable("the content is not on the server yet"))?;
    if sha256_hex(&content_bytes) != content.content_sha256 {
        return Err(PortError::other(
            "clipboard content does not match its hash",
        ));
    }
    let kept = store.keep_clipboard_content_bytes(id, &content_bytes, generation);
    if !kept.await? {
        return Err(PortError::other("clipboard item is gone"));
    }
    Ok(content_bytes)
}

/// Take the saved clipboard events of the person's log that come after the
/// applied position into the tables. Each log's batch is written in one
/// transaction with its new position, only when no reset happened since the
/// start. True when a clipboard event was folded.
pub(crate) async fn fold_saved(store: &DeviceStore, sync: &SyncClient) -> Result<bool, PortError> {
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
    if folded {
        store.saved().await?;
    }
    Ok(folded)
}

#[cfg(test)]
mod tests {
    use heem_protocol::clipboard::{CLIPBOARD_COPIED, ClipboardCopied};
    use heem_protocol::ids::{DeviceId, Timestamp};
    use serde_json::json;

    use super::*;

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
