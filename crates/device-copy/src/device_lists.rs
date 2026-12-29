//! The device's copy of the lists: folded from the saved list events into the
//! `lists` and `list_items` tables, and read back for the page.
//!
//! The fold reads every saved event of every log and writes only the rows that
//! differ, so it is safe to run again at any time (after a sync, and before a
//! read, which also covers events saved by an earlier run).
//!
//! A list that moved between the household log and a person's log is in the view
//! of both logs until each has told about the move. The log it arrived in last
//! holds it, so the list shows once and does not go away when the log it arrived
//! in is read first.

use std::collections::{BTreeMap, HashSet};

use heem_core::lists::events::{
    FIRST_SHOPPING_LIST, LIST_EVENT_PREFIX, LIST_MOVED_IN, LIST_MOVED_OUT, ListMovedIn,
    ListMovedOut, kind_name, valid_id,
};
use heem_core::lists::view::{ListView, ViewList};
use heem_core::ports::PortError;
use heem_core::ports::storage::ReadPositionStore;
use heem_core::sync::SyncClient;
use heem_protocol::device_copy::DeviceLists;
use heem_protocol::ids::{ListId, LogId, PersonId, Seq, Timestamp, Version};
use heem_protocol::lists::{EndedListShare, HouseholdList, HouseholdListLine, ListSharedWith};
use heem_protocol::sync::{Change, LogEvent, SHARE_ENDED, SHARE_STARTED, ShareEnded, ShareStarted};

use crate::storage::DeviceStore;
use crate::storage::lists::{StoredEndedShare, StoredList, StoredListItem, StoredListShare};

