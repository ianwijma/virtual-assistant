//! The database as the app uses it: open, connect, save, and the kept files.
//!
//! What writes to the browser's storage runs in a task of its own, so a caller
//! that stops waiting does not stop the write.

use std::future::Future;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use futures::channel::oneshot;
use js_sys::{Array, Uint8Array};
use rusqlite::Connection;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{IdbDatabase, IdbKeyRange, IdbObjectStore, IdbRequest};

use crate::DatabaseError;
use crate::block_file::{BlockFile, BlocksToStore};
use crate::database_file::{DatabaseFile, SaveRequest, SharedFile, lock_file};
use crate::indexed_db::{
    DATABASE_BLOCKS, DATABASE_SIZE, EventCallback, KEPT_FILES, Opener, RunningTransaction,
    SIZE_KEY, StorageRequest, TransactionKind, delete_database, from_js, open_database, request_on,
    start_transaction, stopped,
};
use crate::vfs;

/// A SQLite database that is kept in this browser, with files next to it.
pub struct BrowserDatabase {
    name: String,
    storage: Rc<Storage>,
}

/// What a write needs until it has ended, also when the database is dropped.
struct Storage {
    database: IdbDatabase,
    opener: Opener,
    file: SharedFile,
    /// Runs when another tab deletes the database. That waits for every tab
    /// that has it open, so this one lets go of it, and of the place.
    _on_version_change: EventCallback,
}

impl Drop for Storage {
    fn drop(&mut self) {
        self.database.set_onversionchange(None);
        self.database.close();
    }
}

impl BrowserDatabase {
    /// Open the database called `name`, and make it when there is none. It is
    /// taken from whoever had it open, without asking.
    pub async fn open(name: &str) -> Result<Self, DatabaseError> {
        let name = name.to_owned();
        in_own_task(async move {
            let storage = Storage::open(&name).await?;
            vfs::add_database(&name, storage.file.clone())?;
            Ok(Self {
                name,
                storage: Rc::new(storage),
            })
        })
        .await
    }

    /// The name to open a connection with, together with
    /// [`VFS_NAME`](crate::VFS_NAME). [`Self::connect`] does both.
    pub fn file_name(&self) -> &str {
        &self.name
    }

    /// Open the connection, ready for use. There can be one at a time.
    pub fn connect(&self) -> Result<Connection, DatabaseError> {
        if lock_file(&self.storage.file).place_is_taken() {
            return Err(DatabaseError::PlaceTaken);
        }
        vfs::connect(&self.name)
    }

    /// Clear what the browser keeps under `name`, without reading it: also when
    /// it is damaged, or when there is no room left. It is taken from whoever
    /// has it open, also from a paused tab. Done means that the browser stored
    /// it. When there is nothing under this name, an empty database stays.
    ///
    /// Where the browser cannot clear the stores, such as when one is missing,
    /// the whole IndexedDB database is deleted. That fails with
    /// [`DatabaseError::NoAnswer`] while a paused tab has it open.
    pub async fn clear_stored(name: &str) -> Result<(), DatabaseError> {
        let name = name.to_owned();
        in_own_task(async move {
            match clear_stores(&name).await {
                // A delete would get no answer either.
                Err(
                    error @ (DatabaseError::NoStorage
                    | DatabaseError::PlaceTaken
                    | DatabaseError::NoAnswer),
                ) => Err(error),
                Err(_) => delete_database(&name).await,
                Ok(()) => Ok(()),
            }
        })
        .await
    }

    /// Store everything written before this call. The call itself starts it,
    /// and the write goes on when the future is dropped.
    ///
    /// Call it in the same step as the write it is for, with no `await` between
    /// them. When a save fails, everything that is not stored is undone, also
    /// what was written after it.
    pub fn save(&self) -> impl Future<Output = Result<(), DatabaseError>> + use<> {
        let request = lock_file(&self.storage.file).request_save();
        self.answer(request)
    }

