//! The lists service: what the assistant's tools do to the lists.

use std::sync::{Arc, OnceLock};

use heem_core::lists::{
    FIRST_SHOPPING_LIST, LIST_CREATED, LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_ITEM_REMOVED,
    LIST_KIND_CHANGED, LIST_RENAMED, ListCreated, ListEditor, ListItemAdded, ListItemChanged,
    ListItemRemoved, ListKindChanged, ListRenamed, SharePerson, item_key, kind_name, list_key,
};
use heem_core::notifications::{NotificationSender, SendRequest, SendTarget};
use heem_core::ports::PortError;
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::ports::lists::{ListItem, ListKind, ListSummary, Lists};
use heem_core::ports::permission::{Actor, Owner};
use heem_protocol::ids::{ListId, LogId, PersonId};
use heem_protocol::notifications::{ListRef, Notification, NotificationKind, NotificationOwner};

use super::store::SqliteListStore;
use crate::connection::Registry;
use crate::db::shares::ShareChange;
use crate::identity::secrets::new_id;
use crate::notifications::NotificationService;

/// The lists, for the assistant. Every change goes through the store, so it is in the
/// event log for the devices and in the tables for the assistant.
pub struct ListService {
    pub(super) store: Arc<SqliteListStore>,
    /// The live connections, woken when a change is stored so the followers
    /// read it now.
    connections: Option<Arc<Registry>>,
    /// Tells a person that a list is shared with them. Set once, when the server starts:
    /// the notifications are made after the lists.
    notifications: OnceLock<Arc<NotificationService>>,
}

impl ListService {
    /// A service over the store.
    pub fn new(store: Arc<SqliteListStore>) -> Self {
        Self {
            store,
            connections: None,
            notifications: OnceLock::new(),
        }
    }

    /// Tell a person through these notifications that a list is shared with them.
    pub fn set_notifications(&self, notifications: Arc<NotificationService>) {
        let _ = self.notifications.set(notifications);
    }

    /// Wake these connections after every stored change.
    pub fn with_connections(mut self, connections: Arc<Registry>) -> Self {
        self.connections = Some(connections);
        self
    }

    /// Make the household checklist `Shopping` when it is not there yet. It is a normal
    /// `list.created` event, so every device sees it.
    pub fn create_household_shopping(&self) -> Result<(), PortError> {
        let list = ListId(FIRST_SHOPPING_LIST.to_string());
        if self.store.list(&list)?.is_some() {
            return Ok(());
        }
        let event = NewEvent {
            change: None,
            kind: LIST_CREATED.to_string(),
            record_key: Some(list_key(&list)),
            based_on: None,
            creates_record: true,
            by: None,
            data: payload(ListCreated {
                list_id: list,
                list_name: "Shopping".to_string(),
                list_kind: kind_name(ListKind::Checklist).to_string(),
            }),
        };
        self.store.record(&LogId::Household, event)?;
        Ok(())
    }

    /// The list, when this actor may see it.
    pub fn visible(&self, actor: &Actor, list: &ListId) -> Result<ListSummary, PortError> {
        let summary = self
            .store
            .list(list)?
            .ok_or_else(|| PortError::not_found("no such list"))?;
        let allowed = match (&summary.owner, &actor.person) {
            (Owner::Household, _) => true,
            (Owner::Person(_), None) => false,
            (Owner::Person(owner), Some(person)) => {
                owner == person || self.store.may_change_shared(list, owner, person)?.is_some()
            }
        };
        if allowed {
            Ok(summary)
        } else {
            Err(PortError::not_found("no such list"))
        }
    }

    /// The list, when this actor may change its items.
    fn changeable(&self, actor: &Actor, list: &ListId) -> Result<ListSummary, PortError> {
        let summary = self.visible(actor, list)?;
        if let (Owner::Person(owner), Some(person)) = (&summary.owner, &actor.person)
            && owner != person
            && self.store.may_change_shared(list, owner, person)? != Some(true)
        {
            return Err(PortError::refused(
                "somebody else shares this list with the person, to look at only; \
                 its owner can let them change it",
            ));
        }
        Ok(summary)
    }

    /// The list, when it is no private list of somebody else: a list that is shared with
    /// this actor keeps its name and its kind.
    fn not_of_another(&self, actor: &Actor, list: &ListId) -> Result<ListSummary, PortError> {
        let summary = self.visible(actor, list)?;
        match &summary.owner {
            Owner::Person(owner) if actor.person.as_ref() != Some(owner) => Err(
                PortError::refused("only the owner of this list may do that"),
            ),
            _ => Ok(summary),
        }
    }

    fn wake(&self) {
        if let Some(connections) = &self.connections {
            connections.wake_all();
        }
    }

