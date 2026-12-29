//! What the page writes to the device's lists: make, rename, change the kind,
//! delete, and add, change or remove an item.
//!
//! Each write puts the device's rows and the change for the server in one store
//! transaction, so the page sees it at once, also with no connection, and a
//! restart before the relay sends it loses nothing. A private list is written to
//! the log of the person the device is signed in as, a household list to the
//! household log.
//!
//! An edit of a list or item the device made itself and the server has not
//! settled yet stands on that change: it is based on `Version(0)` and names the
//! device's latest change to the record (`based_on_change`, or `added_by_change`
//! for an item's own add), as the core's change builders say. The ids are made
//! here, so the server's echo of a change lands on the same row.

use heem_bridge::relay::DeviceCopyReply;
use heem_core::lists::events::LIST_MOVED_OUT;
use heem_core::lists::events::{FIRST_SHOPPING_LIST, item_key, kind_name, list_key, parse_kind};
use heem_core::lists::view::{
    add_item_change, change_item_change, change_list_kind_change, create_list_change,
    delete_list_change, move_out_list_change, remove_item_change, rename_list_change,
    with_based_on_log,
};
use heem_core::ports::PortError;
use heem_core::sync::SyncClient;
use heem_protocol::Envelope;
use heem_protocol::device_copy::{
    DeviceListCreate, DeviceListDelete, DeviceListItemAdd, DeviceListItemChange,
    DeviceListItemRemove, DeviceListKindChange, DeviceListMakePrivate, DeviceListRename,
    DeviceListSaved, DeviceListShare,
};
use heem_protocol::ids::{ChangeId, ListId, LogId, PersonId, Version};
use heem_protocol::sync::Change;

use crate::device_copy::Notice;
use crate::once_stored;
use crate::storage::lists::{StoredList, StoredListItem};
use crate::storage::{DeviceStore, now};

/// The list a write was about, the item it made, and whether it was saved.
type Written = (ListId, Option<String>, Result<bool, PortError>);

/// Answer a `device_copy.list_*` write. None: the message is not one.
pub async fn answer(
    store: &DeviceStore,
    sync: &SyncClient,
    own_person: Option<PersonId>,
    notice: &Notice<()>,
    message: &Envelope,
) -> Option<DeviceCopyReply> {
    let writer = Writer {
        store,
        sync,
        own_person,
    };
    let (list_id, item_id, written) = writer.write(message).await?;
    let saved = match once_stored(store, written).await {
        Ok(saved) => saved,
        Err(error) => {
            eprintln!("heem: could not save the list write: {error}");
            false
        }
    };
    if saved {
        notice.fire(());
    }
    // An item id is told only for an item that was saved.
    DeviceCopyReply::of(&DeviceListSaved {
        saved,
        list_id,
        item_id: item_id.filter(|_| saved),
    })
}

/// Writes to the device's lists, each with its change for the server.
pub(crate) struct Writer<'a> {
    pub store: &'a DeviceStore,
    pub sync: &'a SyncClient,
    pub own_person: Option<PersonId>,
}

