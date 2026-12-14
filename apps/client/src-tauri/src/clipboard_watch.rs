//! The system clipboard: a thread that polls it and pushes what was copied into
//! the person's log, and the write of a pasted item. One `arboard` handle is
//! shared, so what a paste puts on the clipboard stays served.
//!
//! A desktop only: a phone cannot read the clipboard in the background.

use std::sync::{Mutex, MutexGuard};

#[cfg(desktop)]
use std::sync::Arc;
#[cfg(desktop)]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(desktop)]
use std::time::Duration;

#[cfg(desktop)]
use crate::clipboard_contents::Captured;
#[cfg(desktop)]
use crate::figures::ConnectionSource;
#[cfg(desktop)]
use crate::storage::clipboard::StoredClipboardContent;

#[cfg(desktop)]
use heem_protocol::clipboard::{CLIPBOARD_COPIED, ClipboardItemId};
#[cfg(desktop)]
use heem_protocol::ids::{ChangeId, DeviceId, LogId, Timestamp};
#[cfg(desktop)]
use heem_protocol::sync::Change;

#[cfg(desktop)]
use crate::storage::DeviceStore;

/// How often the system clipboard is looked at.
#[cfg(desktop)]
const POLL_EVERY: Duration = Duration::from_millis(750);

/// The bytes of image and file copies are sent about every 4 seconds.
#[cfg(desktop)]
const UPLOAD_EVERY_TICKS: u64 = 5;

/// Local-only rows past the history limit are removed about every minute.
#[cfg(desktop)]
const PRUNE_EVERY_TICKS: u64 = 80;

/// The largest serialized `ClipboardCopied` that is queued for sync: half of the
/// WebSocket frame limit (16 MiB by default in axum and tokio-tungstenite; the
/// server sets none of its own), and far below the design's 50 MB.
#[cfg(desktop)]
const MAX_SYNCED_COPY_BYTES: usize = 8 * 1024 * 1024;

/// The text a paste put on the clipboard last. The watcher does not take it as
/// a new copy.
static LAST_PASTED_TEXT: Mutex<Option<String>> = Mutex::new(None);

/// What a paste of an image or a file put on the clipboard last: the hash of the
/// image's pixels, or the path of the file. The watcher does not take it as a new copy.
#[cfg(desktop)]
static LAST_PASTED_CONTENT: Mutex<Option<String>> = Mutex::new(None);

#[cfg(desktop)]
static SYSTEM_CLIPBOARD: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// Put text, and its html when there is any, on the system clipboard.
#[cfg(desktop)]
pub fn write_to_system(plain_text: &str, html: Option<&str>) -> Result<(), String> {
    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
    }
    let clipboard = guard.as_mut().ok_or("no system clipboard")?;
    match html {
        Some(html) => clipboard.set().html(html, Some(plain_text)),
        None => clipboard.set_text(plain_text.to_owned()),
    }
    .map_err(|error| error.to_string())?;
    *lock(&LAST_PASTED_TEXT) = Some(plain_text.to_owned());
    Ok(())
}

/// A phone has no clipboard to write from the device's own side.
#[cfg(not(desktop))]
pub fn write_to_system(_plain_text: &str, _html: Option<&str>) -> Result<(), String> {
    Err("the system clipboard is not available here".to_owned())
}

/// Put an image, as PNG or JPEG bytes, on the system clipboard.
#[cfg(desktop)]
pub fn write_image_to_system(image_bytes: &[u8]) -> Result<(), String> {
    let (width, height, rgba) = crate::clipboard_contents::rgba_from_image(image_bytes)
        .map_err(|error| error.to_string())?;
    let signature = crate::clipboard_contents::sha256_hex(&rgba);
    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
    }
    let clipboard = guard.as_mut().ok_or("no system clipboard")?;
    clipboard
        .set_image(arboard::ImageData {
            width,
            height,
            bytes: rgba.into(),
        })
        .map_err(|error| error.to_string())?;
    *lock(&LAST_PASTED_CONTENT) = Some(signature);
    Ok(())
}

