//! For tests: a place that refuses its saves.

use std::sync::atomic::{AtomicUsize, Ordering};

use heem_core::ports::PortError;
use heem_protocol::device_copy::DeviceCopySaveFailure;

use super::{SaveFailureObserver, StoreError, StorePlace, WrittenFile};

/// A place that refuses its saves, as a full browser does, once those it still
/// takes are used up.
#[derive(Default)]
pub(crate) struct RefusingPlace {
    pub(crate) changes_told: AtomicUsize,
    pub(crate) saves_taken: AtomicUsize,
    /// How many more it takes once room was made.
    pub(crate) saves_in_new_room: AtomicUsize,
    /// How many it still refuses once room was made: a browser may free the room
    /// a little later.
    pub(crate) refusals_in_new_room: AtomicUsize,
    /// The refusals that are left of those.
    pub(crate) refusals_left: AtomicUsize,
    /// The database a clear empties. None: it refuses a clear too.
    #[cfg(test)]
    pub(crate) clears_file: Option<std::path::PathBuf>,
}

fn full() -> StoreError {
    StoreError {
        reason: DeviceCopySaveFailure::Full,
        message: "full".to_owned(),
    }
}

#[async_trait::async_trait]
impl StorePlace for RefusingPlace {
    fn database_changed(&self) {
        self.changes_told.fetch_add(1, Ordering::SeqCst);
    }

    async fn saved(&self) -> Result<(), StoreError> {
        let takes_it = |left: usize| left.checked_sub(1);
        let refused = self
            .refusals_left
            .try_update(Ordering::SeqCst, Ordering::SeqCst, takes_it);
        if refused.is_ok() {
            return Err(full());
        }
        self.saves_taken
            .try_update(Ordering::SeqCst, Ordering::SeqCst, takes_it)
            .map(drop)
            .map_err(|_| full())
    }

    async fn make_room(&self) -> Result<(), StoreError> {
        let new_room = self.saves_in_new_room.swap(0, Ordering::SeqCst);
        self.saves_taken.fetch_add(new_room, Ordering::SeqCst);
        let refusals = self.refusals_in_new_room.swap(0, Ordering::SeqCst);
        self.refusals_left.store(refusals, Ordering::SeqCst);
        Ok(())
    }

    #[cfg(test)]
    async fn clear(&self) -> Result<(), StoreError> {
        let path = self.clears_file.as_ref().ok_or_else(full)?;
        let connection = rusqlite::Connection::open(path)?;
        let tables: Vec<String> = connection
            .prepare(
                "SELECT name FROM sqlite_schema \
                 WHERE type = 'table' AND name NOT LIKE 'sqlite_%' \
                 ORDER BY sql LIKE 'CREATE VIRTUAL%' DESC",
            )?
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        connection.pragma_update(None, "foreign_keys", "OFF")?;
        for table in tables {
            // A virtual one took its own tables with it.
            connection.execute_batch(&format!("DROP TABLE IF EXISTS {table}"))?;
        }
        connection.pragma_update(None, "user_version", 0)?;
        Ok(())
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