impl Writer<'_> {
    async fn write(&self, message: &Envelope) -> Option<Written> {
        if let Some(Ok(create)) = message.decode::<DeviceListCreate>() {
            let list_id = ListId(uuid::Uuid::new_v4().to_string());
            let written = self.create(&list_id, create);
            return Some((list_id, None, written));
        }
        if let Some(Ok(rename)) = message.decode::<DeviceListRename>() {
            let written = self.rename(&rename.list_id, rename.list_name).await;
            return Some((rename.list_id, None, written));
        }
        if let Some(Ok(change)) = message.decode::<DeviceListKindChange>() {
            let written = self.change_kind(&change.list_id, &change.list_kind).await;
            return Some((change.list_id, None, written));
        }
        if let Some(Ok(delete)) = message.decode::<DeviceListDelete>() {
            let written = self.delete(&delete.list_id).await;
            return Some((delete.list_id, None, written));
        }
        if let Some(Ok(add)) = message.decode::<DeviceListItemAdd>() {
            let item_id = uuid::Uuid::new_v4().to_string();
            let written = self.add_item(&add.list_id, &item_id, add.item_text);
            return Some((add.list_id, Some(item_id), written));
        }
        if let Some(Ok(change)) = message.decode::<DeviceListItemChange>() {
            let written = self.change_item(&change).await;
            return Some((change.list_id, Some(change.item_id), written));
        }
        if let Some(Ok(remove)) = message.decode::<DeviceListItemRemove>() {
            let written = self.remove_item(&remove.list_id, &remove.item_id).await;
            return Some((remove.list_id, None, written));
        }
        if let Some(Ok(make)) = message.decode::<DeviceListMakePrivate>() {
            let written = self.move_list(&make.list_id, true).await;
            return Some((make.list_id, None, written));
        }
        if let Some(Ok(share)) = message.decode::<DeviceListShare>() {
            let written = self.move_list(&share.list_id, false).await;
            return Some((share.list_id, None, written));
        }
        None
    }

    /// Move a list to the signed-in person's log (`make_private`) or back to the
    /// household's. The list keeps its id and its lines; the server moves them and
    /// checks who may. Here the same rules decide whether the write is made at all:
    /// only the person who made a household list may make it private, and not the
    /// first "Shopping" list; only the owner of a private list may share it.
    async fn move_list(&self, list_id: &ListId, make_private: bool) -> Result<bool, PortError> {
        let Some(person) = self.own_person.clone() else {
            return Ok(false);
        };
        let Some(list) = self.held_list(list_id)? else {
            return Ok(false);
        };
        let allowed = if make_private {
            list.owner_person_id.is_none()
                && list.created_by_person_id.as_ref() == Some(&person)
                && list_id.0 != FIRST_SHOPPING_LIST
        } else {
            list.owner_person_id.as_ref() == Some(&person)
        };
        if !allowed {
            return Ok(false);
        }
        let to_owner = make_private.then_some(person);
        let to_log = to_owner.clone().map_or(LogId::Household, LogId::Person);
        let change = move_out_list_change(new_change_id(), log_of(&list), list_id, to_log);
        let moved = StoredList {
            owner_person_id: to_owner,
            ..list
        };
        self.store.write_lists_locally(
            self.store.reset_generation(),
            &[(moved, Vec::new())],
            &[],
            &[],
            &change,
        )
    }

    fn create(&self, list_id: &ListId, create: DeviceListCreate) -> Result<bool, PortError> {
        let name = create.list_name.trim().to_owned();
        let Some(kind) = parse_kind(&create.list_kind) else {
            return Ok(false);
        };
        if name.is_empty() {
            return Ok(false);
        }
        // A private list is the signed-in person's: without one it cannot be made.
        let owner = if create.private {
            let Some(person) = self.own_person.clone() else {
                return Ok(false);
            };
            Some(person)
        } else {
            None
        };
        let log = owner.clone().map_or(LogId::Household, LogId::Person);
        let change = create_list_change(new_change_id(), log, list_id, &name, kind);
        let list = StoredList {
            list_id: list_id.clone(),
            owner_person_id: owner,
            created_by_person_id: self.own_person.clone(),
            list_name: name,
            list_kind: kind_name(kind).to_owned(),
            list_version: Version(0),
        };
        self.store.write_lists_locally(
            self.store.reset_generation(),
            &[(list, Vec::new())],
            &[],
            &[],
            &change,
        )
    }

    async fn rename(&self, list_id: &ListId, name: String) -> Result<bool, PortError> {
        let name = name.trim().to_owned();
        let Some(list) = self.held_list(list_id)? else {
            return Ok(false);
        };
        if name.is_empty() {
            return Ok(false);
        }
        let (based_on, based_on_change) = self.list_base(&list).await?;
        let change = rename_list_change(
            new_change_id(),
            log_of(&list),
            list_id,
            &name,
            based_on,
            based_on_change,
        );
        let change = with_based_on_log(change, self.base_log(&list, based_on).await?);
        let renamed = StoredList {
            list_name: name,
            ..list
        };
        self.store.write_lists_locally(
            self.store.reset_generation(),
            &[(renamed, Vec::new())],
            &[],
            &[],
            &change,
        )
    }

    async fn change_kind(&self, list_id: &ListId, list_kind: &str) -> Result<bool, PortError> {
        let Some(kind) = parse_kind(list_kind) else {
            return Ok(false);
        };
        let Some(list) = self.held_list(list_id)? else {
            return Ok(false);
        };
        let (based_on, based_on_change) = self.list_base(&list).await?;
        let change = change_list_kind_change(
            new_change_id(),
            log_of(&list),
            list_id,
            kind,
            based_on,
            based_on_change,
        );
        let change = with_based_on_log(change, self.base_log(&list, based_on).await?);
        let changed = StoredList {
            list_kind: kind_name(kind).to_owned(),
            ..list
        };
        self.store.write_lists_locally(
            self.store.reset_generation(),
            &[(changed, Vec::new())],
            &[],
            &[],
            &change,
        )
    }

    async fn delete(&self, list_id: &ListId) -> Result<bool, PortError> {
        let Some(list) = self.held_list(list_id)? else {
            return Ok(false);
        };
        let (based_on, based_on_change) = self.list_base(&list).await?;
        let change = delete_list_change(
            new_change_id(),
            log_of(&list),
            list_id,
            based_on,
            based_on_change,
        );
        let change = with_based_on_log(change, self.base_log(&list, based_on).await?);
        self.store.write_lists_locally(
            self.store.reset_generation(),
            &[],
            std::slice::from_ref(list_id),
            &[],
            &change,
        )
    }

    fn add_item(
        &self,
        list_id: &ListId,
        item_id: &str,
        item_text: String,
    ) -> Result<bool, PortError> {
        let item_text = item_text.trim().to_owned();
        let Some(list) = self.list_with_lines_to_change(list_id)? else {
            return Ok(false);
        };
        if item_text.is_empty() {
            return Ok(false);
        }
        let position = self
            .store
            .stored_list_items(list_id)?
            .iter()
            .map(|item| item.position + 1)
            .max()
            .unwrap_or(0);
        let change = add_item_change(new_change_id(), log_of(&list), list_id, item_id, &item_text);
        let item = StoredListItem {
            item_id: item_id.to_owned(),
            item_text,
            ticked: false,
            position,
            added_by_person_id: self.own_person.clone(),
            added_at: now(),
            // The server gives it a version when it settles the add.
            item_version: Version(0),
        };
        self.store.write_lists_locally(
            self.store.reset_generation(),
            &[(list, vec![item])],
            &[],
            &[],
            &change,
        )
    }

    async fn change_item(&self, edit: &DeviceListItemChange) -> Result<bool, PortError> {
        if edit.ticked.is_none() && edit.item_text.is_none() {
            return Ok(false);
        }
        let Some(list) = self.list_with_lines_to_change(&edit.list_id)? else {
            return Ok(false);
        };
        let Some(item) = self
            .store
            .stored_list_items(&edit.list_id)?
            .into_iter()
            .find(|item| item.item_id == edit.item_id)
        else {
            return Ok(false);
        };
        let item_text = edit.item_text.as_ref().map(|text| text.trim().to_owned());
        if item_text.as_deref() == Some("") {
            return Ok(false);
        }
        // An item the server has not got yet is edited on its own add.
        let pending = self
            .pending(&item_key(&edit.list_id, &edit.item_id))
            .await?;
        // It names the latest change still waiting: a tick after an add names the
        // add, an untick after the tick names the tick.
        let (based_on, added_by_change) = match pending.last() {
            Some(latest) => (Version(0), Some(latest.change.clone())),
            None => (item.item_version, None),
        };
        let change = change_item_change(
            new_change_id(),
            log_of(&list),
            &edit.list_id,
            &edit.item_id,
            item_text.as_deref(),
            edit.ticked,
            based_on,
            added_by_change,
        );
        let change = with_based_on_log(change, self.base_log(&list, based_on).await?);
        let changed = StoredListItem {
            item_text: item_text.unwrap_or(item.item_text),
            ticked: edit.ticked.unwrap_or(item.ticked),
            ..item
        };
        self.store.write_lists_locally(
            self.store.reset_generation(),
            &[(list, vec![changed])],
            &[],
            &[],
            &change,
        )
    }

    async fn remove_item(&self, list_id: &ListId, item_id: &str) -> Result<bool, PortError> {
        let Some(list) = self.list_with_lines_to_change(list_id)? else {
            return Ok(false);
        };
        let Some(item) = self
            .store
            .stored_list_items(list_id)?
            .into_iter()
            .find(|item| item.item_id == item_id)
        else {
            return Ok(false);
        };
        let pending = self.pending(&item_key(list_id, item_id)).await?;
        let (based_on, based_on_change) = match pending.last() {
            Some(last) => (Version(0), Some(last.change.clone())),
            None => (item.item_version, None),
        };
        let change = remove_item_change(
            new_change_id(),
            log_of(&list),
            list_id,
            item_id,
            based_on,
            based_on_change,
        );
        let change = with_based_on_log(change, self.base_log(&list, based_on).await?);
        self.store.write_lists_locally(
            self.store.reset_generation(),
            &[],
            &[],
            &[(list_id.clone(), item_id.to_owned())],
            &change,
        )
    }

    /// The list, when the device holds it and may write to its lines: one that
    /// [`Self::held_list`] gives, or another person's list whose owner lets the
    /// signed-in person change it.
    pub fn list_with_lines_to_change(
        &self,
        list_id: &ListId,
    ) -> Result<Option<StoredList>, PortError> {
        if let Some(held) = self.held_list(list_id)? {
            return Ok(Some(held));
        }
        let may_change = self.store.list_shares()?.iter().any(|share| {
            &share.list_id == list_id
                && Some(&share.shared_with_person_id) == self.own_person.as_ref()
                && share.may_change
        });
        let mut lists = self.store.stored_lists()?.into_iter();
        Ok(lists.find(|list| may_change && &list.list_id == list_id))
    }

    /// The list, when the device holds it and may write to the list itself: a
    /// household list, or one of the signed-in person's own. Another person's list
    /// keeps its name and its kind, so such a write to it is not made at all.
    pub fn held_list(&self, list_id: &ListId) -> Result<Option<StoredList>, PortError> {
        Ok(self.store.stored_lists()?.into_iter().find(|list| {
            &list.list_id == list_id
                && (list.owner_person_id.is_none() || list.owner_person_id == self.own_person)
        }))
    }

    /// The version a list edit is based on, and the change it stands on. A list
    /// the device changed and the server has not settled has no version to base
    /// on yet: the edit stands on the device's latest change to it.
    pub async fn list_base(
        &self,
        list: &StoredList,
    ) -> Result<(Version, Option<ChangeId>), PortError> {
        let pending = self.pending(&list_key(&list.list_id)).await?;
        Ok(match pending.last() {
            Some(last) => (Version(0), Some(last.change.clone())),
            None => (list.list_version, None),
        })
    }

    /// The same for a line of a list.
    pub async fn item_base(
        &self,
        list_id: &ListId,
        item: &StoredListItem,
    ) -> Result<(Version, Option<ChangeId>), PortError> {
        let pending = self.pending(&item_key(list_id, &item.item_id)).await?;
        Ok(match pending.last() {
            Some(last) => (Version(0), Some(last.change.clone())),
            None => (item.item_version, None),
        })
    }

    /// The log the version an edit is based on comes from: where the device's copy of the
    /// list was settled. A list the device moved and the server has not settled yet is
    /// still the copy of the log it was first moved out of; otherwise it is the log the
    /// list is in. None for an edit on a pending change, which has no version.
    pub async fn base_log(
        &self,
        list: &StoredList,
        based_on: Version,
    ) -> Result<Option<LogId>, PortError> {
        if based_on == Version(0) {
            return Ok(None);
        }
        let pending = self.pending(&list_key(&list.list_id)).await?;
        Ok(Some(
            pending
                .into_iter()
                .find(|change| change.kind == LIST_MOVED_OUT)
                .map_or_else(|| log_of(list), |moved| moved.log),
        ))
    }

    /// The changes to one record that the server has not settled yet, oldest first.
    async fn pending(&self, record_key: &str) -> Result<Vec<Change>, PortError> {
        Ok(self
            .sync
            .waiting()
            .await?
            .into_iter()
            .filter(|change| change.record_key.as_deref() == Some(record_key))
            .collect())
    }
}

/// The log a list is kept in: the household's, or its owner's.
pub(crate) fn log_of(list: &StoredList) -> LogId {
    list.owner_person_id
        .clone()
        .map_or(LogId::Household, LogId::Person)
}

/// Every write is a change of its own, so a resend of one is the same change.
pub(crate) fn new_change_id() -> ChangeId {
    ChangeId(format!("list-{}", uuid::Uuid::new_v4()))
}
