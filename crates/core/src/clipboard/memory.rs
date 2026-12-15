//! In-memory clipboard ports, for tests.

use std::path::PathBuf;
use std::sync::Mutex;

use heem_protocol::clipboard::{
    ClipboardCopied, ClipboardHistoryLimit, ClipboardItemId, ClipboardItemSummary,
};
use heem_protocol::ids::Timestamp;

use super::device::{DeviceClipboardHistory, SystemClipboard};
use crate::ports::PortError;

#[derive(Debug)]
struct Entry {
    summary: ClipboardItemSummary,
    pinned_at: Option<Timestamp>,
    arrived_at: Option<Timestamp>,
}

/// A device history that lives in memory.
#[derive(Debug, Default)]
pub struct MemoryClipboardHistory {
    entries: Mutex<Vec<Entry>>,
    history_limit: Mutex<ClipboardHistoryLimit>,
}

impl MemoryClipboardHistory {
    /// The history limit the server last announced.
    pub fn history_limit(&self) -> ClipboardHistoryLimit {
        *self.history_limit.lock().unwrap()
    }

    /// When the item was sent to this device, if it was.
    pub fn arrived_at(&self, clipboard_item_id: &ClipboardItemId) -> Option<Timestamp> {
        let entries = self.entries.lock().unwrap();
        entries
            .iter()
            .find(|entry| entry.summary.clipboard_item_id == *clipboard_item_id)
            .and_then(|entry| entry.arrived_at)
    }
}

impl DeviceClipboardHistory for MemoryClipboardHistory {
    fn upsert_copied(&self, copied: &ClipboardCopied) -> Result<(), PortError> {
        let mut entries = self.entries.lock().unwrap();
        if entries
            .iter()
            .any(|entry| entry.summary.clipboard_item_id == copied.clipboard_item_id)
        {
            return Ok(());
        }
        entries.push(Entry {
            summary: ClipboardItemSummary {
                clipboard_item_id: copied.clipboard_item_id.clone(),
                content_kind: copied.content_kind.clone(),
                plain_text: copied.plain_text.clone(),
                content: copied.content.clone(),
                content_on_device: false,
                arrived_at: None,
                cleaned_html: copied.cleaned_html.clone(),
                source_app_name: copied.source_app_name.clone(),
                source_device_id: copied.source_device_id.clone(),
                copied_at: copied.copied_at,
                pinned: false,
                from_password_manager: copied.from_password_manager,
                local_only: false,
            },
            pinned_at: None,
            arrived_at: None,
        });
        Ok(())
    }

    fn set_pinned(
        &self,
        clipboard_item_id: &ClipboardItemId,
        pinned: bool,
        at: Timestamp,
    ) -> Result<(), PortError> {
        let mut entries = self.entries.lock().unwrap();
        if let Some(entry) = entries
            .iter_mut()
            .find(|entry| entry.summary.clipboard_item_id == *clipboard_item_id)
        {
            entry.summary.pinned = pinned;
            entry.pinned_at = pinned.then_some(at);
        }
        Ok(())
    }

    fn delete(&self, clipboard_item_id: &ClipboardItemId) -> Result<(), PortError> {
        self.entries
            .lock()
            .unwrap()
            .retain(|entry| entry.summary.clipboard_item_id != *clipboard_item_id);
        Ok(())
    }

    fn mark_arrived(
        &self,
        clipboard_item_id: &ClipboardItemId,
        at: Timestamp,
    ) -> Result<(), PortError> {
        let mut entries = self.entries.lock().unwrap();
        if let Some(entry) = entries
            .iter_mut()
            .find(|entry| entry.summary.clipboard_item_id == *clipboard_item_id)
        {
            entry.arrived_at = Some(at);
        }
        Ok(())
    }

    fn set_history_limit(&self, history_limit: ClipboardHistoryLimit) -> Result<(), PortError> {
        *self.history_limit.lock().unwrap() = history_limit;
        Ok(())
    }

    fn list(
        &self,
        query: Option<&str>,
        limit: u32,
    ) -> Result<Vec<ClipboardItemSummary>, PortError> {
        let entries = self.entries.lock().unwrap();
        let query = query.map(str::trim).filter(|query| !query.is_empty());
        let mut found: Vec<&Entry> = entries
            .iter()
            .filter(|entry| query.is_none_or(|query| entry.summary.plain_text.contains(query)))
            .collect();
        found.sort_by(|a, b| {
            b.summary
                .copied_at
                .0
                .cmp(&a.summary.copied_at.0)
                .then_with(|| {
                    b.summary
                        .clipboard_item_id
                        .0
                        .cmp(&a.summary.clipboard_item_id.0)
                })
        });
        Ok(found
            .into_iter()
            .take(limit as usize)
            .map(|entry| entry.summary.clone())
            .collect())
    }

    fn get(
        &self,
        clipboard_item_id: &ClipboardItemId,
    ) -> Result<Option<ClipboardItemSummary>, PortError> {
        let entries = self.entries.lock().unwrap();
        Ok(entries
            .iter()
            .find(|entry| entry.summary.clipboard_item_id == *clipboard_item_id)
            .map(|entry| entry.summary.clone()))
    }
}

/// A system clipboard that keeps what was written to it.
#[derive(Debug, Default)]
pub struct MemorySystemClipboard {
    written: Mutex<Option<(String, Option<String>)>>,
    written_image: Mutex<Option<Vec<u8>>>,
    written_files: Mutex<Option<Vec<PathBuf>>>,
}

impl MemorySystemClipboard {
    /// The PNG bytes of the last image written, if any.
    pub fn written_image(&self) -> Option<Vec<u8>> {
        self.written_image.lock().unwrap().clone()
    }

    /// The paths of the last file list written, if any.
    pub fn written_files(&self) -> Option<Vec<PathBuf>> {
        self.written_files.lock().unwrap().clone()
    }

    /// The last text and html written, if any.
    pub fn written(&self) -> Option<(String, Option<String>)> {
        self.written.lock().unwrap().clone()
    }
}

impl SystemClipboard for MemorySystemClipboard {
    fn write(&self, plain_text: &str, html: Option<&str>) -> Result<(), PortError> {
        *self.written.lock().unwrap() = Some((plain_text.to_owned(), html.map(str::to_owned)));
        Ok(())
    }

    fn write_image(&self, png_bytes: &[u8]) -> Result<(), PortError> {
        *self.written_image.lock().unwrap() = Some(png_bytes.to_vec());
        Ok(())
    }

    fn write_files(&self, paths: &[PathBuf]) -> Result<(), PortError> {
        *self.written_files.lock().unwrap() = Some(paths.to_vec());
        Ok(())
    }
}
