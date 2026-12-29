//! The database as the app uses it: open, connect, save, and the kept files.
//!
//! What writes to the browser's storage runs in a task of its own, so a caller
//! that stops waiting does not stop the write.

use std::cell::Cell;
use std::future::Future;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use futures::channel::oneshot;
use js_sys::{Array, Uint8Array};
use rusqlite::Connection;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{IdbDatabase, IdbKeyRange, IdbObjectStore, IdbRequest, IdbTransaction};

use crate::DatabaseError;
use crate::block_file::{BlockFile, BlocksToStore};
use crate::database_file::{DatabaseFile, SaveRequest, SharedFile, lock_file};
use crate::indexed_db::{
    DATABASE_BLOCKS, DATABASE_SIZE, KEPT_FILES, RunningTransaction, SIZE_KEY, TransactionMode,
    from_js, open_database, start_transaction, stopped,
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
    holder_number: f64,
    file: SharedFile,
}

impl Drop for Storage {
    fn drop(&mut self) {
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
        vfs::connect(&self.name).map_err(|error| DatabaseError::Other(error.to_string()))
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

    /// Empty the database and remove all kept files. The connection then sees
    /// an empty database. When it fails everything is still there. Like
    /// [`Self::save`], the call itself starts it.
    pub fn clear(&self) -> impl Future<Output = Result<(), DatabaseError>> + use<> {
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

    /// The folder and the name of every kept file.
    pub async fn kept_files(&self) -> Result<Vec<(String, String)>, DatabaseError> {
        let request = self
            .use_kept_files(TransactionMode::Read, |files| files.get_all_keys())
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
        self.use_kept_files(TransactionMode::Write, |files| {
            files.put_with_key(&Uint8Array::from(content), &file_key(folder, file_name))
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
        let request = self
            .use_kept_files(TransactionMode::Read, |files| {
                files.get(&file_key(folder, file_name))
            })
            .await?;
        let content = request.result().map_err(from_js)?;
        Ok(content.dyn_ref::<Uint8Array>().map(Uint8Array::to_vec))
    }

    /// Remove a kept file. It is no error when there is none.
    pub async fn remove_file(&self, folder: &str, file_name: &str) -> Result<(), DatabaseError> {
        self.use_kept_files(TransactionMode::Write, |files| {
            files.delete(&file_key(folder, file_name))
        })
        .await
        .map(drop)
    }

    /// Remove all kept files of one folder.
    pub async fn remove_folder(&self, folder: &str) -> Result<(), DatabaseError> {
        self.use_kept_files(TransactionMode::Write, |files| {
            // A key is `[folder, file name]`, and any array sorts after any text.
            let folder = JsValue::from_str(folder);
            let first = Array::of1(&folder);
            let last = Array::of2(&folder, &Array::new());
            let whole_folder = IdbKeyRange::bound(&first, &last)?;
            files.delete(&whole_folder)
        })
        .await
        .map(drop)
    }

    async fn use_kept_files(
        &self,
        mode: TransactionMode,
        issue: impl FnOnce(&IdbObjectStore) -> Result<IdbRequest, JsValue>,
    ) -> Result<IdbRequest, DatabaseError> {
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
        let running = storage.start(mode, |transaction| {
            issue(&transaction.object_store(KEPT_FILES)?)
        })?;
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
    /// Take the place of the newest opener, and read the whole database.
    async fn open(name: &str) -> Result<Self, DatabaseError> {
        let database = open_database(name).await?;
        // From here on, dropping it closes IndexedDB.
        let mut storage = Self {
            database,
            holder_number: 0.0,
            file: Arc::new(Mutex::new(DatabaseFile::new(BlockFile::default()))),
        };
        let holder_number = Rc::new(Cell::new(0.0));
        let raised = holder_number.clone();
        let (size, block_numbers, blocks) = start_transaction(
            &storage.database,
            TransactionMode::Write,
            move |holder, holder_store| {
                raised.set(holder.unwrap_or(0.0) + 1.0);
                holder_store.set(raised.get()).map(drop)
            },
            |transaction| {
                let block_store = transaction.object_store(DATABASE_BLOCKS)?;
                Ok((
                    transaction
                        .object_store(DATABASE_SIZE)?
                        .get(&SIZE_KEY.into())?,
                    block_store.get_all_keys()?,
                    block_store.get_all()?,
                ))
            },
        )?
        .finished()
        .await?;
        storage.holder_number = holder_number.get();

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
                DatabaseError::Other("the database in the browser's storage is damaged".into())
            })?;
        *lock_file(&storage.file) = DatabaseFile::new(file);
        Ok(storage)
    }

    /// Start a transaction that is undone when a newer opener has the place.
    fn start<T>(
        &self,
        mode: TransactionMode,
        issue: impl FnOnce(&IdbTransaction) -> Result<T, JsValue>,
    ) -> Result<RunningTransaction<T>, DatabaseError> {
        let ours = self.holder_number;
        let check_holder = move |holder, _: &_| {
            if holder == Some(ours) {
                Ok(())
            } else {
                Err(DatabaseError::PlaceTaken)
            }
        };
        start_transaction(&self.database, mode, check_holder, issue)
    }

    /// Begin the next write if one is due and none runs. Its end begins the
    /// one after it.
    fn start_next_write(storage: &Rc<Self>) {
        let running = {
            let mut file = lock_file(&storage.file);
            let Some(write) = file.begin_write() else {
                return;
            };
            storage.start(TransactionMode::Write, |transaction| {
                issue_write(transaction, &write)
            })
        };
        let storage = storage.clone();
        spawn_local(async move {
            let result = match running {
                Ok(running) => running.finished().await,
                Err(error) => Err(error),
            };
            let answers = lock_file(&storage.file).finish_write(result);
            answers.tell();
            Self::start_next_write(&storage);
        });
    }
}

fn issue_write(transaction: &IdbTransaction, write: &BlocksToStore<'_>) -> Result<(), JsValue> {
    if write.clears_kept_files {
        transaction.object_store(KEPT_FILES)?.clear()?;
    }
    let block_store = transaction.object_store(DATABASE_BLOCKS)?;
    for (index, content) in &write.blocks {
        let block_number = JsValue::from_f64(*index as f64);
        match content {
            Some(content) => {
                block_store.put_with_key(&Uint8Array::from(*content), &block_number)?
            }
            None => block_store.delete(&block_number)?,
        };
    }
    transaction
        .object_store(DATABASE_SIZE)?
        .put_with_key(&JsValue::from_f64(write.file_size as f64), &SIZE_KEY.into())?;
    Ok(())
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
