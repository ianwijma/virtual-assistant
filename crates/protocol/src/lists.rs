//! Lists: the events that sync them, and the admin read.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{ChangeId, ListId, PersonId, Timestamp};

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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListCreated {
    /// The new list.
    pub list_id: ListId,
    /// Its name.
    pub list_name: String,
    /// `checklist` or `note`.
    pub list_kind: String,
}

/// Payload of `list.item_added`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListItemAdded {
    /// The list the item is added to.
    pub list_id: ListId,
    /// The new item's id.
    pub item_id: String,
    /// The text.
    pub item_text: String,
}

/// Payload of `list.item_changed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListItemChanged {
    /// The list of the item.
    pub list_id: ListId,
    /// The item.
    pub item_id: String,
    /// The new text, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub item_text: Option<String>,
    /// The new tick, when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ticked: Option<bool>,
    /// For an edit of an item the device added itself and has not yet seen from the
    /// server: the change id of that add. The server accepts such an edit (based on
    /// `Version(0)`) only when this add is the one it accepted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub added_by_change: Option<ChangeId>,
}

/// Payload of `list.kind_changed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListKindChanged {
    /// The list.
    pub list_id: ListId,
    /// `checklist` or `note`.
    pub list_kind: String,
}

/// Admin to server: list every list with its items.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListsList {}

impl Message for ListsList {
    const TYPE: &'static str = "lists.list";
}

/// One item in the admin read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListItemEntry {
    /// The item.
    pub item_id: String,
    /// The text.
    pub item_text: String,
    /// Whether it is ticked.
    pub ticked: bool,
    /// Who added it, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub added_by_person_id: Option<PersonId>,
    /// When it was added.
    pub added_at: Timestamp,
}

/// One list in the admin read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListEntry {
    /// The list.
    pub list_id: ListId,
    /// Its name.
    pub list_name: String,
    /// `checklist` or `note`.
    pub list_kind: String,
    /// Whose it is. None for the household.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub owner_person_id: Option<PersonId>,
    /// The sequence number of the last event of the record.
    #[ts(type = "number")]
    pub list_version: u64,
    /// Its items.
    pub list_items: Vec<ListItemEntry>,
}

/// Server to admin: every list. Answers `lists.list`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListsListed {
    /// The lists.
    pub lists: Vec<ListEntry>,
}

impl Message for ListsListed {
    const TYPE: &'static str = "lists.listed";
}
