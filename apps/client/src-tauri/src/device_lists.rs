//! The device's copy of the lists: folded from the saved list events into the
//! `lists` and `list_items` tables, and read back for the page.
//!
//! The fold reads every saved event of every log and writes only the rows that
//! differ, so it is safe to run again at any time (after a sync, and before a
//! read, which also covers events saved by an earlier run).

use std::collections::HashSet;

use heem_core::lists::events::{LIST_EVENT_PREFIX, kind_name};
use heem_core::lists::view::ListView;
use heem_core::ports::PortError;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::sync::SyncClient;
use heem_protocol::device_copy::DeviceLists;
use heem_protocol::ids::{ListId, LogId, PersonId, Seq};
use heem_protocol::lists::{HouseholdList, HouseholdListLine};

use crate::storage::DeviceStore;
use crate::storage::lists::{StoredList, StoredListItem};

/// Take the saved list events into the tables. True when a row changed.
pub async fn fold_saved(store: &DeviceStore, sync: &SyncClient) -> Result<bool, PortError> {
    // Rows are written in one transaction that checks no reset happened since
    // here, so a sign-out between the read and the write leaves nothing behind.
    let generation = store.reset_generation();
    let mut to_write: Vec<(StoredList, Vec<StoredListItem>)> = Vec::new();
    let mut removed_items: Vec<(ListId, String)> = Vec::new();
    let mut folded_lists: HashSet<ListId> = HashSet::new();
    for position in ReadPositionStore::all(store).await? {
        let events = sync.events(&position.log, Seq(0)).await?;
        let view = ListView::from_events(
            events
                .into_iter()
                .filter(|event| event.kind.starts_with(LIST_EVENT_PREFIX)),
        );
        let owner: Option<PersonId> = match &position.log {
            LogId::Household => None,
            LogId::Person(person) => Some(person.clone()),
        };
        for list in view.lists() {
            let wanted = StoredList {
                list_id: list.id.clone(),
                owner_person_id: owner.clone(),
                list_name: list.name.clone(),
                list_kind: kind_name(list.kind).to_owned(),
                list_version: list.version,
            };
            folded_lists.insert(list.id.clone());
            let held_items = store.stored_list_items(&list.id)?;
            removed_items.extend(
                held_items
                    .iter()
                    .filter(|held| !list.items.iter().any(|item| item.id == held.item_id))
                    .map(|held| (list.id.clone(), held.item_id.clone())),
            );
            let wanted_items: Vec<StoredListItem> = list
                .items
                .iter()
                .zip(0u32..)
                .map(|(item, position)| StoredListItem {
                    item_id: item.id.clone(),
                    item_text: item.text.clone(),
                    ticked: item.ticked,
                    position,
                    added_by_person_id: item.added_by.clone(),
                    added_at: item.added_at,
                    item_version: item.version,
                })
                .collect();
            let held = store
                .stored_lists()?
                .into_iter()
                .find(|stored| stored.list_id == list.id);
            let list_differs = held.as_ref() != Some(&wanted);
            let items_to_write: Vec<StoredListItem> = wanted_items
                .into_iter()
                .filter(|item| !held_items.contains(item))
                .collect();
            if list_differs || !items_to_write.is_empty() {
                to_write.push((wanted, items_to_write));
            }
        }
    }
    // A list the device holds that no log has any more was deleted.
    let deleted_lists: Vec<ListId> = store
        .stored_lists()?
        .into_iter()
        .map(|held| held.list_id)
        .filter(|held| !folded_lists.contains(held))
        .collect();
    if to_write.is_empty() && removed_items.is_empty() && deleted_lists.is_empty() {
        return Ok(false);
    }
    store.write_lists_if_current(generation, &to_write, &deleted_lists, &removed_items)
}

/// The lists the device holds, with their lines.
pub fn read(store: &DeviceStore) -> Result<DeviceLists, PortError> {
    let mut lists = Vec::new();
    for list in store.stored_lists()? {
        let lines = store
            .stored_list_items(&list.list_id)?
            .into_iter()
            .map(|item| HouseholdListLine {
                item_id: item.item_id,
                item_text: item.item_text,
                ticked: item.ticked,
                added_by: item.added_by_person_id,
                added_at: item.added_at,
            })
            .collect();
        lists.push(HouseholdList {
            list_id: list.list_id,
            list_name: list.list_name,
            list_kind: list.list_kind,
            owner: list.owner_person_id,
            lines,
        });
    }
    Ok(DeviceLists { lists })
}
