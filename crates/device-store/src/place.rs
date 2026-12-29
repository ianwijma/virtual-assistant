//! Where the store is kept: on the disk in an installed app, and in the
//! browser's own storage in the web app. The tables and their rules are the
//! same in both.

#[cfg(target_arch = "wasm32")]
pub(crate) mod in_browser;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod on_disk;
#[cfg(all(not(target_arch = "wasm32"), any(test, feature = "test-support")))]
pub(crate) mod refusing;

use std::fmt;

use heem_core::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::device_copy::DeviceCopySaveFailure;
use rusqlite::ErrorCode;

/// The folder of the zips of figure packages.
pub(crate) const FIGURES_FOLDER: &str = "figures";
/// The folder of the photos of people.
pub(crate) const PERSON_PHOTOS_FOLDER: &str = "person_photos";
/// The folder of the wallpaper pictures of the assigned gallery.
pub(crate) const WALLPAPERS_FOLDER: &str = "wallpapers";
/// The folder of the bytes of image and file copies.
pub(crate) const CLIPBOARD_CONTENTS_FOLDER: &str = "clipboard_contents";

/// The folders whose files home sends again, each with the table and the column
/// that name them. The contents of copies are not among them: some of those
/// still have to be sent.
pub(crate) const FETCHED_FILES: [(&str, &str, &str); 3] = [
    (FIGURES_FOLDER, "figure_packages", "file_name"),
    (PERSON_PHOTOS_FOLDER, "person_photos", "file_name"),
    (
        WALLPAPERS_FOLDER,
        "device_wallpaper_pictures",
        "picture_file_name",
    ),
];

/// Told why a save failed.
pub trait SaveFailureObserver:
    Fn(DeviceCopySaveFailure) + SendOutsideWasm + SyncOutsideWasm + 'static
{
}
impl<T: Fn(DeviceCopySaveFailure) + SendOutsideWasm + SyncOutsideWasm + 'static> SaveFailureObserver
    for T
{
}

/// Why the store could not be opened, or what was written is not stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreError {
    /// The kind of failure.
    pub reason: DeviceCopySaveFailure,
    /// The same in words, for a log.
    pub message: String,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "device store: {}", self.message)
    }
}

impl std::error::Error for StoreError {}

impl From<StoreError> for PortError {
    fn from(error: StoreError) -> Self {
        Self::other(error.to_string())
    }
}

impl From<PortError> for StoreError {
    fn from(error: PortError) -> Self {
        Self {
            reason: DeviceCopySaveFailure::Other,
            message: error.message,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    /// Damaged is only what SQLite itself calls so.
    fn from(error: rusqlite::Error) -> Self {
        let reason = match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => {
                DeviceCopySaveFailure::Damaged
            }
            _ => DeviceCopySaveFailure::Other,
        };
        Self {
            reason,
            message: error.to_string(),
        }
    }
}

impl From<rusqlite_migration::Error> for StoreError {
    fn from(error: rusqlite_migration::Error) -> Self {
        let message = format!("migration: {error}");
        match error {
            rusqlite_migration::Error::RusqliteError { err, .. } => Self {
                message,
                ..err.into()
            },
            _ => Self {
                reason: DeviceCopySaveFailure::Other,
                message,
            },
        }
    }
}

/// The place the database and the files next to it are kept in.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub(crate) trait StorePlace: SendOutsideWasm + SyncOutsideWasm {
    /// The database changed: start storing it. Called in the same step as the
    /// write, with no transaction open.
    fn database_changed(&self);

    /// Wait until everything written so far is really stored. When it is not,
    /// it is undone.
    async fn saved(&self) -> Result<(), StoreError>;

    /// Remove the files of [`FETCHED_FILES`], also when there is no room left.
    /// Their rows are for the caller. Only a browser runs full like that.
    async fn make_room(&self) -> Result<(), StoreError> {
        Err(PortError::other("no room is made here").into())
    }

