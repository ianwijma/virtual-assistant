use std::sync::Mutex;

use crate::ports::PortError;
use crate::ports::storage::LastPageStore;

/// A [`LastPageStore`] in memory. For tests only, never the store of a running app.
#[derive(Default)]
pub struct MemoryLastPage {
    kept: Mutex<Option<String>>,
}

impl MemoryLastPage {
    /// A store with no kept location.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl LastPageStore for MemoryLastPage {
    async fn kept(&self) -> Result<Option<String>, PortError> {
        Ok(self.kept.lock().unwrap().clone())
    }

    async fn keep(&self, location: String) -> Result<(), PortError> {
        *self.kept.lock().unwrap() = Some(location);
        Ok(())
    }

    async fn forget(&self) -> Result<(), PortError> {
        *self.kept.lock().unwrap() = None;
        Ok(())
    }
}