    /// Empty the database and remove all kept files, also when there is no room
    /// left. The connection then sees an empty database. Nothing else may use
    /// the database meanwhile.
    ///
    /// When it fails everything is still there, or, where there was no room, the
    /// browser may already have nothing left of it. Use the database no more
    /// then: it still holds what the browser may not.
    pub async fn clear(&self) -> Result<(), DatabaseError> {
        match self.start_clear().await {
            Err(DatabaseError::Full) => {}
            done => return done,
        }
        self.run(TransactionKind::MakeRoom, clear_requests())
            .await?;
        self.start_clear().await
    }

    /// A clear that is stored with the saves, all or nothing. Like
    /// [`Self::save`], the call itself starts it.
    fn start_clear(&self) -> impl Future<Output = Result<(), DatabaseError>> + use<> {
        let request = lock_file(&self.storage.file).request_clear();
        self.answer(request)
    }

    fn answer(
        &self,
        request: SaveRequest,
    ) -> impl Future<Output = Result<(), DatabaseError>> + use<> {
        Storage::start_next_write(&self.storage);
        async move {
            match request {
                SaveRequest::Answered(answer) => answer,
                SaveRequest::Waits(answer) => answer.await.unwrap_or_else(stopped),
            }
        }
    }

    /// Wait until a newer opener turns out to have the database, whichever read
    /// or write finds out. `false` when this database is dropped before that.
    pub fn place_taken(&self) -> impl Future<Output = bool> + use<> {
        let taken = lock_file(&self.storage.file).wait_for_taken_place();
        async move { taken.await.is_ok() }
    }

    /// Ask the browser now whether a newer opener has the database. An error of
    /// another kind says nothing about that.
    pub async fn check_place(&self) -> Result<(), DatabaseError> {
        // Any read finds it out. This is the smallest one.
        self.use_kept_files(TransactionKind::Read, |files| files.count())
            .await
            .map(drop)
    }

    /// The folder and the name of every kept file.
    pub async fn kept_files(&self) -> Result<Vec<(String, String)>, DatabaseError> {
        let request = self
            .use_kept_files(TransactionKind::Read, |files| files.get_all_keys())
            .await?;
        let keys: Array = request.result().map_err(from_js)?.unchecked_into();
        let files = keys.iter().filter_map(|key| {
            let key: Array = key.dyn_into().ok()?;
            Some((key.get(0).as_string()?, key.get(1).as_string()?))
        });
        Ok(files.collect())
    }

    /// Keep a file next to the database, in place of one with the same name.
    pub async fn write_file(
        &self,
        folder: &str,
        file_name: &str,
        content: &[u8],
    ) -> Result<(), DatabaseError> {
        let key = file_key(folder, file_name);
        let content = Uint8Array::from(content);
        self.use_kept_files(TransactionKind::Write, move |files| {
            files.put_with_key(&content, &key)
        })
        .await
        .map(drop)
    }

    /// The content of a kept file, or `None` when there is no such file.
    pub async fn read_file(
        &self,
        folder: &str,
        file_name: &str,
    ) -> Result<Option<Vec<u8>>, DatabaseError> {
        let key = file_key(folder, file_name);
        let request = self
            .use_kept_files(TransactionKind::Read, move |files| files.get(&key))
            .await?;
        let content = request.result().map_err(from_js)?;
        Ok(content.dyn_ref::<Uint8Array>().map(Uint8Array::to_vec))
    }

    /// Remove a kept file. It is no error when there is none.
    pub async fn remove_file(&self, folder: &str, file_name: &str) -> Result<(), DatabaseError> {
        let key = file_key(folder, file_name);
        self.use_kept_files(TransactionKind::Write, move |files| files.delete(&key))
            .await
            .map(drop)
    }

    /// Remove all kept files of one folder.
    pub async fn remove_folder(&self, folder: &str) -> Result<(), DatabaseError> {
        let folder = JsValue::from_str(folder);
        self.use_kept_files(TransactionKind::Write, move |files| {
            delete_folder(files, &folder)
        })
        .await
        .map(drop)
    }

