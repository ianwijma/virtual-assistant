//! The assistant's search over the clipboard history, answered by the service.

use heem_core::clipboard::search::ClipboardSearchPort;
use heem_core::ports::PortError;
use heem_protocol::clipboard::{ClipboardSearch, ClipboardSearchResult};
use heem_protocol::ids::PersonId;

use super::service::ClipboardService;

#[async_trait::async_trait]
impl ClipboardSearchPort for ClipboardService {
    async fn search(
        &self,
        person: &PersonId,
        search: ClipboardSearch,
    ) -> Result<ClipboardSearchResult, PortError> {
        ClipboardService::search(self, person, search)
    }
}
