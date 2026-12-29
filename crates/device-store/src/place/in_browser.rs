//! The store of the web app: the browser's IndexedDB, through
//! `heem-browser-database`. SQLite works in memory there, so each write is
//! stored by a save, and undone when the browser refuses it.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::Rc;

use heem_browser_database::{BrowserDatabase, DatabaseError};
use heem_core::ports::PortError;
use heem_protocol::device_copy::DeviceCopySaveFailure;
use wasm_bindgen_futures::spawn_local;

use super::{SaveFailureObserver, StorePlace, WrittenFile};

/// Why the store could not be opened in the browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserOpenError {
    /// The kind of failure.
    pub reason: DeviceCopySaveFailure,
    /// The same in words, for a log.
    pub message: String,
}

impl fmt::Display for BrowserOpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "device store: {}", self.message)
    }
}

impl std::error::Error for BrowserOpenError {}

impl From<DatabaseError> for BrowserOpenError {
    fn from(error: DatabaseError) -> Self {
        Self {
            reason: reason_of(&error),
            message: error.to_string(),
        }
    }
}

impl From<PortError> for BrowserOpenError {
    fn from(error: PortError) -> Self {
        Self {
            reason: DeviceCopySaveFailure::Other,
            message: error.message,
        }
    }
}

fn reason_of(error: &DatabaseError) -> DeviceCopySaveFailure {
    match error {
        DatabaseError::NoStorage => DeviceCopySaveFailure::NoStorage,
        DatabaseError::Full => DeviceCopySaveFailure::Full,
        DatabaseError::PlaceTaken => DeviceCopySaveFailure::PlaceTaken,
        DatabaseError::Other(_) => DeviceCopySaveFailure::Other,
    }
}

fn port_error(error: DatabaseError) -> PortError {
    PortError::other(format!("device store: {error}"))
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
        if self.told.get().is_some() {
            return;
        }
        let reason = reason_of(error);
        self.told.set(Some(reason));
        // Not borrowed while the observer runs.
        let observer = self.observer.borrow().clone();
        if let Some(observer) = observer {
            observer(reason);
        }
    }
}

/// A database in the browser, with the kept files next to it.
pub(crate) struct BrowserPlace {
    database: Rc<BrowserDatabase>,
    failures: Rc<SaveFailures>,
}

impl BrowserPlace {
    pub(crate) fn new(database: BrowserDatabase) -> Self {
        Self {
            database: Rc::new(database),
            failures: Rc::default(),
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

    async fn saved(&self) -> Result<(), PortError> {
        // The write itself started a save, which tells the observer.
        self.database.save().await.map_err(port_error)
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
        self.failures.write_begins();
        let written = self.database.write_file(folder, file_name, content).await;
        self.told(written)?;
        Ok(Box::new(FileInBrowser {
            database: self.database.clone(),
            folder: folder.to_owned(),
            file_name: file_name.to_owned(),
            is_published: false,
        }))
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

    async fn remove_folder(&self, folder: &str) -> Result<(), PortError> {
        self.failures.write_begins();
        let removed = self.database.remove_folder(folder).await;
        self.told(removed)
    }
}

/// A file the browser has stored under its final name already.
struct FileInBrowser {
    database: Rc<BrowserDatabase>,
    folder: String,
    file_name: String,
    is_published: bool,
}

impl WrittenFile for FileInBrowser {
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
