//! The wipe itself. It deletes by a fixed list of names, never the whole data
//! folder: the web view's own files may live inside it. Every step can run
//! again, and the marker goes last, so a stopped wipe finishes at a later
//! start.

use std::io;
use std::path::Path;

use super::{PendingReset, ResetKind, Wiped, marker_path, sync_folder};
use crate::storage::DeviceStore;

const DATABASE: &str = "device.sqlite";
/// The database a sign-out builds, before it takes the old one's place.
const NEW_DATABASE: &str = "device.sqlite.new";

/// The computer's own choices, which a sign-out keeps. Every other table is
/// cleared, also one added later.
const KEPT_TABLES: [&str; 3] = [
    "listening_setting",
    "push_to_talk_shortcuts",
    "chosen_microphones",
];

const DATABASE_FILES: [&str; 3] = [DATABASE, "device.sqlite-wal", "device.sqlite-shm"];
const NEW_DATABASE_FILES: [&str; 4] = [
    NEW_DATABASE,
    "device.sqlite.new-wal",
    "device.sqlite.new-shm",
    "device.sqlite.new-journal",
];
const OTHER_FILES: [&str; 2] = ["server.json", "server.json.tmp"];
const FOLDERS: [&str; 4] = [
    "figures",
    "person_photos",
    "wallpapers",
    "clipboard_contents",
];

/// Wipe what the marker asks for. Call before anything opens the device store.
/// `None` when there is no marker, or when the database could not be cleared:
/// the marker then stays, and the next start tries again.
pub fn finish_pending(data_dir: &Path) -> Option<Wiped> {
    let marker = marker_path(data_dir);
    let kind = match std::fs::read_to_string(&marker) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(_) => ResetKind::Reset,
        Ok(text) => serde_json::from_str::<PendingReset>(&text)
            .map_or(ResetKind::Reset, |pending| pending.kind),
    };
    if let Err(error) = wipe(data_dir, kind) {
        eprintln!("heem: could not finish the reset, the next start tries again: {error}");
        return None;
    }
    // The deletes last on the disk before the marker goes.
    let removed = sync_folder(data_dir)
        .and_then(|()| remove_file(&marker))
        .and_then(|()| sync_folder(data_dir));
    if let Err(error) = removed {
        eprintln!("heem: could not remove the reset marker: {error}");
    }
    Some(Wiped::new())
}

/// Fails only when the database could not be cleared. Another file or folder
/// that cannot be deleted is logged: a marker that stayed for it would wipe
/// the next set-up.
fn wipe(data_dir: &Path, kind: ResetKind) -> io::Result<()> {
    let database = match kind {
        ResetKind::Reset => delete_database(data_dir),
        ResetKind::SignOut => keep_own_choices(data_dir).or_else(|error| {
            eprintln!("heem: could not keep this computer's choices: {error}");
            delete_database(data_dir)
        }),
    };
    let files = OTHER_FILES
        .iter()
        .map(|name| remove_file(&data_dir.join(name)));
    let folders = FOLDERS
        .iter()
        .map(|name| missing_is_fine(std::fs::remove_dir_all(data_dir.join(name))));
    for error in files.chain(folders).filter_map(Result::err) {
        eprintln!("heem: a file of the earlier sign-in could not be deleted: {error}");
    }
    database
}

