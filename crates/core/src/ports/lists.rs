//! Lists, such as the shopping list. The lists module of the server (S3) fills it in.

use heem_protocol::ids::{ListId, PersonId, Timestamp};

use super::permission::{Actor, Owner};
use super::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// What a list holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    /// Items that can be ticked.
    Checklist,
    /// Plain text.
    Note,
}

/// A list in an overview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListSummary {
    /// The list's id.
    pub id: ListId,
    /// The list's name.
    pub name: String,
    /// What the list holds.
    pub kind: ListKind,
    /// Who owns the list.
    pub owner: Owner,
}

/// One item of a checklist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    /// The item's id.
    pub id: String,
    /// The text.
    pub text: String,
    /// The item is ticked.
    pub done: bool,
    /// Who added it.
    pub added_by: Option<PersonId>,
    /// When it was added.
    pub added_at: Timestamp,
}

/// The lists.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Lists: SendOutsideWasm + SyncOutsideWasm {
    /// The lists this actor may see.
    async fn lists(&self, actor: &Actor) -> Result<Vec<ListSummary>, PortError>;
    /// Add one item to a checklist.
    async fn add_item(
        &self,
        actor: &Actor,
        list: &ListId,
        text: &str,
    ) -> Result<ListItem, PortError>;
    /// The items of one list.
    async fn items(&self, actor: &Actor, list: &ListId) -> Result<Vec<ListItem>, PortError>;
}
