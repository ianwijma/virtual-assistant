//! The system clipboard: a thread that polls it and pushes what was copied into
//! the person's log, and the write of a pasted item. One `arboard` handle is
//! shared, so what a paste puts on the clipboard stays served.
//!
//! A desktop only: a phone cannot read the clipboard in the background.

use std::sync::{Mutex, MutexGuard};

#[cfg(desktop)]
use std::sync::Arc;
#[cfg(desktop)]
use std::time::Duration;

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

/// The largest serialized `ClipboardCopied` that is queued for sync: half of the
/// WebSocket frame limit (16 MiB by default in axum and tokio-tungstenite; the
/// server sets none of its own), and far below the design's 50 MB.
#[cfg(desktop)]
const MAX_SYNCED_COPY_BYTES: usize = 8 * 1024 * 1024;

/// The text a paste put on the clipboard last. The watcher does not take it as
/// a new copy.
static LAST_PASTED_TEXT: Mutex<Option<String>> = Mutex::new(None);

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

/// What is on the system clipboard now: its text and its html.
#[cfg(desktop)]
fn read_system() -> Option<(Option<String>, Option<String>)> {
    let mut guard = lock(&SYSTEM_CLIPBOARD);
    if guard.is_none() {
        *guard = arboard::Clipboard::new().ok();
    }
    let clipboard = guard.as_mut()?;
    let text = clipboard.get_text().ok().filter(|text| !text.is_empty());
    let html = clipboard.get().html().ok().filter(|html| !html.is_empty());
    Some((text, html))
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
pub fn start(store: Arc<DeviceStore>) {
    let spawned = std::thread::Builder::new()
        .name("clipboard-watch".to_owned())
        .spawn(move || {
            let mut seen: Option<(Option<String>, Option<String>)> = read_system();
            loop {
                std::thread::sleep(POLL_EVERY);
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

/// Keep a copy in the device's history and queue it for the person's log.
#[cfg(desktop)]
fn keep_copy(
    store: &Arc<DeviceStore>,
    current: &(Option<String>, Option<String>),
) -> Result<(), heem_core::ports::PortError> {
    let (text, html) = current;
    // What a paste put there is not a new copy. Once the clipboard holds
    // something else, or is empty, the marker is cleared, so copying that text by hand later counts.
    {
        let mut pasted = lock(&LAST_PASTED_TEXT);
        if text.is_none() && html.is_none() {
            *pasted = None;
            return Ok(());
        }
        // Compare the text, and the html when there is no text.
        if pasted.is_some() && (*text == *pasted || (text.is_none() && *html == *pasted)) {
            return Ok(());
        }
        *pasted = None;
    }
    // Read before the sign-in, so a sign-out in between makes the write below do nothing.
    let generation = store.reset_generation();
    let (Some(person), Some(kept)) = (store.signed_in_person()?, store.signed_in_generation()?)
    else {
        return Ok(());
    };
    let item_id = ClipboardItemId(uuid::Uuid::new_v4().to_string());
    let copied = heem_core::clipboard::copied_event(
        item_id.clone(),
        text.as_deref(),
        html.as_deref(),
        None,
        DeviceId(kept.device.0),
        now(),
        false,
    );
    if copied.plain_text.is_empty() {
        return Ok(());
    }
    let change = copy_change(person, &item_id, &copied)?;
    if too_large_to_sync(&change) {
        // Kept in the local history only: the relay would retry the oversized push forever.
        store.capture_local_clipboard_copy(
            generation,
            &crate::device_clipboard::stored_item(&copied),
        )?;
        return Ok(());
    }
    // The relay pushes the outbox about once a second while connected.
    store.capture_clipboard_copy(
        generation,
        &crate::device_clipboard::stored_item(&copied),
        &change,
    )?;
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
