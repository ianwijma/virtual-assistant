//! Lists: the events, the view a device folds from them and the editing port.

pub mod events;
pub mod port;
pub mod view;

pub use events::{
    LIST_CREATED, LIST_DELETED, LIST_EVENT_PREFIX, LIST_ITEM_ADDED, LIST_ITEM_CHANGED,
    LIST_ITEM_REMOVED, LIST_KIND_CHANGED, LIST_RENAMED, ListCreated, ListDeleted, ListItemAdded,
    ListItemChanged, ListItemRemoved, ListKindChanged, ListRenamed, item_key, kind_name, list_key,
    parse_kind, valid_id,
};
pub use port::ListEditor;
pub use view::{
    ListView, ViewItem, ViewList, add_item_change, change_item_change, change_list_kind_change,
    create_list_change, delete_list_change, list_record_key, remove_item_change,
    rename_list_change,
};
