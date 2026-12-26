//! What a device shows of the lists, folded from the events of a log.

use heem_protocol::ids::{ChangeId, ListId, LogId, PersonId, Timestamp, Version};
use heem_protocol::sync::{Change, LogEvent};

use super::events::{
    LIST_CREATED, LIST_DELETED, LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_ITEM_REMOVED,
    LIST_KIND_CHANGED, LIST_MOVED_IN, LIST_MOVED_OUT, LIST_RENAMED, ListCreated, ListDeleted,
    ListItemAdded, ListItemChanged, ListItemRemoved, ListKindChanged, ListMovedIn, ListMovedOut,
    ListRenamed, item_key, kind_name, list_key, parse_kind,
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
    /// When the list arrived in this log by `list.moved_in`. `None` for a list made
    /// here. Of two logs that both hold a list, the later arrival is where it is now.
    pub moved_in_at: Option<Timestamp>,
    /// Who made the list, when known.
    pub created_by: Option<PersonId>,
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
                    moved_in_at: None,
                    created_by: event.by.clone(),
                    items: Vec::new(),
                });
            }
            LIST_MOVED_IN => {
                let Ok(moved) = serde_json::from_value::<ListMovedIn>(event.data.clone()) else {
                    return;
                };
                let Some(kind) = parse_kind(&moved.list_kind) else {
                    return;
                };
                // The list as it arrives replaces any older copy of it in this log.
                self.lists.retain(|list| list.id != moved.list_id);
                self.lists.push(ViewList {
                    id: moved.list_id,
                    name: moved.list_name,
                    kind,
                    version,
                    moved_in_at: Some(event.at),
                    created_by: moved.created_by,
                    items: moved
                        .items
                        .into_iter()
                        .map(|item| ViewItem {
                            id: item.item_id,
                            text: item.item_text,
                            ticked: item.ticked,
                            version,
                            added_by: item.added_by,
                            added_at: item.added_at,
                        })
                        .collect(),
                });
            }
            LIST_MOVED_OUT => {
                let Ok(moved) = serde_json::from_value::<ListMovedOut>(event.data.clone()) else {
                    return;
                };
                self.lists.retain(|list| list.id != moved.list_id);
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
            LIST_RENAMED => {
                let Ok(renamed) = serde_json::from_value::<ListRenamed>(event.data.clone()) else {
                    return;
                };
                if let Some(list) = self.list_mut(&renamed.list_id) {
                    list.name = renamed.list_name;
                    list.version = version;
                }
            }
            LIST_DELETED => {
                let Ok(deleted) = serde_json::from_value::<ListDeleted>(event.data.clone()) else {
                    return;
                };
                self.lists.retain(|list| list.id != deleted.list_id);
            }
            LIST_ITEM_REMOVED => {
                let Ok(removed) = serde_json::from_value::<ListItemRemoved>(event.data.clone())
                else {
                    return;
                };
                if let Some(list) = self.list_mut(&removed.list_id) {
                    list.items.retain(|item| item.id != removed.item_id);
                }
            }
            _ => {}
        }
    }

    /// Take a list out of the view, as a move to another log does.
    pub fn take_list(&mut self, list: &ListId) -> Option<ViewList> {
        let at = self
            .lists
            .iter()
            .position(|candidate| &candidate.id == list)?;
        Some(self.lists.remove(at))
    }

    /// Put a list into the view, in place of one with the same id, as a move from
    /// another log does.
    pub fn put_list(&mut self, list: ViewList) {
        self.lists.retain(|candidate| candidate.id != list.id);
        self.lists.push(list);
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
        creates_record: false,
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
        based_on_log: None,
    };
    Change {
        change,
        log,
        record_key: Some(item_key(list, item_id)),
        based_on: Some(based_on),
        creates_record: false,
        kind: LIST_ITEM_CHANGED.to_string(),
        data: serde_json::to_value(payload).unwrap_or_default(),
    }
}

/// The change a device queues to make a list.
pub fn create_list_change(
    change: ChangeId,
    log: LogId,
    list: &ListId,
    name: &str,
    kind: ListKind,
) -> Change {
    let payload = ListCreated {
        list_id: list.clone(),
        list_name: name.to_string(),
        list_kind: kind_name(kind).to_string(),
    };
    Change {
        change,
        log,
        record_key: Some(list_key(list)),
        based_on: None,
        creates_record: true,
        kind: LIST_CREATED.to_string(),
        data: serde_json::to_value(payload).unwrap_or_default(),
    }
}

/// The change a device queues to rename a list. `based_on` is the version of the list
/// the device saw. A device that edits a list it has not seen from the server (its own
/// pending create or edit) passes `Version(0)` and the change id of its last change to
/// the list as `based_on_change`, as for [`change_item_change`]. Same for the three
/// builders below.
pub fn rename_list_change(
    change: ChangeId,
    log: LogId,
    list: &ListId,
    name: &str,
    based_on: Version,
    based_on_change: Option<ChangeId>,
) -> Change {
    let payload = ListRenamed {
        list_id: list.clone(),
        list_name: name.to_string(),
        based_on_change,
        based_on_log: None,
    };
    Change {
        change,
        log,
        record_key: Some(list_key(list)),
        based_on: Some(based_on),
        creates_record: false,
        kind: LIST_RENAMED.to_string(),
        data: serde_json::to_value(payload).unwrap_or_default(),
    }
}

