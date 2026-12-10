//! Lists: the events, the view a device folds from them and the editing port.

pub mod events;
pub mod port;
pub mod view;

pub use events::{
    LIST_CREATED, LIST_EVENT_PREFIX, LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_KIND_CHANGED,
    ListCreated, ListItemAdded, ListItemChanged, ListKindChanged, item_key, kind_name, list_key,
    parse_kind, valid_id,
};
pub use port::ListEditor;
pub use view::{
    ListView, ViewItem, ViewList, add_item_change, change_item_change, list_record_key,
};