/// Put a list of files on the system clipboard, as a file manager does.
#[cfg(desktop)]
pub fn write_files_to_system(paths: &[std::path::PathBuf]) -> Result<(), String> {
    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = Some(arboard::Clipboard::new().map_err(|error| error.to_string())?);
    }
    let clipboard = guard.as_mut().ok_or("no system clipboard")?;
    clipboard
        .set()
        .file_list(paths)
        .map_err(|error| error.to_string())?;
    *lock(&LAST_PASTED_CONTENT) = paths
        .first()
        .map(|path| path.to_string_lossy().into_owned());
    Ok(())
}

#[cfg(not(desktop))]
pub fn write_image_to_system(_png_bytes: &[u8]) -> Result<(), String> {
    Err("the system clipboard is not available here".to_owned())
}

#[cfg(not(desktop))]
pub fn write_files_to_system(_paths: &[std::path::PathBuf]) -> Result<(), String> {
    Err("the system clipboard is not available here".to_owned())
}

/// What is on the system clipboard now.
#[cfg(desktop)]
#[derive(Clone, PartialEq)]
enum SystemCopy {
    Text {
        text: Option<String>,
        html: Option<String>,
    },
    Image {
        width: usize,
        height: usize,
        rgba: Vec<u8>,
    },
    /// The first regular file of a copied file list.
    File(std::path::PathBuf),
}

/// What is on the system clipboard now: a file, else text and html, else an image.
#[cfg(desktop)]
fn read_system() -> Option<SystemCopy> {
    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = arboard::Clipboard::new().ok();
    }
    let clipboard = guard.as_mut()?;
    if let Some(file) = clipboard
        .get()
        .file_list()
        .ok()
        .and_then(|files| files.into_iter().find(|file| file.is_file()))
    {
        return Some(SystemCopy::File(file));
    }
    let text = clipboard.get_text().ok().filter(|text| !text.is_empty());
    let html = clipboard.get().html().ok().filter(|html| !html.is_empty());
    if text.is_none()
        && html.is_none()
        && let Ok(image) = clipboard.get_image()
    {
        return Some(SystemCopy::Image {
            width: image.width,
            height: image.height,
            rgba: image.bytes.into_owned(),
        });
    }
    Some(SystemCopy::Text { text, html })
}

