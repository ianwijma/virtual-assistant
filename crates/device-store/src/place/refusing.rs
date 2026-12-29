//! For tests: a place that refuses its saves.

use std::sync::atomic::{AtomicUsize, Ordering};

use heem_core::ports::PortError;

use super::{SaveFailureObserver, StorePlace, WrittenFile};

/// A place that refuses its saves, as a full browser does, once those it still
/// takes are used up.
#[derive(Default)]
pub(crate) struct RefusingPlace {
    pub(crate) changes_told: AtomicUsize,
    pub(crate) saves_taken: AtomicUsize,
}

#[async_trait::async_trait]
impl StorePlace for RefusingPlace {
    fn database_changed(&self) {
        self.changes_told.fetch_add(1, Ordering::SeqCst);
    }

    async fn saved(&self) -> Result<(), PortError> {
        let takes_it = |left: usize| left.checked_sub(1);
        self.saves_taken
            .try_update(Ordering::SeqCst, Ordering::SeqCst, takes_it)
            .map(drop)
            .map_err(|_| PortError::other("full"))
    }

    fn when_saved(&self, _then: Box<dyn FnOnce()>) {}

    fn observe_save_failures(&self, _observer: Box<dyn SaveFailureObserver>) {}

    async fn write_file(
        &self,
        _folder: &str,
        _file_name: &str,
        _content: &[u8],
    ) -> Result<Box<dyn WrittenFile>, PortError> {
        Err(PortError::other("full"))
    }

    async fn read_file(&self, _: &str, _: &str) -> Result<Option<Vec<u8>>, PortError> {
        Ok(None)
    }

    async fn remove_file(&self, _: &str, _: &str) -> Result<(), PortError> {
        Ok(())
    }

    fn drop_file(&self, _: &str, _: &str) {}

    async fn remove_folder(&self, _: &str) -> Result<(), PortError> {
        Ok(())
    }
}
