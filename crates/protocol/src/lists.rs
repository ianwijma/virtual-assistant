//! Lists: the event kinds and payloads, and the admin read of every list.
//!
//! The event payloads travel inside `sync.events` as JSON. They are not messages
//! of their own. Only the admin read is a message.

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
/// A list got a new name.
pub const LIST_RENAMED: &str = "list.renamed";
/// A list was deleted, with its items.
pub const LIST_DELETED: &str = "list.deleted";
/// An item was removed from a list.
pub const LIST_ITEM_REMOVED: &str = "list.item_removed";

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
    /// For an edit of a list the device made itself and has not yet seen from the
    /// server: the change id of its last change to the list. The server accepts such
    /// an edit (based on `Version(0)`) only when that change is the latest on the list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_change: Option<ChangeId>,
}

/// Payload of `list.renamed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListRenamed {
    /// The list.
    pub list_id: ListId,
    /// Its new name.
    pub list_name: String,
    /// As for `list.kind_changed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_change: Option<ChangeId>,
}

/// Payload of `list.deleted`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListDeleted {
    /// The list that is deleted.
    pub list_id: ListId,
    /// As for `list.kind_changed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_change: Option<ChangeId>,
}

/// Payload of `list.item_removed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListItemRemoved {
    /// The list of the item.
    pub list_id: ListId,
    /// The item that is removed.
    pub item_id: String,
    /// For a remove of an item the device added itself and has not yet seen from the
    /// server: the change id of its last change to the item. The server accepts it
    /// (based on `Version(0)`) only when that change is the latest on the item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_change: Option<ChangeId>,
}

/// Admin to server: read every list of the household and of every person, with
/// its items. Private lists are included.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct HouseholdListsRead {}

impl Message for HouseholdListsRead {
    const TYPE: &'static str = "lists.household_read";
}

/// One line of a list, as the admin panel shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdListLine {
    /// The line's id.
    pub item_id: String,
    /// The text.
    pub item_text: String,
    /// The line is ticked. Kept while the list is a note.
    pub ticked: bool,
    /// Who added it, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub added_by: Option<PersonId>,
    /// When it was added.
    pub added_at: Timestamp,
}

/// One list with its lines, as the admin panel shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdList {
    /// The list's id.
    pub list_id: ListId,
    /// Its name.
    pub list_name: String,
    /// `checklist` or `note`.
    pub list_kind: String,
    /// The person the list is private to. Absent for a household list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub owner: Option<PersonId>,
    /// The lines, in the order they were added.
    pub lines: Vec<HouseholdListLine>,
}

/// Server to admin: every list, private ones included. Answers `lists.household_read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdLists {
    /// The lists.
    pub lists: Vec<HouseholdList>,
}

impl Message for HouseholdLists {
    const TYPE: &'static str = "lists.household";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn household_lists_round_trip() {
        let reply = HouseholdLists {
            lists: vec![HouseholdList {
                list_id: ListId("l1".into()),
                list_name: "Shopping".into(),
                list_kind: "checklist".into(),
                owner: Some(PersonId("p1".into())),
                lines: vec![HouseholdListLine {
                    item_id: "i1".into(),
                    item_text: "milk".into(),
                    ticked: false,
                    added_by: None,
                    added_at: Timestamp(5),
                }],
            }],
        };
        let json = serde_json::to_string(&reply).unwrap();
        assert_eq!(
            serde_json::from_str::<HouseholdLists>(&json).unwrap(),
            reply
        );
        let changed = ListItemChanged {
            list_id: ListId("l1".into()),
            item_id: "i1".into(),
            item_text: None,
            ticked: Some(true),
            added_by_change: None,
        };
        assert_eq!(
            serde_json::to_string(&changed).unwrap(),
            r#"{"list_id":"l1","item_id":"i1","ticked":true}"#
        );
    }
}
