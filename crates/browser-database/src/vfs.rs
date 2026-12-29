//! The VFS: how SQLite reaches the database's file in memory.
//!
//! There is one VFS, and it knows the open databases by name. It holds the
//! databases only: the journal and temporary tables are kept in memory by
//! SQLite itself, which [`connect`] asks for.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use rsqlite_vfs::{
    AccessMode, FileKind, LockLevel, OpenOptions, OpenRequest, OpenedFile, OsCallback,
    SQLiteIoMethods, SQLiteVfs, SyncOptions, VfsError, VfsErrorCode, VfsFile, VfsResult, VfsStore,
    register_vfs,
};
use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::DatabaseError;
use crate::database_file::{FileRefusal, SharedFile, lock_file};

/// The name SQLite knows the VFS by.
pub const VFS_NAME: &str = "heem-browser-database";

/// The open databases, by file name.
static OPEN_DATABASES: Mutex<BTreeMap<String, SharedFile>> = Mutex::new(BTreeMap::new());

fn open_databases() -> MutexGuard<'static, BTreeMap<String, SharedFile>> {
    OPEN_DATABASES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Let SQLite open `file` under `file_name`. It takes the place of an earlier
/// one with that name.
pub fn add_database(file_name: &str, file: SharedFile) -> Result<(), DatabaseError> {
    register()?;
    open_databases().insert(file_name.to_owned(), file);
    Ok(())
}

/// Forget `file`, unless another one has its name by now.
pub fn remove_database(file_name: &str, file: &SharedFile) {
    let mut databases = open_databases();
    if databases
        .get(file_name)
        .is_some_and(|current| Arc::ptr_eq(current, file))
    {
        databases.remove(file_name);
    }
}

/// Open the one connection to a database.
pub fn connect(file_name: &str) -> Result<Connection, DatabaseError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let open = || {
        let connection = Connection::open_with_flags_and_vfs(file_name, flags, VFS_NAME)?;
        connection.pragma_update(None, "journal_mode", "MEMORY")?;
        connection.pragma_update(None, "temp_store", "MEMORY")?;
        Ok(connection)
    };
    open().map_err(|error: rusqlite::Error| {
        let text = error.to_string();
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => {
                DatabaseError::Damaged(text)
            }
            _ => DatabaseError::Other(text),
        }
    })
}

fn register() -> Result<(), DatabaseError> {
    static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
    REGISTERED
        .get_or_init(|| {
            // SAFETY: `DatabaseVfs` and `DatabaseIo` keep the default callbacks,
            // versions and file layout, which fit each other. The `OnceLock`
            // runs this once, and no one else uses the name. The registration
            // is never undone, so what it points to lives as long as SQLite.
            // All shared data is behind a `Mutex`.
            let registration =
                unsafe { register_vfs::<DatabaseIo, DatabaseVfs>(VFS_NAME, HostServices, false) };
            registration
                .map(|registration| {
                    registration.into_raw();
                })
                .map_err(|error| error.to_string())
        })
        .clone()
        .map_err(DatabaseError::Other)
}

struct DatabaseVfs;

impl SQLiteVfs<DatabaseIo> for DatabaseVfs {
    type Os = HostServices;

    fn os(host: &HostServices) -> &HostServices {
        host
    }
}

struct DatabaseIo;

impl SQLiteIoMethods for DatabaseIo {
    type Store = DatabaseStore;
}

struct DatabaseStore;

impl VfsStore for DatabaseStore {
    type File = DatabaseHandle;
    type AppData = HostServices;

    fn open_file(
        _host: &HostServices,
        request: OpenRequest<'_>,
    ) -> VfsResult<OpenedFile<DatabaseHandle>> {
        let refuse = |text: &'static str| VfsError::new(VfsErrorCode::CantOpen, text.into());
        if request.options.kind() != Some(FileKind::MainDb) {
            return Err(refuse("only a database is kept here, not a journal"));
        }
        let file = request
            .filename
            .and_then(|name| open_databases().get(name.path()).cloned())
            .ok_or_else(|| refuse("this database was not opened from the browser"))?;
        if !lock_file(&file).connect() {
            return Err(refuse("the database has a connection already"));
        }
        Ok(OpenedFile {
            file: DatabaseHandle(file),
            access: request.options.access(),
        })
    }

    fn close_file(
        _host: &HostServices,
        _name: Option<&str>,
        file: DatabaseHandle,
        _options: OpenOptions,
    ) -> VfsResult<()> {
        lock_file(&file.0).disconnect();
        Ok(())
    }

    fn access(_host: &HostServices, name: &str, _mode: AccessMode) -> VfsResult<bool> {
        Ok(open_databases().contains_key(name))
    }