fn missing_is_fine(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn remove_file(path: &Path) -> io::Result<()> {
    missing_is_fine(std::fs::remove_file(path))
}

fn remove_files(data_dir: &Path, names: &[&str]) -> io::Result<()> {
    let results: Vec<_> = names
        .iter()
        .map(|name| remove_file(&data_dir.join(name)))
        .collect();
    results.into_iter().collect()
}

/// The new database goes first: one that is found without the old one is
/// taken as complete.
fn delete_database(data_dir: &Path) -> io::Result<()> {
    remove_files(data_dir, &NEW_DATABASE_FILES)?;
    remove_files(data_dir, &DATABASE_FILES)
}

/// Replace the database with a fresh one that holds only the kept tables.
fn keep_own_choices(data_dir: &Path) -> io::Result<()> {
    let old = data_dir.join(DATABASE);
    let new = data_dir.join(NEW_DATABASE);
    if old.try_exists()? {
        // A new file next to the old one may be half made: make it again.
        remove_files(data_dir, &NEW_DATABASE_FILES)?;
        copy_kept_tables(&old, &new).map_err(io::Error::other)?;
    } else if !new.try_exists()? {
        return remove_files(data_dir, &DATABASE_FILES);
    }
    // The new database is closed and holds everything in its main file. What
    // is left beside either file must not meet the other one.
    remove_files(data_dir, &NEW_DATABASE_FILES[1..])?;
    remove_files(data_dir, &DATABASE_FILES[1..])?;
    std::fs::rename(&new, &old)?;
    sync_folder(data_dir)
}

/// Copy the kept tables' rows into a new database, and close both.
fn copy_kept_tables(old: &Path, new: &Path) -> Result<(), String> {
    let text = |error: rusqlite::Error| error.to_string();
    let old = old.to_str().ok_or("the data folder's path is not text")?;
    let store = DeviceStore::open(new).map_err(|error| error.to_string())?;
    let mut connection = store.lock().map_err(|error| error.to_string())?;
    connection
        .execute("ATTACH DATABASE ?1 AS previous", [old])
        .map_err(text)?;
    let transaction = connection.transaction().map_err(text)?;
    for table in KEPT_TABLES {
        transaction
            .execute(
                &format!("INSERT INTO main.{table} SELECT * FROM previous.{table}"),
                [],
            )
            .map_err(text)?;
    }
    transaction.commit().map_err(text)?;
    // Move everything from the write-ahead log into the main file.
    let busy: i64 = connection
        .query_row("PRAGMA main.wal_checkpoint(TRUNCATE)", [], |row| row.get(0))
        .map_err(text)?;
    if busy != 0 {
        return Err("the new database is in use".to_owned());
    }
    connection
        .execute("DETACH DATABASE previous", [])
        .map_err(text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::write_marker;
    use super::*;

    /// A data folder as a used device leaves it.
    fn filled(dir: &Path) {
        let store = DeviceStore::open(dir.join(DATABASE)).unwrap();
        store
            .lock()
            .unwrap()
            .execute_batch(
                "INSERT INTO listening_setting VALUES (1, 1, 5);
                 INSERT INTO push_to_talk_shortcuts VALUES ('Control+Space', 5, 'Ctrl Space');
                 INSERT INTO chosen_microphones VALUES (1, 'usb', 'Desk', 5);
                 INSERT INTO kept_sign_in VALUES (1, 'home:8443', 'pin', 'secret');
                 INSERT INTO last_page VALUES (1, 'lists');",
            )
            .unwrap();
        for name in OTHER_FILES {
            std::fs::write(dir.join(name), "{}").unwrap();
        }
        for name in FOLDERS {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            std::fs::write(dir.join(name).join("picture"), "x").unwrap();
        }
    }

    fn rows(dir: &Path, table: &str) -> i64 {
        let store = DeviceStore::open(dir.join(DATABASE)).unwrap();
        let connection = store.lock().unwrap();
        connection
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    }

    fn assert_gone<'a>(dir: &Path, names: impl IntoIterator<Item = &'a &'a str>) {
        for name in names {
            assert!(!dir.join(name).exists(), "{name} is still there");
        }
    }

    #[test]
    fn a_reset_deletes_the_listed_names_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        filled(dir);
        std::fs::write(dir.join("web_view_file"), "x").unwrap();
        write_marker(dir, ResetKind::Reset).unwrap();

        assert!(finish_pending(dir).is_some());

        assert_gone(
            dir,
            DATABASE_FILES
                .iter()
                .chain(&NEW_DATABASE_FILES)
                .chain(&OTHER_FILES)
                .chain(&FOLDERS),
        );
        assert!(!marker_path(dir).exists());
        assert!(dir.join("web_view_file").exists());
    }

    #[test]
    fn a_sign_out_keeps_the_three_tables_only() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        filled(dir);
        write_marker(dir, ResetKind::SignOut).unwrap();

        assert!(finish_pending(dir).is_some());

        assert_gone(dir, NEW_DATABASE_FILES.iter().chain(&OTHER_FILES));
        for table in KEPT_TABLES {
            assert_eq!(rows(dir, table), 1, "{table}");
        }
        assert_eq!(rows(dir, "kept_sign_in"), 0);
        assert_eq!(rows(dir, "last_page"), 0);
    }

    #[test]
    fn a_reset_stopped_after_the_database_finishes_at_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        filled(dir);
        write_marker(dir, ResetKind::SignOut).unwrap();
        keep_own_choices(dir).unwrap();

        assert!(finish_pending(dir).is_some());

        assert_gone(dir, OTHER_FILES.iter().chain(&FOLDERS));
        assert!(!marker_path(dir).exists());
        assert_eq!(rows(dir, "chosen_microphones"), 1);
    }
}