    /// The same for several folders, also when there is no room left for any
    /// write.
    pub async fn remove_folders_without_room(&self, folders: &[&str]) -> Result<(), DatabaseError> {
        let requests = folders.iter().map(|folder| {
            let folder = JsValue::from_str(folder);
            request_on(KEPT_FILES, move |files| delete_folder(files, &folder))
        });
        self.run(TransactionKind::MakeRoom, requests.collect())
            .await
            .map(drop)
    }

    async fn use_kept_files(
        &self,
        kind: TransactionKind,
        issue: impl FnOnce(&IdbObjectStore) -> Result<IdbRequest, JsValue> + 'static,
    ) -> Result<IdbRequest, DatabaseError> {
        let mut requests = self.run(kind, vec![request_on(KEPT_FILES, issue)]).await?;
        requests
            .pop()
            .map_or_else(|| stopped(oneshot::Canceled), Ok)
    }

    /// Run a transaction beside those of the saves.
    async fn run(
        &self,
        kind: TransactionKind,
        requests: Vec<StorageRequest>,
    ) -> Result<Vec<IdbRequest>, DatabaseError> {
        // A clear that was asked for earlier goes first.
        loop {
            let clear = lock_file(&self.storage.file).wait_for_clear();
            let Some(clear) = clear else { break };
            let _ = clear.await;
        }
        let storage = self.storage.clone();
        if lock_file(&storage.file).place_is_taken() {
            return Err(DatabaseError::PlaceTaken);
        }
        let running = storage.start(kind, requests)?;
        in_own_task(async move {
            let result = running.finished().await;
            if matches!(result, Err(DatabaseError::PlaceTaken)) {
                let answers = lock_file(&storage.file).lose_place();
                answers.tell();
            }
            result
        })
        .await
    }
}

impl Drop for BrowserDatabase {
    fn drop(&mut self) {
        vfs::remove_database(&self.name, &self.storage.file);
    }
}

impl Storage {
    /// With an empty file. From here on, dropping it closes IndexedDB.
    fn new(database: IdbDatabase) -> Self {
        let file = Arc::new(Mutex::new(DatabaseFile::new(BlockFile::default())));
        let on_version_change: EventCallback = Closure::new({
            let (database, file) = (database.clone(), file.clone());
            move |_| {
                // What runs is still finished.
                database.close();
                let answers = lock_file(&file).lose_place();
                answers.tell();
            }
        });
        database.set_onversionchange(Some(on_version_change.as_ref().unchecked_ref()));
        Self {
            database,
            opener: Opener::one_by_one(),
            file,
            _on_version_change: on_version_change,
        }
    }

    /// Take the place of the newest opener, and read the whole database.
    async fn open(name: &str) -> Result<Self, DatabaseError> {
        let mut storage = Self::new(open_database(name).await?);
        storage.opener = Opener::new(&storage.database).await;
        let read_all = vec![
            request_on(DATABASE_SIZE, |sizes| sizes.get(&SIZE_KEY.into())),
            request_on(DATABASE_BLOCKS, |blocks| blocks.get_all_keys()),
            request_on(DATABASE_BLOCKS, |blocks| blocks.get_all()),
        ];
        let requests = storage
            .start(TransactionKind::TakePlace, read_all)?
            .finished()
            .await?;
        let [size, block_numbers, blocks] = requests.as_slice() else {
            return stopped(oneshot::Canceled);
        };

        let size = size.result().map_err(from_js)?.as_f64().unwrap_or(0.0) as u64;
        let block_numbers: Array = block_numbers.result().map_err(from_js)?.unchecked_into();
        let blocks: Array = blocks.result().map_err(from_js)?.unchecked_into();
        let no_gaps = block_numbers
            .iter()
            .enumerate()
            .all(|(index, number)| number.as_f64() == Some(index as f64));
        let blocks: Vec<Vec<u8>> = blocks
            .iter()
            .map(|block| block.unchecked_into::<Uint8Array>().to_vec())
            .collect();
        let file = BlockFile::from_stored(size, blocks)
            .filter(|_| no_gaps)
            .ok_or_else(|| {
                DatabaseError::Damaged("the database in the browser's storage is damaged".into())
            })?;
        {
            let mut empty_file = lock_file(&storage.file);
            if empty_file.place_is_taken() {
                return Err(DatabaseError::PlaceTaken);
            }
            *empty_file = DatabaseFile::new(file);
        }
        Ok(storage)
    }

