//! Lists: the event kinds and payloads, and the admin read of every list.
//!
//! The event payloads travel inside `sync.events` as JSON. They are not messages
//! of their own. Only the admin read is a message.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::clipboard::ClipboardSendTarget;
use crate::envelope::Message;
use crate::ids::{ChangeId, DeviceId, ListId, LogId, PersonId, Timestamp};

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

/// A list left the log it was in, for another log (made private, or shared again).
pub const LIST_MOVED_OUT: &str = "list.moved_out";
/// A list arrived in this log from another, with its items.
pub const LIST_MOVED_IN: &str = "list.moved_in";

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
    /// The log the version this edit is based on comes from: where the device's copy of
    /// the item was settled. Versions are numbered per log, so a version is only known
    /// together with its log. Set when the list has moved since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_log: Option<LogId>,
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
    /// The log the based-on version comes from, as for `list.item_changed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_log: Option<LogId>,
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
    /// The log the based-on version comes from, as for `list.item_changed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_log: Option<LogId>,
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
    /// The log the based-on version comes from, as for `list.item_changed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_log: Option<LogId>,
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
    /// The log the based-on version comes from, as for `list.item_changed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_log: Option<LogId>,
}

/// Payload of `list.moved_out`, written to the log the list is in now. A device
/// pushes it; the server then writes `list.moved_in` to `to_log`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListMovedOut {
    /// The list that moves. It keeps its id.
    pub list_id: ListId,
    /// The log it goes to: the household's, or the log of the person who makes it private.
    pub to_log: LogId,
}

/// One item of a list that moved, as `list.moved_in` carries it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MovedListItem {
    /// The item's id.
    pub item_id: String,
    /// The text.
    pub item_text: String,
    /// The item is ticked.
    pub ticked: bool,
    /// Who added it, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub added_by: Option<PersonId>,
    /// When it was added.
    pub added_at: Timestamp,
}

/// Payload of `list.moved_in`, written by the server to the log the list moved to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListMovedIn {
    /// The list. The id it had before.
    pub list_id: ListId,
    /// Its name.
    pub list_name: String,
    /// `checklist` or `note`.
    pub list_kind: String,
    /// Who made the list, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub created_by: Option<PersonId>,
    /// When the list was made.
    pub created_at: Timestamp,
    /// Its items, in order.
    pub items: Vec<MovedListItem>,
}

/// Admin to server: read which lists there are, in names and counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct HouseholdListsRead {}

impl Message for HouseholdListsRead {
    const TYPE: &'static str = "lists.household_read";
}

/// One line of a list, as a device's own copy gives it.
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

/// One list with its lines, as a device's own copy gives it. Never sent to the
/// admin panel, which gets [`HouseholdLists`].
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
    /// The person signed in may make this list private: it is a household list they
    /// made, and not the household's first "Shopping" list.
    #[serde(default)]
    pub may_make_private: bool,
    /// Another person owns the list and shares it with the person signed in.
    #[serde(default)]
    pub shared_by_owner: bool,
    /// The person signed in may change the lines. False for a list that is shared with
    /// them to look at.
    pub may_change: bool,
    /// The people a private list is shared with.
    #[serde(default)]
    pub shared_with: Vec<ListSharedWith>,
    /// The lines, in the order they were added.
    pub lines: Vec<HouseholdListLine>,
}

/// Somebody a private list is shared with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListSharedWith {
    /// The person.
    pub person_id: PersonId,
    /// They may also change the lines, and not only look.
    pub may_change: bool,
}

/// A list that its owner stopped sharing with the person signed in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EndedListShare {
    /// The list.
    pub list_id: ListId,
    /// The person whose list it is.
    pub owner: PersonId,
    /// What the list was called.
    pub list_name: String,
}

/// One list of the household by name, for the admin panel. What is on it is not
/// told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdListCount {
    /// The list's id.
    pub list_id: ListId,
    /// Its name.
    pub list_name: String,
    /// How many entries it has, ticked ones too.
    pub entry_count: u32,
}