    fn full_pathname(_host: &HostServices, name: &str) -> VfsResult<String> {
        Ok(name.to_owned())
    }

    fn delete_file(_host: &HostServices, _name: &str, _sync_dir: bool) -> VfsResult<()> {
        Err(VfsError::new(
            VfsErrorCode::IoDelete,
            "SQLite does not delete a database here".into(),
        ))
    }
}

/// SQLite's handle on the file.
struct DatabaseHandle(SharedFile);

/// A refusal as SQLite's error, with `code` for the step that was refused.
fn refused(code: VfsErrorCode) -> impl Fn(FileRefusal) -> VfsError {
    move |refusal| match refusal {
        FileRefusal::PlaceTaken => {
            VfsError::new(code, "the database was opened somewhere else".into())
        }
        FileRefusal::ChangedUnderTransaction => {
            VfsError::new(code, "a failed save undid what this builds on".into())
        }
        FileRefusal::OutOfMemory => VfsError::new(
            VfsErrorCode::NoMemory,
            "there is no memory left for the database".into(),
        ),
    }
}

impl VfsFile for DatabaseHandle {
    fn read(&mut self, target: &mut [u8], offset: u64) -> VfsResult<usize> {
        lock_file(&self.0)
            .read(target, offset)
            .map_err(refused(VfsErrorCode::IoRead))
    }

    fn write(&mut self, bytes: &[u8], offset: u64) -> VfsResult<()> {
        lock_file(&self.0)
            .write(bytes, offset)
            .map_err(refused(VfsErrorCode::IoWrite))
    }

    fn truncate(&mut self, size: u64) -> VfsResult<()> {
        lock_file(&self.0)
            .truncate(size)
            .map_err(refused(VfsErrorCode::IoTruncate))
    }

    /// Nothing to do: only a save stores the file, and it says so itself.
    fn sync(&mut self, _options: SyncOptions) -> VfsResult<()> {
        Ok(())
    }

    fn size(&self) -> VfsResult<u64> {
        lock_file(&self.0)
            .size()
            .map_err(refused(VfsErrorCode::IoStat))
    }

    fn lock(&mut self, level: LockLevel) -> VfsResult<()> {
        lock_file(&self.0)
            .lock(level)
            .map_err(refused(VfsErrorCode::IoLock))
    }

    fn unlock(&mut self, level: LockLevel) -> VfsResult<()> {
        lock_file(&self.0).unlock(level);
        Ok(())
    }

    fn check_reserved_lock(&self) -> VfsResult<bool> {
        Ok(lock_file(&self.0).lock_level() >= LockLevel::Reserved)
    }
}

/// Sleep, random numbers and the clock, from the browser.
struct HostServices;

#[cfg(target_arch = "wasm32")]
impl OsCallback for HostServices {
    fn sleep(&self, duration: std::time::Duration) {
        sqlite_wasm_rs::WasmOsCallback.sleep(duration);
    }

    fn random(&self, target: &mut [u8]) -> usize {
        sqlite_wasm_rs::WasmOsCallback.random(target)
    }

    fn epoch_timestamp_in_ms(&self) -> VfsResult<i64> {
        sqlite_wasm_rs::WasmOsCallback.epoch_timestamp_in_ms()
    }
}

/// For the tests, which need none of it.
#[cfg(not(target_arch = "wasm32"))]
impl OsCallback for HostServices {
    fn sleep(&self, duration: std::time::Duration) {
        std::thread::sleep(duration);
    }

    fn random(&self, _target: &mut [u8]) -> usize {
        0
    }