    fn start(
        &self,
        kind: TransactionKind,
        requests: Vec<StorageRequest>,
    ) -> Result<RunningTransaction, DatabaseError> {
        start_transaction(&self.database, kind, &self.opener, requests)
    }

    /// Begin the next write if one is due and none runs. Its end begins the
    /// one after it.
    fn start_next_write(storage: &Rc<Self>) {
        let running = {
            let mut file = lock_file(&storage.file);
            let Some(write) = file.begin_write() else {
                return;
            };
            storage.start(TransactionKind::Write, write_requests(&write))
        };
        let storage = storage.clone();
        spawn_local(async move {
            let result = match running {
                Ok(running) => running.finished().await.map(drop),
                Err(error) => Err(error),
            };
            let answers = lock_file(&storage.file).finish_write(result);
            answers.tell();
            Self::start_next_write(&storage);
        });
    }
}

/// Empty every store of `name` and take the place. IndexedDB is closed when this
/// returns.
async fn clear_stores(name: &str) -> Result<(), DatabaseError> {
    let storage = Storage::new(open_database(name).await?);
    let clear = |kind| storage.start(kind, clear_requests());
    let cleared = clear(TransactionKind::TakePlace)?.finished().await;
    if !matches!(cleared, Err(DatabaseError::Full)) {
        return cleared.map(drop);
    }
    // There is no room for our record in `database_holder`: make some first. A
    // tab that has the place may still write in between, which the last one
    // clears.
    clear(TransactionKind::OnlyClear)?.finished().await?;
    clear(TransactionKind::TakePlace)?
        .finished()
        .await
        .map(drop)
}

/// The requests that empty the database and remove the kept files. They need no
/// room.
fn clear_requests() -> Vec<StorageRequest> {
    let stores = [DATABASE_BLOCKS, DATABASE_SIZE, KEPT_FILES];
    stores
        .map(|name| request_on(name, |store| store.clear()))
        .into()
}

/// Delete all kept files of one folder.
fn delete_folder(files: &IdbObjectStore, folder: &JsValue) -> Result<IdbRequest, JsValue> {
    // A key is `[folder, file name]`, and any array sorts after any text.
    let first = Array::of1(folder);
    let last = Array::of2(folder, &Array::new());
    let whole_folder = IdbKeyRange::bound(&first, &last)?;
    files.delete(&whole_folder)
}

/// The requests of a write, with a copy of its blocks. The size goes last.
fn write_requests(write: &BlocksToStore<'_>) -> Vec<StorageRequest> {
    let mut requests = Vec::new();
    if write.clears_kept_files {
        requests.push(request_on(KEPT_FILES, |files| files.clear()));
    }
    for (index, content) in &write.blocks {
        let block_number = JsValue::from_f64(*index as f64);
        let content = content.map(Uint8Array::from);
        requests.push(request_on(DATABASE_BLOCKS, move |blocks| match content {
            Some(content) => blocks.put_with_key(&content, &block_number),
            None => blocks.delete(&block_number),
        }));
    }
    let file_size = JsValue::from_f64(write.file_size as f64);
    requests.push(request_on(DATABASE_SIZE, move |sizes| {
        sizes.put_with_key(&file_size, &SIZE_KEY.into())
    }));
    requests
}

fn file_key(folder: &str, file_name: &str) -> JsValue {
    Array::of2(&folder.into(), &file_name.into()).into()
}

/// Run `work` to its end, also when the caller stops waiting for it.
async fn in_own_task<T: 'static>(
    work: impl Future<Output = Result<T, DatabaseError>> + 'static,
) -> Result<T, DatabaseError> {
    let (sender, receiver) = oneshot::channel();
    spawn_local(async move {
        let _ = sender.send(work.await);
    });
    receiver.await.unwrap_or_else(stopped)
}
