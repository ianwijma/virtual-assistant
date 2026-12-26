use std::sync::Mutex;

use heem_protocol::ids::{ChangeId, Version};
use heem_protocol::sync::Change;

use crate::ports::PortError;
use crate::ports::storage::OutboxStore;

/// An [`OutboxStore`] in memory. For tests only, never the store of a running app.
#[derive(Default)]
pub struct MemoryOutbox {
    waiting: Mutex<Vec<Change>>,
}

impl MemoryOutbox {
    /// An empty outbox.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl OutboxStore for MemoryOutbox {
    async fn add(&self, change: Change) -> Result<(), PortError> {
        self.waiting.lock().unwrap().push(change);
        Ok(())
    }

    async fn waiting(&self) -> Result<Vec<Change>, PortError> {
        Ok(self.waiting.lock().unwrap().clone())
    }

    async fn remove(&self, change_ids: Vec<ChangeId>) -> Result<(), PortError> {
        self.waiting
            .lock()
            .unwrap()
            .retain(|change| !change_ids.contains(&change.change));
        Ok(())
    }

    async fn rebase(&self, change_id: &ChangeId, based_on: Version) -> Result<(), PortError> {
        for change in self.waiting.lock().unwrap().iter_mut() {
            if &change.change == change_id {
                change.based_on = Some(based_on);
            }
        }
        Ok(())
    }
}
