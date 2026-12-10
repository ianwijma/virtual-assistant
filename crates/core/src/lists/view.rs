//! What a device shows of the lists, folded from the events of a log.

use heem_protocol::ids::{ChangeId, ListId, LogId, PersonId, Timestamp, Version};
use heem_protocol::sync::{Change, LogEvent};

use super::events::{
    LIST_CREATED, LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_KIND_CHANGED, ListCreated,
    ListItemAdded, ListItemChanged, ListKindChanged, item_key, list_key, parse_kind,
};
use crate::ports::lists::ListKind;

/// One line of a list, as a device shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewItem {
    /// The item's id.
    pub id: String,
    /// The text.
    pub text: String,
    /// The item is ticked. Kept while the list is a note.
    pub ticked: bool,
    /// The version of the item: the position of the last event about it.
    pub version: Version,
    /// Who added it.
    pub added_by: Option<PersonId>,
    /// When it was added.
    pub added_at: Timestamp,
}

/// One list, as a device shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewList {
    /// The list's id.
    pub id: ListId,
    /// The list's name.
    pub name: String,
    /// What the list holds.
    pub kind: ListKind,
    /// The version of the list: the position of the last event about it.
    pub version: Version,
    /// The items, in the order they were added.
    pub items: Vec<ViewItem>,
}

/// The lists of one log, folded from its events.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListView {
    lists: Vec<ViewList>,
}

impl ListView {
    /// The view of these events, which are in log order.
    pub fn from_events(events: impl IntoIterator<Item = LogEvent>) -> Self {
        let mut view = Self::default();
        for event in events {
            view.apply(&event);
        }
        view
    }

    /// Take one more event into the view. Unknown kinds and broken payloads are ignored.
    pub fn apply(&mut self, event: &LogEvent) {
        let version = Version(event.seq.0);
        match event.kind.as_str() {
            LIST_CREATED => {
                let Ok(created) = serde_json::from_value::<ListCreated>(event.data.clone()) else {
                    return;
                };
                let Some(kind) = parse_kind(&created.list_kind) else {
                    return;
                };
                if self.lists.iter().any(|list| list.id == created.list_id) {
                    return;
                }
                self.lists.push(ViewList {
                    id: created.list_id,
                    name: created.list_name,
                    kind,
                    version,
                    items: Vec::new(),
                });
            }
            LIST_ITEM_ADDED => {
                let Ok(added) = serde_json::from_value::<ListItemAdded>(event.data.clone()) else {
                    return;
                };
                let Some(list) = self.list_mut(&added.list_id) else {
                    return;
                };
                if list.items.iter().any(|item| item.id == added.item_id) {
                    return;
                }
                list.items.push(ViewItem {
                    id: added.item_id,
                    text: added.item_text,
                    ticked: false,
                    version,
                    added_by: event.by.clone(),
                    added_at: event.at,
                });
            }
            LIST_ITEM_CHANGED => {
                let Ok(changed) = serde_json::from_value::<ListItemChanged>(event.data.clone())
                else {
                    return;
                };
                let Some(list) = self.list_mut(&changed.list_id) else {
                    return;
                };
                let Some(item) = list
                    .items
                    .iter_mut()
                    .find(|item| item.id == changed.item_id)
                else {
                    return;
                };
                if let Some(text) = changed.item_text {
                    item.text = text;
                }
                if let Some(ticked) = changed.ticked {
                    item.ticked = ticked;
                }
                item.version = version;
            }
            LIST_KIND_CHANGED => {
                let Ok(changed) = serde_json::from_value::<ListKindChanged>(event.data.clone())
                else {
                    return;
                };
                let Some(kind) = parse_kind(&changed.list_kind) else {
                    return;
                };
                if let Some(list) = self.list_mut(&changed.list_id) {
                    list.kind = kind;
                    list.version = version;
                }
            }
            _ => {}
        }
    }