/// The change a device queues to turn a list into a checklist or a note.
pub fn change_list_kind_change(
    change: ChangeId,
    log: LogId,
    list: &ListId,
    kind: ListKind,
    based_on: Version,
    based_on_change: Option<ChangeId>,
) -> Change {
    let payload = ListKindChanged {
        list_id: list.clone(),
        list_kind: kind_name(kind).to_string(),
        based_on_change,
        based_on_log: None,
    };
    Change {
        change,
        log,
        record_key: Some(list_key(list)),
        based_on: Some(based_on),
        creates_record: false,
        kind: LIST_KIND_CHANGED.to_string(),
        data: serde_json::to_value(payload).unwrap_or_default(),
    }
}

/// The change a device queues to delete a list with its items. `based_on` is the
/// version of the list the device saw.
pub fn delete_list_change(
    change: ChangeId,
    log: LogId,
    list: &ListId,
    based_on: Version,
    based_on_change: Option<ChangeId>,
) -> Change {
    let payload = ListDeleted {
        list_id: list.clone(),
        based_on_change,
        based_on_log: None,
    };
    Change {
        change,
        log,
        record_key: Some(list_key(list)),
        based_on: Some(based_on),
        creates_record: false,
        kind: LIST_DELETED.to_string(),
        data: serde_json::to_value(payload).unwrap_or_default(),
    }
}

/// The change a device queues to remove an item. `based_on` is the version of the item
/// the device saw.
pub fn remove_item_change(
    change: ChangeId,
    log: LogId,
    list: &ListId,
    item_id: &str,
    based_on: Version,
    based_on_change: Option<ChangeId>,
) -> Change {
    let payload = ListItemRemoved {
        list_id: list.clone(),
        item_id: item_id.to_string(),
        based_on_change,
        based_on_log: None,
    };
    Change {
        change,
        log,
        record_key: Some(item_key(list, item_id)),
        based_on: Some(based_on),
        creates_record: false,
        kind: LIST_ITEM_REMOVED.to_string(),
        data: serde_json::to_value(payload).unwrap_or_default(),
    }
}

/// The change a device queues to move a list out of the log it is in, to `to_log`. The
/// server writes the list into `to_log` with its items. It is not a versioned edit:
/// the server checks who may move the list.
pub fn move_out_list_change(change: ChangeId, log: LogId, list: &ListId, to_log: LogId) -> Change {
    let payload = ListMovedOut {
        list_id: list.clone(),
        to_log,
    };
    Change {
        change,
        log,
        record_key: Some(list_key(list)),
        based_on: None,
        creates_record: false,
        kind: LIST_MOVED_OUT.to_string(),
        data: serde_json::to_value(payload).unwrap_or_default(),
    }
}

/// Say which log the `based_on` version of a list or item edit comes from: the log the
/// device's copy of the record was settled in. Versions are numbered per log, so after a
/// move the server needs it to tell the device's version from another log's. A change
/// that is not such an edit, or a `None`, is returned as it was.
pub fn with_based_on_log(mut change: Change, based_on_log: Option<LogId>) -> Change {
    if let (Some(log), Some(data)) = (based_on_log, change.data.as_object_mut())
        && let Ok(value) = serde_json::to_value(log)
    {
        data.insert("based_on_log".to_string(), value);
    }
    change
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

    #[test]
    fn a_list_moves_out_of_one_view_and_in_to_another_with_its_items() {
        let moved_in = event(
            1,
            LIST_MOVED_IN,
            json!({
                "list_id": "l1", "list_name": "Gifts", "list_kind": "checklist",
                "created_by": "p1", "created_at": 5,
                "items": [{"item_id": "i1", "item_text": "book", "ticked": true,
                           "added_by": "p1", "added_at": 6}],
            }),
        );
        let view = ListView::from_events([moved_in.clone(), moved_in]);
        let list = view.list_named("gifts").unwrap();
        assert_eq!(view.lists().len(), 1);
        assert_eq!(list.moved_in_at, Some(Timestamp(1)));
        assert_eq!(list.created_by, Some(PersonId("p1".into())));
        assert!(view.item(&list.id, "i1").unwrap().ticked);

        let mut view = view;
        view.apply(&event(
            2,
            LIST_MOVED_OUT,
            json!({"list_id": "l1", "to_log": "household"}),
        ));
        assert!(view.lists().is_empty());
    }

    #[test]
    fn rename_item_remove_and_delete_fold_and_later_events_are_ignored() {
        let mut events = vec![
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
                LIST_RENAMED,
                json!({"list_id": "l1", "list_name": "Groceries"}),
            ),
        ];
        let view = ListView::from_events(events.clone());
        let list = view.list_named("groceries").unwrap();
        assert_eq!(list.version, Version(3));
        assert_eq!(list.items.len(), 1);

        events.push(event(
            4,
            LIST_ITEM_REMOVED,
            json!({"list_id": "l1", "item_id": "i1"}),
        ));
        let view = ListView::from_events(events.clone());
        assert!(view.list_named("groceries").unwrap().items.is_empty());

        events.push(event(5, LIST_DELETED, json!({"list_id": "l1"})));
        events.push(event(
            6,
            LIST_ITEM_ADDED,
            json!({"list_id": "l1", "item_id": "i2", "item_text": "eggs"}),
        ));
        let view = ListView::from_events(events);
        assert!(view.lists().is_empty());
    }
}
