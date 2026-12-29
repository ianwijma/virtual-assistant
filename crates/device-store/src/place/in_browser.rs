//! The store of the web app: the browser's IndexedDB, through
//! `heem-browser-database`. SQLite works in memory there, so each write is
//! stored by a save, and undone when the browser refuses it.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use heem_browser_database::{BrowserDatabase, DatabaseError};
use heem_core::ports::PortError;
use heem_protocol::device_copy::DeviceCopySaveFailure;
use rusqlite::Connection;
use wasm_bindgen_futures::spawn_local;

use super::{
    FETCHED_FILES, SaveFailureObserver, StoreError, StorePlace, WrittenFile,
    drop_rows_without_file, named_files,
};

impl From<DatabaseError> for StoreError {
    fn from(error: DatabaseError) -> Self {
        Self {
            reason: reason_of(&error),
            message: error.to_string(),
        }
    }
}

fn reason_of(error: &DatabaseError) -> DeviceCopySaveFailure {
    match error {
        DatabaseError::NoStorage => DeviceCopySaveFailure::NoStorage,
        DatabaseError::Full => DeviceCopySaveFailure::Full,
        DatabaseError::PlaceTaken => DeviceCopySaveFailure::PlaceTaken,
        DatabaseError::Damaged(_) => DeviceCopySaveFailure::Damaged,
        // Not a lost place: the page then offers to try again, and does not start
        // another core by itself.
        DatabaseError::NoAnswer | DatabaseError::Other(_) => DeviceCopySaveFailure::Other,
    }
}

fn port_error(error: DatabaseError) -> PortError {
    StoreError::from(error).into()
}

/// Tells the observer of a failure, once for writes that failed together.
#[derive(Default)]
struct SaveFailures {
    observer: RefCell<Option<Rc<dyn SaveFailureObserver>>>,
    /// What was told since the last write began.
    told: Cell<Option<DeviceCopySaveFailure>>,
}

impl SaveFailures {
    /// A new write begins, so its failure is news. A taken place stays taken.
    fn write_begins(&self) {
        if self.told.get() != Some(DeviceCopySaveFailure::PlaceTaken) {
            self.told.set(None);
        }
    }

    fn tell(&self, error: &DatabaseError) {
        let reason = reason_of(error);
        let is_news = match self.told.get() {
            None => true,
            // It ends everything, so it is told after any other failure too.
            Some(told) => reason == DeviceCopySaveFailure::PlaceTaken && told != reason,
        };
        if !is_news {
            return;
        }
        self.told.set(Some(reason));
        // Not borrowed while the observer runs.
        let observer = self.observer.borrow().clone();
        if let Some(observer) = observer {
            observer(reason);
        }
    }
}

/// Remove the kept files no row names, and the rows whose file is gone though
/// home can send it again. A tab that was closed, or lost its place, between a
/// file and its row leaves the first, and one that made room the second. Only
/// while nothing else is written.
pub(crate) async fn match_files_and_rows(
    database: &BrowserDatabase,
    connection: &Connection,
) -> Result<(), StoreError> {
    let named = named_files(connection)?;
    let matched = async {
        let kept: HashSet<_> = database.kept_files().await?.into_iter().collect();
        drop_rows_without_file(connection, &kept)?;
        for (folder, file_name) in kept.difference(&named) {
            database.remove_file(folder, file_name).await?;
        }
        Ok::<(), StoreError>(database.save().await?)
    };
    match matched.await {
        Err(error) if error.reason == DeviceCopySaveFailure::PlaceTaken => Err(error),
        // The next opening tries again.
        Err(error) => {
            eprintln!("heem: files and rows that do not match: {error}");
            Ok(())
        }
        Ok(()) => Ok(()),
    }
}

/// A database in the browser, with the kept files next to it.
pub(crate) struct BrowserPlace {
    database: Rc<BrowserDatabase>,
    failures: Rc<SaveFailures>,
    /// See `DeviceStore::close`: no new file is written from then on, also by
    /// work that began before it.
    store_closed: Arc<AtomicBool>,
}

impl BrowserPlace {
    pub(crate) fn new(database: BrowserDatabase, store_closed: Arc<AtomicBool>) -> Self {
        let failures: Rc<SaveFailures> = Rc::default();
        // Whatever finds out that the place is taken, also a read or a write
        // nobody waits for. A later write already fails at SQLite's lock.
        let taken = database.place_taken();
        spawn_local({
            let failures = failures.clone();
            async move {
                if taken.await {
                    failures.tell(&DatabaseError::PlaceTaken);
                }
            }
        });
        Self {
            database: Rc::new(database),
            failures,
            store_closed,
        }
    }

