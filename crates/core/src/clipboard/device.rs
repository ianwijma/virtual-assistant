//! The device's side of the clipboard history: the ports it keeps its history in and
//! writes the system clipboard with, and the functions that fold the person's
//! `clipboard.*` events into it, read it and paste from it.

use std::path::PathBuf;

use heem_protocol::clipboard::{
    CLIPBOARD_COPIED, CLIPBOARD_DELETED, CLIPBOARD_HISTORY_LIMIT_CHANGED, CLIPBOARD_PINNED,
    CLIPBOARD_SENT, ClipboardCopied, ClipboardDeleted, ClipboardDeviceHistory,
    ClipboardDeviceHistoryRead, ClipboardDevicePaste, ClipboardDevicePasted, ClipboardHistoryLimit,
    ClipboardHistoryLimitChanged, ClipboardItemId, ClipboardItemSummary, ClipboardPinned,
    ClipboardSent,
};
use heem_protocol::ids::{DeviceId, Timestamp};
use heem_protocol::sync::LogEvent;

use crate::ports::PortError;

/// The device's own index of the copy history.
pub trait DeviceClipboardHistory {
    /// Keep a copied item. An item with the same id stays as it is.
    fn upsert_copied(&self, copied: &ClipboardCopied) -> Result<(), PortError>;
    /// Pin or unpin an item, at the time of the event. An unknown id is ignored.
    fn set_pinned(
        &self,
        clipboard_item_id: &ClipboardItemId,
        pinned: bool,
        at: Timestamp,
    ) -> Result<(), PortError>;
    /// Remove an item and its pin.
    fn delete(&self, clipboard_item_id: &ClipboardItemId) -> Result<(), PortError>;
    /// Mark an item as sent to this device, at the time it was sent.
    fn mark_arrived(
        &self,
        clipboard_item_id: &ClipboardItemId,
        at: Timestamp,
    ) -> Result<(), PortError>;
    /// Keep the household's history limit, as the server last announced it.
    fn set_history_limit(&self, history_limit: ClipboardHistoryLimit) -> Result<(), PortError>;
    /// The items, newest first, and for the same moment by item id. A query keeps
    /// the items whose text holds it.
    fn list(&self, query: Option<&str>, limit: u32)
    -> Result<Vec<ClipboardItemSummary>, PortError>;
    /// One item by its id.
    fn get(
        &self,
        clipboard_item_id: &ClipboardItemId,
    ) -> Result<Option<ClipboardItemSummary>, PortError>;
}

/// The system clipboard of the device.
pub trait SystemClipboard {
    /// Put the text on the clipboard, with the html as an alternative when there is one.
    fn write(&self, plain_text: &str, html: Option<&str>) -> Result<(), PortError>;
    /// Put an image on the clipboard. The bytes are a PNG file.
    fn write_image(&self, png_bytes: &[u8]) -> Result<(), PortError>;
    /// Put a list of files on the clipboard, as a file manager does when it copies them.
    fn write_files(&self, paths: &[PathBuf]) -> Result<(), PortError>;
    /// Put a secret text, such as a login code, on the clipboard, marked as a
    /// password manager marks its copy so no clipboard history keeps it. A
    /// clipboard that has no such mark, as in tests, writes the plain text.
    fn write_secret(&self, plain_text: &str) -> Result<(), PortError> {
        self.write(plain_text, None)
    }
}

/// Apply one event of the person's log. Events that are not clipboard events, or
/// whose payload does not read, are left alone. `this_device_id` is the device that
/// folds: a `clipboard.sent` to it marks the item as arrived.
pub fn fold_event(
    history: &dyn DeviceClipboardHistory,
    this_device_id: Option<&DeviceId>,
    event: &LogEvent,
) -> Result<(), PortError> {
    match event.kind.as_str() {
        CLIPBOARD_COPIED => {
            if let Ok(copied) = serde_json::from_value::<ClipboardCopied>(event.data.clone()) {
                history.upsert_copied(&copied)?;
            }
        }
        CLIPBOARD_PINNED => {
            if let Ok(change) = serde_json::from_value::<ClipboardPinned>(event.data.clone()) {
                history.set_pinned(&change.clipboard_item_id, change.pinned, event.at)?;
            }
        }
        CLIPBOARD_DELETED => {
            if let Ok(gone) = serde_json::from_value::<ClipboardDeleted>(event.data.clone()) {
                history.delete(&gone.clipboard_item_id)?;
            }
        }
        CLIPBOARD_SENT => {
            if let Ok(sent) = serde_json::from_value::<ClipboardSent>(event.data.clone())
                && Some(&sent.to_device_id) == this_device_id
            {
                history.mark_arrived(&sent.clipboard_item_id, sent.sent_at)?;
            }
        }
        CLIPBOARD_HISTORY_LIMIT_CHANGED => {
            if let Ok(changed) =
                serde_json::from_value::<ClipboardHistoryLimitChanged>(event.data.clone())
            {
                history.set_history_limit(changed.history_limit)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// The history the launcher shows: newest first, filtered by the query.
pub fn read(
    history: &dyn DeviceClipboardHistory,
    request: &ClipboardDeviceHistoryRead,
) -> Result<ClipboardDeviceHistory, PortError> {
    Ok(ClipboardDeviceHistory {
        clipboard_items: history.list(request.query.as_deref(), request.limit)?,
    })
}

/// Put an item on the system clipboard: its html with the text as the plain
/// alternative, or the text alone.
pub fn paste(
    history: &dyn DeviceClipboardHistory,
    system_clipboard: &dyn SystemClipboard,
    request: &ClipboardDevicePaste,
) -> Result<ClipboardDevicePasted, PortError> {
    let item = history
        .get(&request.clipboard_item_id)?
        .ok_or_else(|| PortError::other("clipboard item not found"))?;
    system_clipboard.write(&item.plain_text, item.cleaned_html.as_deref())?;
    Ok(ClipboardDevicePasted {
        clipboard_item_id: request.clipboard_item_id.clone(),
    })
}
