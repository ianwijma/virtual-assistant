//! Clipboard: the event kinds and payloads of the copy history, the search on the
//! server, the admin retention setting, and the reads of the device's own copy.
//!
//! The event payloads travel inside `sync.events` as JSON, in the person's private
//! log. They are not messages of their own.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{DeviceId, Timestamp};

/// Something was copied on a device.
pub const CLIPBOARD_COPIED: &str = "clipboard.copied";
/// A copied item was pinned or unpinned.
pub const CLIPBOARD_PINNED: &str = "clipboard.pinned";
/// A copied item was deleted from the history.
pub const CLIPBOARD_DELETED: &str = "clipboard.deleted";
/// A copied item was sent to another device.
pub const CLIPBOARD_SENT: &str = "clipboard.sent";

/// The prefix of every clipboard event kind.
pub const CLIPBOARD_EVENT_PREFIX: &str = "clipboard.";

/// A copied item's id. An opaque string: a UUID the device makes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct ClipboardItemId(pub String);

/// Payload of `clipboard.copied`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardCopied {
    /// The new item.
    pub clipboard_item_id: ClipboardItemId,
    /// `text` or `html`.
    pub content_kind: String,
    /// The text. For html, the text of the page without its tags.
    pub plain_text: String,
    /// The html, cleaned of scripts and remote resources. Only for `html`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cleaned_html: Option<String>,
    /// The name of the app the text was copied from, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source_app_name: Option<String>,
    /// The device it was copied on.
    pub source_device_id: DeviceId,
    /// When it was copied.
    pub copied_at: Timestamp,
    /// The text came from a password manager.
    pub from_password_manager: bool,
}

/// Payload of `clipboard.pinned`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardPinned {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
    /// The item is pinned. False unpins it.
    pub pinned: bool,
}

/// Payload of `clipboard.deleted`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeleted {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
}

/// Payload of `clipboard.sent`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardSent {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
    /// The device it is sent to.
    pub to_device_id: DeviceId,
    /// When it was sent.
    pub sent_at: Timestamp,
}

/// One copied item, as a search or a device read returns it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardItemSummary {
    /// The item's id.
    pub clipboard_item_id: ClipboardItemId,
    /// `text` or `html`.
    pub content_kind: String,
    /// The text.
    pub plain_text: String,
    /// The cleaned html. Only for `html`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cleaned_html: Option<String>,
    /// The name of the app it was copied from, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source_app_name: Option<String>,
    /// The device it was copied on.
    pub source_device_id: DeviceId,
    /// When it was copied.
    pub copied_at: Timestamp,
    /// The item is pinned.
    pub pinned: bool,
}

/// Device to server: search the asking person's own copy history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardSearch {
    /// The words to find. Empty lists the newest items.
    pub query: String,
    /// The most items to return.
    pub limit: u32,
}

impl Message for ClipboardSearch {
    const TYPE: &'static str = "clipboard.search";
}

/// Server to device: the items found, newest first. Answers `clipboard.search`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardSearchResult {
    /// The items.
    pub clipboard_items: Vec<ClipboardItemSummary>,
}

impl Message for ClipboardSearchResult {
    const TYPE: &'static str = "clipboard.search_result";
}

/// How long the household keeps unpinned copy history.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ClipboardHistoryLimit {
    /// Nothing is removed by age.
    #[default]
    Forever,
    /// Items older than a month are removed.
    OneMonth,
    /// Items older than a year are removed.
    OneYear,
}

/// Admin to server: read the retention setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ClipboardRetentionRead {}

impl Message for ClipboardRetentionRead {
    const TYPE: &'static str = "clipboard.retention_read";
}

/// Admin to server: set the retention setting.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardRetentionWrite {
    /// How long history is kept.
    pub history_limit: ClipboardHistoryLimit,
}

impl Message for ClipboardRetentionWrite {
    const TYPE: &'static str = "clipboard.retention_write";
}

/// Server to admin: the retention setting and how much history is kept. Answers
/// `clipboard.retention_read` and `clipboard.retention_write`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardRetention {
    /// How long history is kept.
    pub history_limit: ClipboardHistoryLimit,
    /// How many items are kept, for every person.
    #[ts(type = "number")]
    pub kept_item_count: u64,
    /// The bytes of text kept, for every person.
    #[ts(type = "number")]
    pub kept_text_bytes: u64,
}

impl Message for ClipboardRetention {
    const TYPE: &'static str = "clipboard.retention";
}

/// Page to the device's own side: read the history the device holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceHistoryRead {
    /// The words to find. Absent lists the newest items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub query: Option<String>,
    /// The most items to return.
    pub limit: u32,
}

impl Message for ClipboardDeviceHistoryRead {
    const TYPE: &'static str = "clipboard.device_history_read";
}

/// The device's own side to the page: the items, newest first. Answers
/// `clipboard.device_history_read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceHistory {
    /// The items.
    pub clipboard_items: Vec<ClipboardItemSummary>,
}

impl Message for ClipboardDeviceHistory {
    const TYPE: &'static str = "clipboard.device_history";
}

/// Page to the device's own side: put an item on the system clipboard.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDevicePaste {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
}

impl Message for ClipboardDevicePaste {
    const TYPE: &'static str = "clipboard.device_paste";
}

/// The device's own side to the page: the item is on the system clipboard. Answers
/// `clipboard.device_paste`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDevicePasted {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
}

impl Message for ClipboardDevicePasted {
    const TYPE: &'static str = "clipboard.device_pasted";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_round_trip() {
        let copied = ClipboardCopied {
            clipboard_item_id: ClipboardItemId("c1".into()),
            content_kind: "text".into(),
            plain_text: "hello".into(),
            cleaned_html: None,
            source_app_name: None,
            source_device_id: DeviceId("d1".into()),
            copied_at: Timestamp(5),
            from_password_manager: false,
        };
        let json = serde_json::to_string(&copied).unwrap();
        assert_eq!(
            serde_json::from_str::<ClipboardCopied>(&json).unwrap(),
            copied
        );
        assert_eq!(
            serde_json::to_string(&ClipboardRetentionWrite {
                history_limit: ClipboardHistoryLimit::OneMonth
            })
            .unwrap(),
            r#"{"history_limit":"one_month"}"#
        );
    }
}