/// Take the saved list events into the tables. True when a row changed.
pub async fn fold_saved(store: &DeviceStore, sync: &SyncClient) -> Result<bool, PortError> {
    // Rows are written in one transaction that checks no reset happened since
    // here, so a sign-out between the read and the write leaves nothing behind.
    let generation = store.reset_generation();
    let mut to_write: Vec<(StoredList, Vec<StoredListItem>)> = Vec::new();
    let mut removed_items: Vec<(ListId, String)> = Vec::new();
    let mut folded_lists: HashSet<ListId> = HashSet::new();
    // The changes the device made that the server has not settled yet. They stand
    // on top of the saved events, so a fold does not take back what the device
    // wrote itself. The server's echo of one is the same change by id: it changes
    // no row twice.
    let pending: Vec<Change> = sync
        .waiting()
        .await?
        .into_iter()
        .filter(|change| change.kind.starts_with(LIST_EVENT_PREFIX))
        .collect();
    let mut views: Vec<(LogId, ListView)> = Vec::new();
    let mut shares = FoldedShares::default();
    for position in ReadPositionStore::all(store).await? {
        if views.iter().all(|(log, _)| *log != position.log) {
            let events = sync.events(&position.log, Seq(0)).await?;
            for event in &events {
                shares.apply(&position.log, event);
            }
            views.push((
                position.log,
                ListView::from_events(
                    events
                        .into_iter()
                        .filter(|event| event.kind.starts_with(LIST_EVENT_PREFIX)),
                ),
            ));
        }
    }
    for change in &pending {
        if change.kind == LIST_MOVED_OUT {
            move_pending(&mut views, change);
            continue;
        }
        if views.iter().all(|(log, _)| *log != change.log) {
            let events = sync.events(&change.log, Seq(0)).await?;
            views.push((
                change.log.clone(),
                ListView::from_events(
                    events
                        .into_iter()
                        .filter(|event| event.kind.starts_with(LIST_EVENT_PREFIX)),
                ),
            ));
        }
        view_of(&mut views, &change.log).apply(&LogEvent {
            // No position in the log yet: the rows stand at version 0.
            seq: Seq(0),
            kind: change.kind.clone(),
            record_key: change.record_key.clone(),
            by: None,
            at: Timestamp(0),
            data: change.data.clone(),
        });
    }
    // Each list once: from the log it arrived in last.
    let mut chosen: Vec<(Option<PersonId>, &ViewList)> = Vec::new();
    for (log, view) in &views {
        let owner: Option<PersonId> = match log {
            LogId::Household => None,
            LogId::Person(person) => Some(person.clone()),
        };
        for list in view.lists() {
            match chosen.iter().position(|(_, held)| held.id == list.id) {
                Some(at) => {
                    if list.moved_in_at >= chosen[at].1.moved_in_at {
                        chosen[at] = (owner.clone(), list);
                    }
                }
                None => chosen.push((owner.clone(), list)),
            }
        }
    }
    let held_lists = store.stored_lists()?;
    for (owner, list) in chosen {
        let held = held_lists.iter().find(|stored| stored.list_id == list.id);
        let wanted = StoredList {
            list_id: list.id.clone(),
            owner_person_id: owner,
            // A list the device made itself has no author in the view until the
            // server settles it: the device's own record of it stands.
            created_by_person_id: list
                .created_by
                .clone()
                .or_else(|| held.and_then(|held| held.created_by_person_id.clone())),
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
            .map(|(item, position)| {
                // A line the device wrote itself and the server has not
                // settled has no position in the log: who added it and when
                // stay as the device wrote them.
                let own = (item.version == Version(0))
                    .then(|| held_items.iter().find(|held| held.item_id == item.id))
                    .flatten();
                StoredListItem {
                    item_id: item.id.clone(),
                    item_text: item.text.clone(),
                    ticked: item.ticked,
                    position,
                    added_by_person_id: own.map_or_else(
                        || item.added_by.clone(),
                        |held| held.added_by_person_id.clone(),
                    ),
                    added_at: own.map_or(item.added_at, |held| held.added_at),
                    item_version: item.version,
                }
            })
            .collect();
        let list_differs = held != Some(&wanted);
        let items_to_write: Vec<StoredListItem> = wanted_items
            .into_iter()
            .filter(|item| !held_items.contains(item))
            .collect();
        if list_differs || !items_to_write.is_empty() {
            to_write.push((wanted, items_to_write));
        }
    }
    // A list the device holds that no log has any more was deleted, or moved to a
    // log this device does not follow.
    // One that goes from its owner to the household is on its way in the other log: it
    // stays as it is until it arrives there.
    let on_its_way = shares.settle_moves();
    let gone: Vec<StoredList> = held_lists
        .into_iter()
        .filter(|held| !folded_lists.contains(&held.list_id))
        .filter(|held| !on_its_way.contains(&held.list_id))
        .collect();
    let ended = shares.ended_among(&gone);
    let deleted_lists: Vec<ListId> = gone.into_iter().map(|list| list.list_id).collect();
    let mut changed = false;
    if !to_write.is_empty() || !removed_items.is_empty() || !deleted_lists.is_empty() {
        changed =
            store.write_lists_if_current(generation, &to_write, &deleted_lists, &removed_items)?;
    }
    let shares: Vec<StoredListShare> = shares.now.into_values().collect();
    let changed = store.write_list_shares_if_current(generation, &shares, &ended)? || changed;
    if changed {
        store.saved().await?;
    }
    Ok(changed)
}

/// Who the lists are shared with, folded from the share events of the person's own log.
#[derive(Default)]
struct FoldedShares {
    /// The shares that stand, by list and person.
    now: BTreeMap<(String, String), StoredListShare>,
    /// The lists of others whose share with this person was ended last by their owner.
    ended_by_owner: HashSet<ListId>,
    /// The shares that ended as their list went to the household, and when.
    moved: BTreeMap<(String, String), Timestamp>,
    /// When a list last arrived in the household's log.
    arrived: BTreeMap<String, Timestamp>,
}

impl FoldedShares {
    fn apply(&mut self, log: &LogId, event: &LogEvent) {
        let LogId::Person(own) = log else {
            if event.kind == LIST_MOVED_IN
                && let Ok(arrival) = serde_json::from_value::<ListMovedIn>(event.data.clone())
            {
                self.arrived.insert(arrival.list_id.0, event.at);
            }
            return;
        };
        let list_of = |record_key: &str| {
            let list = record_key.strip_prefix("list:")?;
            valid_id(list).then(|| ListId(list.to_owned()))
        };
        if event.kind == SHARE_STARTED
            && let Ok(share) = serde_json::from_value::<ShareStarted>(event.data.clone())
            && let Some(list_id) = list_of(&share.record_key)
        {
            let key = (list_id.0.clone(), share.shared_with.0.clone());
            self.ended_by_owner.remove(&list_id);
            self.moved.remove(&key);
            self.now.insert(
                key,
                StoredListShare {
                    list_id,
                    shared_with_person_id: share.shared_with,
                    owner_person_id: share.owner,
                    may_change: share.may_change,
                },
            );
        } else if event.kind == SHARE_ENDED
            && let Ok(share) = serde_json::from_value::<ShareEnded>(event.data.clone())
            && let Some(list_id) = list_of(&share.record_key)
        {
            let key = (list_id.0.clone(), share.shared_with.0.clone());
            if share.moved_to_household {
                self.moved.insert(key, event.at);
                return;
            }
            self.now.remove(&key);
            // Nothing is told when the person took the list off themselves, or when its
            // owner left the household.
            if share.owner != *own && event.by.as_ref() == Some(&share.owner) {
                self.ended_by_owner.insert(list_id);
            }
        }
    }

    /// Once every log was read: the shares of the lists that have arrived in the
    /// household's log are over. Gives the lists that are still on their way.
    fn settle_moves(&mut self) -> HashSet<ListId> {
        let mut on_their_way = HashSet::new();
        for (key, left_at) in std::mem::take(&mut self.moved) {
            if self.arrived.get(&key.0).is_some_and(|at| *at >= left_at) {
                self.now.remove(&key);
            } else {
                on_their_way.insert(ListId(key.0));
            }
        }
        on_their_way
    }

    /// Those of these lists, which are gone now, that their owner stopped sharing.
    fn ended_among(&self, gone: &[StoredList]) -> Vec<StoredEndedShare> {
        gone.iter()
            .filter(|list| self.ended_by_owner.contains(&list.list_id))
            .filter_map(|list| {
                Some(StoredEndedShare {
                    list_id: list.list_id.clone(),
                    owner_person_id: list.owner_person_id.clone()?,
                    list_name: list.list_name.clone(),
                })
            })
            .collect()
    }
}

/// The view of one log, made empty when the fold has none yet.
fn view_of<'a>(views: &'a mut Vec<(LogId, ListView)>, log: &LogId) -> &'a mut ListView {
    let at = match views.iter().position(|(held, _)| held == log) {
        Some(at) => at,
        None => {
            views.push((log.clone(), ListView::default()));
            views.len() - 1
        }
    };
    &mut views[at].1
}