    /// The result of a write to the kept files, told when it failed.
    fn told<T>(&self, result: Result<T, DatabaseError>) -> Result<T, PortError> {
        result.map_err(|error| {
            self.failures.tell(&error);
            port_error(error)
        })
    }
}

#[async_trait::async_trait(?Send)]
impl StorePlace for BrowserPlace {
    fn database_changed(&self) {
        self.failures.write_begins();
        let save = self.database.save();
        let failures = self.failures.clone();
        spawn_local(async move {
            if let Err(error) = save.await {
                failures.tell(&error);
            }
        });
    }

    async fn saved(&self) -> Result<(), StoreError> {
        // The write itself started a save, which tells the observer.
        Ok(self.database.save().await?)
    }

    async fn make_room(&self) -> Result<(), StoreError> {
        let folders = FETCHED_FILES.map(|(folder, ..)| folder);
        Ok(self.database.remove_folders_without_room(&folders).await?)
    }

    async fn clear(&self) -> Result<(), StoreError> {
        Ok(self.database.clear().await?)
    }

    async fn is_taken(&self) -> bool {
        matches!(
            self.database.check_place().await,
            Err(DatabaseError::PlaceTaken)
        )
    }

    fn when_saved(&self, then: Box<dyn FnOnce()>) {
        let save = self.database.save();
        spawn_local(async move {
            if save.await.is_ok() {
                then();
            }
        });
    }

    fn observe_save_failures(&self, observer: Box<dyn SaveFailureObserver>) {
        self.failures.observer.replace(Some(Rc::from(observer)));
    }

    async fn write_file(
        &self,
        folder: &str,
        file_name: &str,
        content: &[u8],
    ) -> Result<Box<dyn WrittenFile>, PortError> {
        if self.store_closed.load(Ordering::SeqCst) {
            return Err(PortError::other("device store: closed"));
        }
        self.failures.write_begins();
        // A name of its own, so that this file never replaces the one a row
        // names, and its late removal never takes another one away.
        let file = FileInBrowser {
            database: self.database.clone(),
            folder: folder.to_owned(),
            file_name: format!("{file_name}-{}", uuid::Uuid::new_v4()),
            is_published: false,
        };
        let written = self.database.write_file(folder, &file.file_name, content);
        self.told(written.await)?;
        Ok(Box::new(file))
    }

    async fn read_file(&self, folder: &str, file_name: &str) -> Result<Option<Vec<u8>>, PortError> {
        let content = self.database.read_file(folder, file_name).await;
        content.map_err(port_error)
    }

    async fn remove_file(&self, folder: &str, file_name: &str) -> Result<(), PortError> {
        self.failures.write_begins();
        let removed = self.database.remove_file(folder, file_name).await;
        self.told(removed)
    }

    fn drop_file(&self, folder: &str, file_name: &str) {
        let database = self.database.clone();
        let (folder, file_name) = (folder.to_owned(), file_name.to_owned());
        // One that stays behind goes at the next opening: no row names it.
        spawn_local(async move {
            let _ = database.remove_file(&folder, &file_name).await;
        });
    }

    async fn remove_folder(&self, folder: &str) -> Result<(), PortError> {
        self.failures.write_begins();
        let removed = self.database.remove_folder(folder).await;
        self.told(removed)
    }
}

/// A file the browser stores under its final name at once. Dropped before it is
/// published it goes again, also when the write still runs: the browser keeps
/// the order.
struct FileInBrowser {
    database: Rc<BrowserDatabase>,
    folder: String,
    file_name: String,
    is_published: bool,
}

impl WrittenFile for FileInBrowser {
    fn file_name(&self) -> &str {
        &self.file_name
    }

    fn publish(mut self: Box<Self>) -> Result<(), PortError> {
        self.is_published = true;
        Ok(())
    }
}

impl Drop for FileInBrowser {
    fn drop(&mut self) {
        if self.is_published {
            return;
        }
        let database = self.database.clone();
        let folder = std::mem::take(&mut self.folder);
        let file_name = std::mem::take(&mut self.file_name);
        spawn_local(async move {
            let _ = database.remove_file(&folder, &file_name).await;
        });
    }
}
