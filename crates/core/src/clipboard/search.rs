//! The port the assistant uses to search a person's copy history.

use heem_protocol::clipboard::{ClipboardSearch, ClipboardSearchResult};
use heem_protocol::ids::PersonId;

use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// Searches the copy history of one person. The server fills it in.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait ClipboardSearchPort: SendOutsideWasm + SyncOutsideWasm {
    /// The items of `person`'s history that match, newest first.
    async fn search(
        &self,
        person: &PersonId,
        search: ClipboardSearch,
    ) -> Result<ClipboardSearchResult, PortError>;
}