    /// Tell a person that `list` is shared with them. The share stands without it, so an
    /// error is only logged.
    async fn tell_shared(&self, actor: &Actor, list: &ListSummary, with: &PersonId) {
        let Some(notifications) = self.notifications.get() else {
            return;
        };
        let name = self
            .store
            .members()
            .unwrap_or_default()
            .into_iter()
            .find(|member| actor.person.as_ref() == Some(&member.person))
            .map(|member| member.name)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Somebody".to_string());
        let request = SendRequest {
            target: SendTarget::Person(with.0.clone()),
            title: format!("{name} shared a list with you"),
            body: list.name.clone(),
            announcement: false,
            kind: NotificationKind::Notification,
            timer_ring: None,
            list_ref: Some(ListRef {
                list_id: list.id.clone(),
            }),
            sent_by_assistant: None,
        };
        if let Err(error) = notifications.send(actor, request).await {
            tracing::warn!("a person could not be told of a shared list: {error}");
        }
        // The share may have ended while the notice was made.
        self.take_back_notices();
    }

    /// Take back every notice a person has not seen that names a list they do not see any
    /// more: its share ended, it was deleted, or its owner was removed. Call it after any of
    /// these.
    pub fn take_back_notices(&self) {
        let Some(notifications) = self.notifications.get() else {
            return;
        };
        let unseen = |notice: &Notification| match &notice.owner {
            NotificationOwner::Person { person } => {
                notice.list_ref.is_some() && !notice.seen_by.contains(person)
            }
            NotificationOwner::Household => false,
        };
        for id in notifications.ids_where(unseen) {
            let Some(notice) = notifications.notification(&id) else {
                continue;
            };
            let (NotificationOwner::Person { person }, Some(list)) =
                (&notice.owner, &notice.list_ref)
            else {
                continue;
            };
            let taken_back = match self.store.is_visible_to(&list.list_id, person) {
                Ok(true) => Ok(()),
                Ok(false) => notifications.remove_notification(&id),
                Err(error) => Err(error),
            };
            if let Err(error) = taken_back {
                tracing::warn!("the notice of a list could not be taken back: {error}");
            }
        }
    }

    fn record(
        &self,
        actor: &Actor,
        owner: &Owner,
        kind: &str,
        record_key: String,
        data: serde_json::Value,
    ) -> Result<(), PortError> {
        let log = match owner {
            Owner::Household => LogId::Household,
            Owner::Person(person) => LogId::Person(person.clone()),
        };
        let event = NewEvent {
            change: None,
            kind: kind.to_string(),
            record_key: Some(record_key),
            based_on: None,
            creates_record: false,
            by: actor.person.clone(),
            data,
        };
        match self.store.record(&log, event)? {
            Appended::Stored(_) | Appended::Duplicate(_) => {
                self.wake();
                Ok(())
            }
            Appended::Refused { .. } => Err(PortError::refused(
                "someone else changed that first, or it does not fit the list",
            )),
        }
    }

    /// The items of the list this actor may see, read together with the owner check.
    fn visible_items(&self, actor: &Actor, list: &ListId) -> Result<Vec<ListItem>, PortError> {
        self.store
            .items_visible_to(list, actor.person.as_ref())?
            .ok_or_else(|| PortError::not_found("no such list"))
    }

    fn item(&self, actor: &Actor, list: &ListId, item: &str) -> Result<ListItem, PortError> {
        self.visible_items(actor, list)?
            .into_iter()
            .find(|candidate| candidate.id == item)
            .ok_or_else(|| PortError::not_found("no such item"))
    }
}

fn payload<T: serde::Serialize>(value: T) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or_default()
}

#[async_trait::async_trait]
impl Lists for ListService {
    async fn lists(&self, actor: &Actor) -> Result<Vec<ListSummary>, PortError> {
        self.store.visible_lists(actor.person.as_ref())
    }

    async fn add_item(
        &self,
        actor: &Actor,
        list: &ListId,
        text: &str,
    ) -> Result<ListItem, PortError> {
        let summary = self.changeable(actor, list)?;
        let item = format!("item-{}", new_id());
        self.record(
            actor,
            &summary.owner,
            LIST_ITEM_ADDED,
            item_key(list, &item),
            payload(ListItemAdded {
                list_id: list.clone(),
                item_id: item.clone(),
                item_text: text.to_string(),
            }),
        )?;
        self.item(actor, list, &item)
    }

    async fn items(&self, actor: &Actor, list: &ListId) -> Result<Vec<ListItem>, PortError> {
        self.visible_items(actor, list)
    }
}

