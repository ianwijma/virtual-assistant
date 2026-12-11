//! The events of lists: their kinds, record keys and payloads.

use heem_protocol::ids::ListId;

use crate::ports::lists::ListKind;

pub use heem_protocol::lists::{
    LIST_CREATED, LIST_EVENT_PREFIX, LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_KIND_CHANGED,
    ListCreated, ListItemAdded, ListItemChanged, ListKindChanged,
};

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
