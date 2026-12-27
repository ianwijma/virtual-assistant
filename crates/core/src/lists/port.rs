//! The port for changing lists, on top of reading them and adding items.

use heem_protocol::ids::{ListId, PersonId};

use crate::ports::PortError;
use crate::ports::lists::{ListItem, ListKind, ListSummary, Lists};
use crate::ports::permission::{Actor, Owner};

/// Lists that can also be made and changed.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait ListEditor: Lists {
    /// Make a list.
    async fn create_list(
        &self,
        actor: &Actor,
        name: &str,
        kind: ListKind,
        owner: Owner,
    ) -> Result<ListSummary, PortError>;
    /// Change the text or the tick of one item.
    async fn change_item(
        &self,
        actor: &Actor,
        list: &ListId,
        item: &str,
        text: Option<&str>,
        ticked: Option<bool>,
    ) -> Result<ListItem, PortError>;
    /// Remove one item. Gives back the item as it was.
    async fn remove_item(
        &self,
        actor: &Actor,
        list: &ListId,
        item: &str,
    ) -> Result<ListItem, PortError>;
    /// Give a list a new name. Refused for a guest, and when another list this actor can
    /// see has that name.
    async fn rename_list(
        &self,
        actor: &Actor,
        list: &ListId,
        name: &str,
    ) -> Result<ListSummary, PortError>;
    /// Turn a list into a checklist or a note. The ticks of the items stay.
    async fn set_kind(
        &self,
        actor: &Actor,
        list: &ListId,
        kind: ListKind,
    ) -> Result<ListSummary, PortError>;
    /// The people this actor can share a list with: everyone else of the household.
    async fn share_people(&self, actor: &Actor) -> Result<Vec<SharePerson>, PortError>;
    /// The actor shares a private list of their own with one person, or changes what that
    /// person may do: look, or also change the items. The person gets a notification when
    /// they did not have the list yet.
    async fn share_list(
        &self,
        actor: &Actor,
        list: &ListId,
        with: &PersonId,
        may_change: bool,
    ) -> Result<(), PortError>;
    /// End the share of a list with one person. Its owner ends any share of it, and
    /// somebody it is shared with their own. False when it was not shared with them.
    async fn end_list_share(
        &self,
        actor: &Actor,
        list: &ListId,
        with: &PersonId,
    ) -> Result<bool, PortError>;
}

/// Somebody a list can be shared with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharePerson {
    /// The person.
    pub person: PersonId,
    /// Their name. Empty when they have none.
    pub name: String,
}