#[async_trait::async_trait]
impl ListEditor for ListService {
    async fn create_list(
        &self,
        actor: &Actor,
        name: &str,
        kind: ListKind,
        owner: Owner,
    ) -> Result<ListSummary, PortError> {
        if let Owner::Person(person) = &owner
            && actor.person.as_ref() != Some(person)
        {
            return Err(PortError::refused(
                "a private list belongs to the person asking",
            ));
        }
        let list = ListId(format!("list-{}", new_id()));
        self.record(
            actor,
            &owner,
            LIST_CREATED,
            list_key(&list),
            payload(ListCreated {
                list_id: list.clone(),
                list_name: name.to_string(),
                list_kind: kind_name(kind).to_string(),
            }),
        )?;
        self.visible(actor, &list)
    }

    async fn change_item(
        &self,
        actor: &Actor,
        list: &ListId,
        item: &str,
        text: Option<&str>,
        ticked: Option<bool>,
    ) -> Result<ListItem, PortError> {
        let summary = self.changeable(actor, list)?;
        self.item(actor, list, item)?;
        self.record(
            actor,
            &summary.owner,
            LIST_ITEM_CHANGED,
            item_key(list, item),
            payload(ListItemChanged {
                list_id: list.clone(),
                item_id: item.to_string(),
                item_text: text.map(str::to_string),
                ticked,
                added_by_change: None,
                based_on_log: None,
            }),
        )?;
        self.item(actor, list, item)
    }

    async fn remove_item(
        &self,
        actor: &Actor,
        list: &ListId,
        item: &str,
    ) -> Result<ListItem, PortError> {
        let summary = self.changeable(actor, list)?;
        let removed = self.item(actor, list, item)?;
        self.record(
            actor,
            &summary.owner,
            LIST_ITEM_REMOVED,
            item_key(list, item),
            payload(ListItemRemoved {
                list_id: list.clone(),
                item_id: item.to_string(),
                based_on_change: None,
                based_on_log: None,
            }),
        )?;
        Ok(removed)
    }

    async fn rename_list(
        &self,
        actor: &Actor,
        list: &ListId,
        name: &str,
    ) -> Result<ListSummary, PortError> {
        let summary = self.not_of_another(actor, list)?;
        if actor.person.is_none() {
            return Err(PortError::refused(
                "only a person the assistant recognises may rename a list",
            ));
        }
        let name = name.trim();
        if name.is_empty() {
            return Err(PortError::refused("a list needs a name"));
        }
        if name == summary.name {
            return Ok(summary);
        }
        let taken = self
            .store
            .visible_lists(actor.person.as_ref())?
            .into_iter()
            .any(|other| other.id != *list && other.name.to_lowercase() == name.to_lowercase());
        if taken {
            return Err(PortError::refused(format!(
                "there is already a list called {name}; ask for another name"
            )));
        }
        self.record(
            actor,
            &summary.owner,
            LIST_RENAMED,
            list_key(list),
            payload(ListRenamed {
                list_id: list.clone(),
                list_name: name.to_string(),
                based_on_change: None,
                based_on_log: None,
            }),
        )?;
        self.visible(actor, list)
    }

    async fn set_kind(
        &self,
        actor: &Actor,
        list: &ListId,
        kind: ListKind,
    ) -> Result<ListSummary, PortError> {
        let summary = self.not_of_another(actor, list)?;
        self.record(
            actor,
            &summary.owner,
            LIST_KIND_CHANGED,
            list_key(list),
            payload(ListKindChanged {
                list_id: list.clone(),
                list_kind: kind_name(kind).to_string(),
                based_on_change: None,
                based_on_log: None,
            }),
        )?;
        self.visible(actor, list)
    }

    async fn share_people(&self, actor: &Actor) -> Result<Vec<SharePerson>, PortError> {
        let mut members = self.store.members()?;
        members.retain(|member| actor.person.as_ref() != Some(&member.person));
        Ok(members)
    }

    async fn share_list(
        &self,
        actor: &Actor,
        list: &ListId,
        with: &PersonId,
        may_change: bool,
    ) -> Result<(), PortError> {
        let summary = self.visible(actor, list)?;
        let Some(person) = &actor.person else {
            return Err(PortError::refused(
                "only a person the assistant recognises may share a list",
            ));
        };
        let change = self.store.share(list, person, with, may_change)?;
        if change != ShareChange::Unchanged {
            self.wake();
        }
        if change == ShareChange::Started {
            self.tell_shared(actor, &summary, with).await;
        }
        Ok(())
    }

    async fn end_list_share(
        &self,
        actor: &Actor,
        list: &ListId,
        with: &PersonId,
    ) -> Result<bool, PortError> {
        let summary = self.visible(actor, list)?;
        let (Owner::Person(owner), Some(person)) = (&summary.owner, &actor.person) else {
            return Err(PortError::refused(
                "everybody in the household has this list",
            ));
        };
        if person != owner && person != with {
            return Err(PortError::refused(
                "only the owner of this list may do that",
            ));
        }
        let ended = self.store.end_share(list, owner, with, person)?;
        if ended {
            self.take_back_notices();
            self.wake();
        }
        Ok(ended)
    }
}