#[cfg(desktop)]
fn now() -> Timestamp {
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    Timestamp(i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
}

/// Start the watcher thread. It does nothing while no person is signed in on
/// this device, and what was on the clipboard before it started is not taken.
#[cfg(desktop)]
pub fn start(store: Arc<DeviceStore>, connection: ConnectionSource) {
    let spawned = std::thread::Builder::new()
        .name("clipboard-watch".to_owned())
        .spawn(move || {
            let mut seen: Option<SystemCopy> = read_system();
            let uploading = Arc::new(AtomicBool::new(false));
            let mut tick: u64 = 0;
            loop {
                std::thread::sleep(POLL_EVERY);
                tick += 1;
                if tick.is_multiple_of(UPLOAD_EVERY_TICKS) {
                    upload_in_background(&store, &connection, &uploading);
                }
                if tick.is_multiple_of(PRUNE_EVERY_TICKS) {
                    prune_local_only(&store);
                }
                let Some(current) = read_system() else {
                    continue;
                };
                if seen.as_ref() == Some(&current) {
                    continue;
                }
                seen = Some(current.clone());
                if let Err(error) = keep_copy(&store, &current) {
                    eprintln!("heem: could not keep what was copied: {error}");
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("heem: could not start the clipboard watcher: {error}");
    }
}

/// Send the bytes of the device's own copies to the server, one run at a time.
#[cfg(desktop)]
fn upload_in_background(
    store: &Arc<DeviceStore>,
    connection: &ConnectionSource,
    uploading: &Arc<AtomicBool>,
) {
    if uploading.swap(true, Ordering::SeqCst) {
        return;
    }
    let (store, connection, uploading) = (store.clone(), connection.clone(), uploading.clone());
    tauri::async_runtime::spawn(async move {
        if let Err(error) = crate::clipboard_contents::upload_pending(&store, &connection).await {
            // The next run tries again, for instance when the server is not reachable.
            eprintln!("heem: could not send clipboard content: {error}");
        }
        uploading.store(false, Ordering::SeqCst);
    });
}

/// Remove the rows kept on this device only that the history limit has passed,
/// and the content files that no row names any more.
#[cfg(desktop)]
fn prune_local_only(store: &DeviceStore) {
    if let Err(error) = store.prune_local_only_clipboard_items(now().0) {
        eprintln!("heem: could not prune the clipboard history: {error}");
    }
    store.remove_orphan_clipboard_content_files();
}

/// The text a copy of an image or a file is known by in the pasted-marker: the
/// hash of the pixels, or the path.
#[cfg(desktop)]
fn content_signature(current: &SystemCopy) -> Option<String> {
    match current {
        SystemCopy::Image { rgba, .. } => Some(crate::clipboard_contents::sha256_hex(rgba)),
        SystemCopy::File(path) => Some(path.to_string_lossy().into_owned()),
        SystemCopy::Text { .. } => None,
    }
}

/// Keep a copy in the device's history and queue it for the person's log.
#[cfg(desktop)]
fn keep_copy(
    store: &Arc<DeviceStore>,
    current: &SystemCopy,
) -> Result<(), heem_core::ports::PortError> {
    let (text, html) = match current {
        SystemCopy::Text { text, html } => (text, html),
        _ => (&None, &None),
    };
    // What a paste put there is not a new copy. Once the clipboard holds
    // something else, or is empty, the marker is cleared, so copying that text by hand later counts.
    {
        let signature = content_signature(current);
        let mut pasted_content = lock(&LAST_PASTED_CONTENT);
        if signature.is_some() && *pasted_content == signature {
            return Ok(());
        }
        *pasted_content = None;
    }
    {
        let mut pasted = lock(&LAST_PASTED_TEXT);
        if text.is_none() && html.is_none() {
            *pasted = None;
            if matches!(current, SystemCopy::Text { .. }) {
                return Ok(());
            }
        } else if pasted.is_some() && (*text == *pasted || (text.is_none() && *html == *pasted)) {
            // Compare the text, and the html when there is no text.
            return Ok(());
        } else {
            *pasted = None;
        }
    }
    // Read before the sign-in, so a sign-out in between makes the write below do nothing.
    let generation = store.reset_generation();
    let (Some(person), Some(kept)) = (store.signed_in_person()?, store.signed_in_generation()?)
    else {
        return Ok(());
    };
    let item_id = ClipboardItemId(uuid::Uuid::new_v4().to_string());
    let captured = match current {
        SystemCopy::Text { .. } => None,
        SystemCopy::Image {
            width,
            height,
            rgba,
        } => Some(crate::clipboard_contents::captured_image(
            *width, *height, rgba,
        )?),
        SystemCopy::File(path) => match crate::clipboard_contents::captured_file(path)? {
            Some(captured) => Some(captured),
            None => return Ok(()),
        },
    };
    let (plain_text, content_kind) = match &captured {
        Some(
            Captured::Content {
                plain_text,
                content_kind,
                ..
            }
            | Captured::TooLarge {
                plain_text,
                content_kind,
            },
        ) => (Some(plain_text.as_str()), Some(*content_kind)),
        None => (text.as_deref(), None),
    };
    let mut copied = heem_core::clipboard::copied_event(
        item_id.clone(),
        plain_text,
        if captured.is_some() {
            None
        } else {
            html.as_deref()
        },
        None,
        DeviceId(kept.device.0),
        now(),
        false,
    );
    if copied.plain_text.is_empty() {
        return Ok(());
    }
    // Content over the limit is kept here only, by its name.
    let too_large_content = matches!(captured, Some(Captured::TooLarge { .. }));
    let mut stored = crate::device_clipboard::stored_item(&copied);
    if let Some(content_kind) = content_kind {
        content_kind.clone_into(&mut copied.content_kind);
        content_kind.clone_into(&mut stored.content_kind);
    }
    if let Some(Captured::Content {
        content,
        content_bytes,
        ..
    }) = captured
    {
        // The file first, so an upload never finds a row without its bytes.
        store.write_clipboard_content_file(&item_id.0, &content_bytes)?;
        copied.content = Some(content.clone());
        stored.content = Some(StoredClipboardContent {
            media_type: content.media_type,
            file_name: content.file_name,
            size_bytes: content.size_bytes,
            content_sha256: content.content_sha256,
            local_file_name: Some(item_id.0.clone()),
            uploaded_at_ms: None,
        });
    }
    let change = copy_change(person, &item_id, &copied)?;
    if too_large_content || too_large_to_sync(&change) {
        // Kept in the local history only: the relay would retry the oversized push forever.
        store.capture_local_clipboard_copy(generation, &stored)?;
        return Ok(());
    }
    // The relay pushes the outbox about once a second while connected.
    store.capture_clipboard_copy(generation, &stored, &change)?;
    Ok(())
}

/// Whether a copy's serialized event is too big to push.
#[cfg(desktop)]
fn too_large_to_sync(change: &Change) -> bool {
    serde_json::to_vec(&change.data).map_or(true, |bytes| bytes.len() > MAX_SYNCED_COPY_BYTES)
}

/// The change that sends a copy to the person's log, under the item's record key.
#[cfg(desktop)]
fn copy_change(
    person: heem_protocol::ids::PersonId,
    item_id: &ClipboardItemId,
    copied: &heem_protocol::clipboard::ClipboardCopied,
) -> Result<Change, heem_core::ports::PortError> {
    let data = serde_json::to_value(copied)
        .map_err(|error| heem_core::ports::PortError::other(format!("clipboard event: {error}")))?;
    Ok(Change {
        change: ChangeId(format!("clipboard-{}", uuid::Uuid::new_v4())),
        log: LogId::Person(person),
        record_key: Some(heem_core::clipboard::clipboard_record_key(item_id)),
        based_on: None,
        kind: CLIPBOARD_COPIED.to_owned(),
        data,
    })
}

#[cfg(all(test, desktop))]
mod tests {
    use super::*;
    use heem_protocol::ids::PersonId;

    #[test]
    fn a_huge_copy_is_not_queued_for_sync() {
        let id = ClipboardItemId("big".to_owned());
        let huge = "x".repeat(MAX_SYNCED_COPY_BYTES);
        let copied = heem_core::clipboard::copied_event(
            id.clone(),
            Some(&huge),
            None,
            None,
            DeviceId("d1".to_owned()),
            Timestamp(5),
            false,
        );
        let change = copy_change(PersonId("p1".to_owned()), &id, &copied).unwrap();
        assert!(too_large_to_sync(&change));
    }

    #[test]
    fn a_captured_copy_is_queued_under_the_clipboard_record_key() {
        let id = ClipboardItemId("item-1".to_owned());
        let copied = heem_core::clipboard::copied_event(
            id.clone(),
            Some("hello"),
            None,
            None,
            DeviceId("d1".to_owned()),
            Timestamp(5),
            false,
        );
        let change = copy_change(PersonId("p1".to_owned()), &id, &copied).unwrap();
        assert_eq!(
            change.record_key,
            Some(heem_core::clipboard::clipboard_record_key(&id))
        );
        assert_eq!(change.kind, CLIPBOARD_COPIED);
    }
}