    fn epoch_timestamp_in_ms(&self) -> VfsResult<i64> {
        Ok(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block_file::BlockFile;
    use crate::database_file::{DatabaseFile, SaveRequest};

    fn open(file_name: &str) -> (SharedFile, Connection) {
        let file = Arc::new(Mutex::new(DatabaseFile::new(BlockFile::default())));
        add_database(file_name, file.clone()).unwrap();
        let connection = connect(file_name).unwrap();
        connection
            .execute_batch("CREATE TABLE notes (note_text TEXT NOT NULL)")
            .unwrap();
        (file, connection)
    }

    fn save(file: &SharedFile, result: Result<(), DatabaseError>) {
        let mut file = lock_file(file);
        assert!(matches!(file.request_save(), SaveRequest::Waits(_)));
        file.begin_write().unwrap();
        file.finish_write(result).tell();
    }

    fn add_note(connection: &Connection, text: &str) -> rusqlite::Result<usize> {
        connection.execute("INSERT INTO notes VALUES (?1)", [text])
    }

    fn notes(connection: &Connection) -> rusqlite::Result<Vec<String>> {
        connection
            .prepare_cached("SELECT note_text FROM notes ORDER BY rowid")?
            .query_map([], |row| row.get(0))?
            .collect()
    }

    #[test]
    fn sqlite_sees_an_undo_through_its_cache() {
        let (file, connection) = open("undo");
        add_note(&connection, "stored").unwrap();
        save(&file, Ok(()));

        add_note(&connection, "refused").unwrap();
        connection
            .execute_batch("CREATE TABLE refused_table (note_text TEXT)")
            .unwrap();
        assert_eq!(notes(&connection).unwrap(), ["stored", "refused"]);
        save(&file, Err(DatabaseError::Full));
        assert_eq!(notes(&connection).unwrap(), ["stored"]);
        assert!(connection.prepare("SELECT * FROM refused_table").is_err());

        // The change counter now takes a value the cache has seen before.
        add_note(&connection, "newer").unwrap();
        assert_eq!(notes(&connection).unwrap(), ["stored", "newer"]);
        let check: String = connection
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .unwrap();
        assert_eq!(check, "ok");
    }

    #[test]
    fn an_undo_ends_an_open_transaction() {
        let (file, connection) = open("open-transaction");
        add_note(&connection, "stored").unwrap();
        save(&file, Ok(()));

        add_note(&connection, "refused").unwrap();
        {
            let mut file = lock_file(&file);
            file.request_save();
            file.begin_write().unwrap();
        }
        connection.execute_batch("BEGIN IMMEDIATE").unwrap();
        add_note(&connection, "built on it").unwrap();
        lock_file(&file)
            .finish_write(Err(DatabaseError::Full))
            .tell();
        assert!(connection.execute_batch("COMMIT").is_err());
        if !connection.is_autocommit() {
            connection.execute_batch("ROLLBACK").unwrap();
        }
        assert_eq!(notes(&connection).unwrap(), ["stored"]);
        add_note(&connection, "newer").unwrap();
        assert_eq!(notes(&connection).unwrap(), ["stored", "newer"]);
    }

    #[test]
    fn nothing_is_saved_halfway_a_transaction() {
        let (file, connection) = open("halfway");
        connection.execute_batch("BEGIN IMMEDIATE").unwrap();
        assert!(matches!(
            lock_file(&file).request_save(),
            SaveRequest::Answered(Err(DatabaseError::Other(_)))
        ));
        connection.execute_batch("COMMIT").unwrap();
        save(&file, Ok(()));
    }

    #[test]
    fn a_cleared_database_is_empty_for_the_same_connection() {
        let (file, connection) = open("clear");
        // The device store has a virtual table too, which SQLite keeps open.
        let search_table = "CREATE VIRTUAL TABLE note_search USING fts5 (note_text); \
             INSERT INTO note_search VALUES ('found')";
        connection.execute_batch(search_table).unwrap();
        add_note(&connection, "stored").unwrap();
        save(&file, Ok(()));

        // A clear that fails brings everything back.
        for result in [Err(DatabaseError::Full), Ok(())] {
            assert_eq!(notes(&connection).unwrap(), ["stored"]);
            let mut file = lock_file(&file);
            assert!(matches!(file.request_clear(), SaveRequest::Waits(_)));
            assert!(file.begin_write().unwrap().clears_kept_files);
            file.finish_write(result).tell();
        }
        assert!(notes(&connection).is_err());
        connection
            .execute_batch("CREATE TABLE notes (note_text TEXT NOT NULL)")
            .unwrap();
        assert_eq!(notes(&connection).unwrap(), [""; 0]);
        connection.execute_batch(search_table).unwrap();
        let found: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM note_search WHERE note_search MATCH 'found'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(found, 1);
    }

    #[test]
    fn a_file_that_is_no_database_is_damaged() {
        use crate::block_file::BLOCK_SIZE;

        let blocks = BlockFile::from_stored(BLOCK_SIZE as u64, vec![vec![7; BLOCK_SIZE]]);
        let file = Arc::new(Mutex::new(DatabaseFile::new(blocks.unwrap())));
        add_database("no-database", file).unwrap();
        assert!(matches!(
            connect("no-database"),
            Err(DatabaseError::Damaged(_))
        ));
        assert!(matches!(connect("unknown"), Err(DatabaseError::Other(_))));
    }

    #[test]
    fn a_database_has_one_connection_and_a_taken_one_none() {
        let (file, connection) = open("one-connection");
        assert!(connect("one-connection").is_err());
        assert!(connect("unknown").is_err());
        lock_file(&file).lose_place().tell();
        assert!(lock_file(&file).place_is_taken());
        assert!(notes(&connection).is_err());
        assert!(add_note(&connection, "too late").is_err());
        drop(connection);
        remove_database("one-connection", &file);
        assert!(connect("one-connection").is_err());
    }
}
