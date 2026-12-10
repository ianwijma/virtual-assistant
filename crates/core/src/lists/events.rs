//! The events of lists: their kinds, record keys and payloads.

use heem_protocol::ids::{ChangeId, ListId};
use serde::{Deserialize, Serialize};

use crate::ports::lists::ListKind;

/// A list was made.
pub const LIST_CREATED: &str = "list.created";
/// An item was added to a list.
pub const LIST_ITEM_ADDED: &str = "list.item_added";
/// The text or the tick of an item changed.
pub const LIST_ITEM_CHANGED: &str = "list.item_changed";
/// A list changed between a checklist and a note.
pub const LIST_KIND_CHANGED: &str = "list.kind_changed";

/// The prefix of every list event kind.
pub const LIST_EVENT_PREFIX: &str = "list.";

/// Payload of `list.created`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListCreated {
    /// The new list.
    pub list_id: ListId,
    /// Its name.
    pub list_name: String,
    /// `checklist` or `note`.
    pub list_kind: String,
}

/// Payload of `list.item_added`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListItemAdded {
    /// The list the item is added to.
    pub list_id: ListId,
    /// The new item's id.
    pub item_id: String,
    /// The text.
    pub item_text: String,
}

/// Payload of `list.item_changed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListItemChanged {
    /// The list of the item.
    pub list_id: ListId,
    /// The item.
    pub item_id: String,
    /// The new text, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_text: Option<String>,
    /// The new tick, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticked: Option<bool>,
    /// For an edit of an item the device added itself and has not yet seen from the
    /// server: the change id of that add. The server accepts such an edit (based on
    /// `Version(0)`) only when this add is the one it accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_by_change: Option<ChangeId>,
}

/// Payload of `list.kind_changed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListKindChanged {
    /// The list.
    pub list_id: ListId,
    /// `checklist` or `note`.
    pub list_kind: String,
}

/// Whether an id can be part of a record key: not empty, no `/` and no `:`.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && !id.contains(['/', ':'])
}

/// The record key of a list.
pub fn list_key(list: &ListId) -> String {
    format!("list:{}", list.0)
}

/// The record key of one item of a list.
pub fn item_key(list: &ListId, item: &str) -> String {
    format!("list:{}/item:{item}", list.0)
}

/// The stored name of a list kind.
pub fn kind_name(kind: ListKind) -> &'static str {
    match kind {
        ListKind::Checklist => "checklist",
        ListKind::Note => "note",
    }
}

/// The list kind with this stored name.
pub fn parse_kind(name: &str) -> Option<ListKind> {
    match name {
        "checklist" => Some(ListKind::Checklist),
        "note" => Some(ListKind::Note),
        _ => None,
    }
}