/// How much a person keeps on lists of their own. Not a name of a list, and not
/// an entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PersonListCount {
    /// The person the lists belong to.
    pub person: PersonId,
    /// How many lists they have.
    pub list_count: u32,
    /// How many entries those lists have together.
    pub entry_count: u32,
}

/// Server to admin: which lists there are, in names and counts. Answers
/// `lists.household_read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdLists {
    /// The household's own lists.
    pub lists: Vec<HouseholdListCount>,
    /// The private lists of each person who has any.
    pub person_counts: Vec<PersonListCount>,
}

impl Message for HouseholdLists {
    const TYPE: &'static str = "lists.household";
}

/// Admin to server: read the names of the household's own lists. No private
/// list is read, and no line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct HouseholdListNamesRead {}

impl Message for HouseholdListNamesRead {
    const TYPE: &'static str = "lists.household_names_read";
}

/// The name of one list of the household.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdListName {
    /// The list's id.
    pub list_id: ListId,
    /// Its name.
    pub list_name: String,
}

/// Server to admin: the household's own lists by name. Answers
/// `lists.household_names_read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdListNames {
    /// The lists.
    pub lists: Vec<HouseholdListName>,
}

impl Message for HouseholdListNames {
    const TYPE: &'static str = "lists.household_names";
}

/// Page to server: read the devices a list can be sent to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListsSendTargetsRead {
    /// The list.
    pub list_id: ListId,
}

impl Message for ListsSendTargetsRead {
    const TYPE: &'static str = "lists.send_targets_read";
}

/// Server to page: the devices a list can be sent to. Answers
/// `lists.send_targets_read`. The asking person's other devices, and the
/// household's when the list is not private.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListsSendTargets {
    /// The devices.
    pub devices: Vec<ClipboardSendTarget>,
}

impl Message for ListsSendTargets {
    const TYPE: &'static str = "lists.send_targets";
}

/// Page to server: send a list to a device. The device gets a notification that
/// names the list and the sending device, and opens the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListsSend {
    /// The list.
    pub list_id: ListId,
    /// The device it is sent to.
    pub device_id: DeviceId,
}

impl Message for ListsSend {
    const TYPE: &'static str = "lists.send";
}

/// Page to server: the owner shares a private list with one person, or changes
/// what that person may do. Answered by `done`, or by `permission.denied`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListsShare {
    /// The list.
    pub list_id: ListId,
    /// The person it is shared with.
    pub person_id: PersonId,
    /// They may also change the items, and not only look.
    pub may_change: bool,
}

impl Message for ListsShare {
    const TYPE: &'static str = "lists.share";
}

/// Page to server: end the share of a list with one person. The owner ends any
/// share of the list; somebody else only their own. Answered as `lists.share` is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ListsEndShare {
    /// The list.
    pub list_id: ListId,
    /// The person it is no longer shared with.
    pub person_id: PersonId,
}

impl Message for ListsEndShare {
    const TYPE: &'static str = "lists.end_share";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_messages_round_trip() {
        let send = ListsSend {
            list_id: ListId("l1".into()),
            device_id: DeviceId("d1".into()),
        };
        let json = serde_json::to_string(&send).unwrap();
        assert_eq!(json, r#"{"list_id":"l1","device_id":"d1"}"#);
        assert_eq!(serde_json::from_str::<ListsSend>(&json).unwrap(), send);
    }

    #[test]
    fn household_lists_round_trip() {
        let reply = HouseholdLists {
            lists: vec![HouseholdListCount {
                list_id: ListId("l1".into()),
                list_name: "Shopping".into(),
                entry_count: 1,
            }],
            person_counts: vec![PersonListCount {
                person: PersonId("p1".into()),
                list_count: 2,
                entry_count: 3,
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
            based_on_log: None,
        };
        assert_eq!(
            serde_json::to_string(&changed).unwrap(),
            r#"{"list_id":"l1","item_id":"i1","ticked":true}"#
        );
    }
}