    /// Empty the database and remove every file next to it, also when there is
    /// no room left. The connection then sees an empty database. When it fails
    /// the store is of no use any more. Only a browser has this: the installed
    /// app makes a new file at its next start.
    #[cfg(any(test, target_arch = "wasm32"))]
    async fn clear(&self) -> Result<(), StoreError> {
        Err(PortError::other("this store is not cleared while it is open").into())
    }

    /// Whether somebody else, such as a newer tab, has the store by now. The
    /// observer of failed saves hears of it too.
    #[cfg(target_arch = "wasm32")]
    async fn is_taken(&self) -> bool;

    /// Run `then` once everything written so far is really stored, and never
    /// when it is undone.
    fn when_saved(&self, then: Box<dyn FnOnce()>);

    /// Tell `observer` of every save that fails, also of one nobody waits for.
    fn observe_save_failures(&self, observer: Box<dyn SaveFailureObserver>);

    /// Write a file next to the database. It counts once it is published.
    async fn write_file(
        &self,
        folder: &str,
        file_name: &str,
        content: &[u8],
    ) -> Result<Box<dyn WrittenFile>, PortError>;

    /// The content of a file, or none when there is no such file.
    async fn read_file(&self, folder: &str, file_name: &str) -> Result<Option<Vec<u8>>, PortError>;

    /// Remove a file. It is no error when there is none.
    async fn remove_file(&self, folder: &str, file_name: &str) -> Result<(), PortError>;

    /// The same without an answer, for a caller that holds the store's lock. On
    /// a disk the file is gone when this returns.
    fn drop_file(&self, folder: &str, file_name: &str);

    /// Remove a folder with all its files. It is no error when there is none.
    /// On a disk, a folder that stays behind is only logged.
    async fn remove_folder(&self, folder: &str) -> Result<(), PortError>;
}

/// A file that is written and not yet used. Dropped, it is removed again.
pub(crate) trait WrittenFile: SendOutsideWasm {
    /// The name it has in its folder, for the row that names it. On a disk it is
    /// the name that was asked for. In a browser it is a new one each time.
    fn file_name(&self) -> &str;

    /// Take it into use, in place of one with the same name. It is one short
    /// step, so it can go together with the row that names the file.
    fn publish(self: Box<Self>) -> Result<(), PortError>;
}

/// The folder and the name of every file a row names.
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn named_files(
    connection: &rusqlite::Connection,
) -> rusqlite::Result<std::collections::HashSet<(String, String)>> {
    let mut named = std::collections::HashSet::new();
    let contents = (
        CLIPBOARD_CONTENTS_FOLDER,
        "device_clipboard_item_contents",
        "local_file_name",
    );
    for (folder, table, column) in FETCHED_FILES.into_iter().chain([contents]) {
        let sql = format!("SELECT {column} FROM {table} WHERE {column} IS NOT NULL");
        let mut statement = connection.prepare(&sql)?;
        for name in statement.query_map([], |row| row.get(0))? {
            named.insert((folder.to_owned(), name?));
        }
    }
    Ok(named)
}

/// Drop the rows of [`FETCHED_FILES`] whose file is not among `kept`, so that
/// the file is fetched again.
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn drop_rows_without_file(
    connection: &rusqlite::Connection,
    kept: &std::collections::HashSet<(String, String)>,
) -> rusqlite::Result<()> {
    for (folder, file_name) in named_files(connection)?.difference(kept) {
        let named_in = FETCHED_FILES.iter().find(|(of, ..)| of == folder);
        if let Some((_, table, column)) = named_in {
            let sql = format!("DELETE FROM {table} WHERE {column} = ?1");
            connection.execute(&sql, [file_name])?;
        }
    }
    Ok(())
}

/// Whether an id is a plain token, so that it can never name a path outside its
/// folder.
pub(crate) fn is_token(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
