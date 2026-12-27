//! The events of lists: their kinds, record keys and payloads.

use heem_protocol::ids::ListId;
pub use heem_protocol::lists::{
    LIST_CREATED, LIST_DELETED, LIST_EVENT_PREFIX, LIST_ITEM_ADDED, LIST_ITEM_CHANGED,
    LIST_ITEM_REMOVED, LIST_KIND_CHANGED, LIST_MOVED_IN, LIST_MOVED_OUT, LIST_RENAMED, ListCreated,
    ListDeleted, ListItemAdded, ListItemChanged, ListItemRemoved, ListKindChanged, ListMovedIn,
    ListMovedOut, ListRenamed, MovedListItem,
};

use crate::ports::lists::ListKind;

/// The id of the household's first "Shopping" list. It stays with the household: it
/// cannot be made private.
pub const FIRST_SHOPPING_LIST: &str = "list-shopping";

/// Whether an event of this kind is about one item of a list, and not about the list
/// itself. Somebody whom the owner lets change a shared list makes only these.
pub fn is_item_change(kind: &str) -> bool {
    [LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_ITEM_REMOVED].contains(&kind)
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
