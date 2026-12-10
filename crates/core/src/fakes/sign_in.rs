use std::sync::Mutex;

use crate::ports::PortError;
use crate::ports::storage::{KeptSignIn, SignInStore};

/// A [`SignInStore`] in memory. For tests only, never the store of a running app.
#[derive(Default)]
pub struct MemorySignIn {
    kept: Mutex<Option<KeptSignIn>>,
}

impl MemorySignIn {
    /// A store with no kept sign-in.
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl SignInStore for MemorySignIn {
    async fn kept(&self) -> Result<Option<KeptSignIn>, PortError> {
        Ok(self.kept.lock().unwrap().clone())
    }

    async fn keep(&self, sign_in: KeptSignIn) -> Result<(), PortError> {
        *self.kept.lock().unwrap() = Some(sign_in);
        Ok(())
    }

    async fn forget(&self) -> Result<(), PortError> {
        *self.kept.lock().unwrap() = None;
        Ok(())
    }
}
