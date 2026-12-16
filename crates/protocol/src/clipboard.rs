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

/// The household's history limit changed. Written by the server only, in the
/// Household log.
pub const CLIPBOARD_HISTORY_LIMIT_CHANGED: &str = "clipboard.history_limit_changed";

/// The prefix of every clipboard event kind.
pub const CLIPBOARD_EVENT_PREFIX: &str = "clipboard.";

/// The route of an image's or file's bytes. PUT: the raw bytes, with the media type as
/// Content-Type. GET: the same bytes. Both with the device bearer.
pub const CLIPBOARD_CONTENT_ROUTE: &str = "/clipboard/contents/{clipboard_item_id}";

/// The most bytes of one image or file the history keeps and syncs.
pub const MAX_CLIPBOARD_CONTENT_BYTES: u64 = 50_000_000;

/// What an image or file copy holds besides its text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardContent {
    /// The media type of the bytes, such as `image/png`.
    pub media_type: String,
    /// The file's name. Absent for an image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file_name: Option<String>,
    /// The size of the bytes.
    #[ts(type = "number")]
    pub size_bytes: u64,
    /// The SHA-256 of the bytes, in lower-case hex.
    pub content_sha256: String,
}

/// Payload of `clipboard.history_limit_changed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardHistoryLimitChanged {
    /// The new limit.
    pub history_limit: ClipboardHistoryLimit,
}

/// A copied item's id. An opaque string: a UUID the device makes.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct ClipboardItemId(pub String);

/// Payload of `clipboard.copied`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardCopied {
    /// The new item.
    pub clipboard_item_id: ClipboardItemId,
    /// `text`, `html`, `image` or `file`.
    pub content_kind: String,
    /// The text. For html, the text of the page without its tags. For an image or
    /// file, its name or "Image".
    pub plain_text: String,
    /// The bytes' description. Only for `image` and `file`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub content: Option<ClipboardContent>,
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
    /// The device that sent it. The server fills it from the sending connection, so
    /// the sender leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sending_device_id: Option<DeviceId>,
    /// When it was sent.
    pub sent_at: Timestamp,
}

/// One copied item, as a search or a device read returns it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardItemSummary {
    /// The item's id.
    pub clipboard_item_id: ClipboardItemId,
    /// `text`, `html`, `image` or `file`.
    pub content_kind: String,
    /// The text.
    pub plain_text: String,
    /// The bytes' description. Only for `image` and `file`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub content: Option<ClipboardContent>,
    /// The bytes are on this device. Only a device read sets it.
    #[serde(default)]
    pub content_on_device: bool,
    /// When the item reached this device, when it came from another device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub arrived_at: Option<Timestamp>,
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
    /// The text came from a password manager.
    #[serde(default)]
    pub from_password_manager: bool,
    /// The item is kept on this device only and is not synced. Only a device read sets it.
    #[serde(default)]
    pub local_only: bool,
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
    /// Put only the text on the clipboard, without the html. Copy as plain text.
    #[serde(default)]
    pub plain_text_only: bool,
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

/// Page to the device's own side: put a secret text, such as the login code of
/// an email, on the system clipboard. It is marked as a password manager marks
/// its copy, and it enters no clipboard history: not this app's, on the device
/// or the server, and not the desktop's. The text is never logged.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceWriteSecret {
    /// The text.
    pub plain_text: String,
}

impl std::fmt::Debug for ClipboardDeviceWriteSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ClipboardDeviceWriteSecret")
            .finish_non_exhaustive()
    }
}

impl Message for ClipboardDeviceWriteSecret {
    const TYPE: &'static str = "clipboard.device_write_secret";
}

/// The device's own side to the page: the secret is on the system clipboard.
/// Answers `clipboard.device_write_secret`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ClipboardDeviceSecretWritten {}

impl Message for ClipboardDeviceSecretWritten {
    const TYPE: &'static str = "clipboard.device_secret_written";
}

/// Page to the device's own side: pin or unpin an item.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDevicePin {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
    /// Pin it. False unpins it.
    pub pinned: bool,
}

impl Message for ClipboardDevicePin {
    const TYPE: &'static str = "clipboard.device_pin";
}

/// Page to the device's own side: delete an item from the history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceDelete {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
}

impl Message for ClipboardDeviceDelete {
    const TYPE: &'static str = "clipboard.device_delete";
}

/// Page to the device's own side: send an item to another device of the person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceSend {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
    /// The device it goes to.
    pub to_device_id: DeviceId,
}

impl Message for ClipboardDeviceSend {
    const TYPE: &'static str = "clipboard.device_send";
}

/// Page to the device's own side: open an item, a link in the browser or an image or
/// file in its default app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceOpen {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
}

impl Message for ClipboardDeviceOpen {
    const TYPE: &'static str = "clipboard.device_open";
}

/// The device's own side to the page: the action is done. Answers
/// `clipboard.device_pin`, `_delete`, `_send` and `_open`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceActionDone {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
    /// The action: `pin`, `delete`, `send` or `open`.
    pub action_name: String,
}

impl Message for ClipboardDeviceActionDone {
    const TYPE: &'static str = "clipboard.device_action_done";
}

/// Page to the device's own side: save an image or file to the Downloads folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceSave {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
}

impl Message for ClipboardDeviceSave {
    const TYPE: &'static str = "clipboard.device_save";
}

/// The device's own side to the page: the item is saved. Answers
/// `clipboard.device_save`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceSaved {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
    /// Where the file was written.
    pub saved_path: String,
}

impl Message for ClipboardDeviceSaved {
    const TYPE: &'static str = "clipboard.device_saved";
}

/// Page to the device's own side: read an image for the preview.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDevicePreviewRead {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
}

impl Message for ClipboardDevicePreviewRead {
    const TYPE: &'static str = "clipboard.device_preview_read";
}

/// The device's own side to the page: the image for the preview. Answers
/// `clipboard.device_preview_read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDevicePreview {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
    /// The image as a data URL. Absent when the item is not an image or cannot be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub image_data_url: Option<String>,
}

impl Message for ClipboardDevicePreview {
    const TYPE: &'static str = "clipboard.device_preview";
}

/// The device's own side to the pages: an item sent by another device arrived.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardDeviceArrived {
    /// The item.
    pub clipboard_item_id: ClipboardItemId,
    /// The device that sent it.
    pub from_device_id: DeviceId,
}

impl Message for ClipboardDeviceArrived {
    const TYPE: &'static str = "clipboard.device_arrived";
}

/// Page to server: read the asking person's other active devices, to send to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ClipboardSendTargetsRead {}

impl Message for ClipboardSendTargetsRead {
    const TYPE: &'static str = "clipboard.send_targets_read";
}

/// A device an item can be sent to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardSendTarget {
    /// The device.
    pub device_id: DeviceId,
    /// Its name.
    pub device_name: String,
}

/// Server to page: the devices an item can be sent to. Answers
/// `clipboard.send_targets_read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ClipboardSendTargets {
    /// The asking person's other active devices.
    pub send_targets: Vec<ClipboardSendTarget>,
}

impl Message for ClipboardSendTargets {
    const TYPE: &'static str = "clipboard.send_targets";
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
            content: None,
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