    /// Every list, in the order they were made.
    pub fn lists(&self) -> &[ViewList] {
        &self.lists
    }

    /// The list with this name, ignoring case.
    pub fn list_named(&self, name: &str) -> Option<&ViewList> {
        self.lists
            .iter()
            .find(|list| list.name.eq_ignore_ascii_case(name))
    }

    /// One item of one list.
    pub fn item(&self, list: &ListId, item: &str) -> Option<&ViewItem> {
        self.lists
            .iter()
            .find(|candidate| &candidate.id == list)?
            .items
            .iter()
            .find(|candidate| candidate.id == item)
    }

    /// The version to base an edit of this item on. An item the view has not got from
    /// the server (a device's own pending add) gives `Version(0)`, which the server
    /// reads as "the item as it was added".
    pub fn base_for(&self, list: &ListId, item_id: &str) -> Version {
        self.item(list, item_id)
            .map_or(Version(0), |item| item.version)
    }

    fn list_mut(&mut self, list: &ListId) -> Option<&mut ViewList> {
        self.lists
            .iter_mut()
            .find(|candidate| &candidate.id == list)
    }
}

/// The change a device queues to add an item to a list.
pub fn add_item_change(
    change: ChangeId,
    log: LogId,
    list: &ListId,
    item_id: &str,
    text: &str,
) -> Change {
    Change {
        change,
        log,
        record_key: Some(item_key(list, item_id)),
        based_on: None,
        kind: LIST_ITEM_ADDED.to_string(),
        data: serde_json::json!({ "list_id": list.0, "item_id": item_id, "item_text": text }),
    }
}

/// The change a device queues to change the text or the tick of an item.
/// `based_on` is the version of the item the device saw. A device that edits an item it
/// has not seen from the server, its own pending add, passes `Version(0)` (see
/// [`ListView::base_for`]) and the change id of that add as `added_by_change`. It is
/// `None` when the edit is based on a real version.
#[allow(clippy::too_many_arguments)]
pub fn change_item_change(
    change: ChangeId,
    log: LogId,
    list: &ListId,
    item_id: &str,
    text: Option<&str>,
    ticked: Option<bool>,
    based_on: Version,
    added_by_change: Option<ChangeId>,
) -> Change {
    let payload = ListItemChanged {
        list_id: list.clone(),
        item_id: item_id.to_string(),
        item_text: text.map(str::to_string),
        ticked,
        added_by_change,
    };
    Change {
        change,
        log,
        record_key: Some(item_key(list, item_id)),
        based_on: Some(based_on),
        kind: LIST_ITEM_CHANGED.to_string(),
        data: serde_json::to_value(payload).unwrap_or_default(),
    }
}

/// The record key of a list, for a device that wants to change the list itself.
pub fn list_record_key(list: &ListId) -> String {
    list_key(list)
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::Seq;
    use serde_json::json;

    use super::*;

    fn event(seq: u64, kind: &str, data: serde_json::Value) -> LogEvent {
        LogEvent {
            seq: Seq(seq),
            kind: kind.to_string(),
            record_key: None,
            by: None,
            at: Timestamp(seq as i64),
            data,
        }
    }

    #[test]
    fn a_list_folds_from_its_events() {
        let view = ListView::from_events([
            event(
                1,
                LIST_CREATED,
                json!({"list_id": "l1", "list_name": "Shopping", "list_kind": "checklist"}),
            ),
            event(
                2,
                LIST_ITEM_ADDED,
                json!({"list_id": "l1", "item_id": "i1", "item_text": "milk"}),
            ),
            event(
                3,
                LIST_ITEM_CHANGED,
                json!({"list_id": "l1", "item_id": "i1", "ticked": true}),
            ),
        ]);
        let list = view.list_named("shopping").unwrap();
        assert_eq!(list.version, Version(1));
        let item = view.item(&list.id, "i1").unwrap();
        assert!(item.ticked);
        assert_eq!(item.version, Version(3));
    }
}