/// A move the device made and the server has not settled: the list, with its items, is
/// in the target log now. It has no position there yet, so it counts as the last arrival.
fn move_pending(views: &mut Vec<(LogId, ListView)>, change: &Change) {
    let Ok(moved) = serde_json::from_value::<ListMovedOut>(change.data.clone()) else {
        return;
    };
    let Some(mut list) = view_of(views, &change.log).take_list(&moved.list_id) else {
        return;
    };
    list.moved_in_at = Some(Timestamp(i64::MAX));
    view_of(views, &moved.to_log).put_list(list);
}

/// The lists the device holds, with their lines. `own_person` is the person the device
/// is signed in as: they may make the household lists they made private.
pub fn read(store: &DeviceStore, own_person: Option<&PersonId>) -> Result<DeviceLists, PortError> {
    let mut lists = Vec::new();
    let shares = store.list_shares()?;
    for list in store.stored_lists()? {
        let shared_with: Vec<ListSharedWith> = shares
            .iter()
            .filter(|share| share.list_id == list.list_id)
            .map(|share| ListSharedWith {
                person_id: share.shared_with_person_id.clone(),
                may_change: share.may_change,
            })
            .collect();
        let shared_by_owner =
            list.owner_person_id.is_some() && list.owner_person_id.as_ref() != own_person;
        let may_change = !shared_by_owner
            || shared_with
                .iter()
                .any(|share| share.may_change && Some(&share.person_id) == own_person);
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
        let may_make_private = list.owner_person_id.is_none()
            && own_person.is_some()
            && list.created_by_person_id.as_ref() == own_person
            && list.list_id.0 != FIRST_SHOPPING_LIST;
        lists.push(HouseholdList {
            list_id: list.list_id,
            list_name: list.list_name,
            list_kind: list.list_kind,
            owner: list.owner_person_id,
            may_make_private,
            shared_by_owner,
            may_change,
            shared_with,
            lines,
        });
    }
    let ended_shares = store
        .ended_list_shares()?
        .into_iter()
        .map(|share| EndedListShare {
            list_id: share.list_id,
            owner: share.owner_person_id,
            list_name: share.list_name,
        })
        .collect();
    Ok(DeviceLists {
        lists,
        ended_shares,
    })
}
