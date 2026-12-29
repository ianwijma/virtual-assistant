//! The wipe itself. It moves a fixed list of names aside, never the whole data
//! folder: the web view's own files may live inside it. A new set-up therefore
//! never shares a path with old data. Every step can run again, and the marker
//! goes only when all before it worked, so a stopped wipe finishes at a later
//! start.

use std::io;
use std::path::{Path, PathBuf};

use heem_protocol::ids::DeviceId;

use super::{
    Marker, PageStorageToken, PendingReset, ResetKind, marker_path, read_marker, sync_folder,
};
use crate::storage::DeviceStore;
use crate::stored_server;

const DATABASE: &str = "device.sqlite";
/// The database every kind but a reset builds, before it takes the old one's
/// place.
const NEW_DATABASE: &str = "device.sqlite.new";
/// Where old data is moved to, one folder per attempt. Nothing reads it.
const LEFTOVERS: &str = "reset_leftovers";

/// The computer's own choices, and which of its microphones ever worked: a
/// sign-out keeps them. Every other table is cleared, also one added later.
const KEPT_TABLES: [&str; 9] = [
    "release_candidate_choices",
    "listening_setting",
    "push_to_talk_shortcuts",
    "command_shortcuts",
    "chosen_microphones",
    "heard_microphones",
    "assistant_window_choices",
    "assistant_window_sizes",
    "shared_screen_card_choices",
];

/// What also stays when another person paired the device: their new sign-in.
const SIGNED_IN_TABLES: [&str; 4] = [
    "kept_sign_in",
    "signed_in_device",
    "signed_in_person",
    "last_page",
];

/// The address and pin of the server, which belong to that sign-in.
const SERVER_FILE: &str = "server.json";

/// The main file goes first: a new database counts as complete exactly when
/// the old main file is gone.
const DATABASE_FILES: [&str; 3] = [DATABASE, "device.sqlite-wal", "device.sqlite-shm"];
const NEW_DATABASE_FILES: [&str; 4] = [
    NEW_DATABASE,
    "device.sqlite.new-wal",
    "device.sqlite.new-shm",
    "device.sqlite.new-journal",
];
const OTHER_FILES: [&str; 2] = [SERVER_FILE, "server.json.tmp"];
const FOLDERS: [&str; 4] = [
    "figures",
    "person_photos",
    "wallpapers",
    "clipboard_contents",
];

/// One run over a pending marker.
struct Attempt<'a> {
    data_dir: &'a Path,
    kind: ResetKind,
    /// The device whose sign-in stays, when another person paired it.
    device: Option<DeviceId>,
    /// This attempt's own folder, so a move never meets a file of an earlier one.
    leftovers: PathBuf,
}

/// Why a wipe did not finish.
#[derive(Debug)]
pub enum WipeError {
    /// What stays could not be copied; nothing was moved.
    KeepChoices(String),
    /// Anything else.
    Other(io::Error),
}

impl From<io::Error> for WipeError {
    fn from(error: io::Error) -> Self {
        Self::Other(error)
    }
}

impl std::fmt::Display for WipeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KeepChoices(error) => {
                write!(f, "could not keep this computer's choices: {error}")
            }
            Self::Other(error) => error.fmt(f),
        }
    }
}

type Step = fn(&Attempt) -> Result<(), WipeError>;

/// What a pending marker takes, in order. The marker goes last.
const STEPS: [Step; 6] = [
    make_leftovers_folder,
    build_new_database,
    move_aside,
    check_notifications,
    put_in_place,
    remove_marker,
];

/// Wipe what the marker asks for. Call before anything opens the device store.
/// Gives the token of the last wipe, if there ever was one. On an error the
/// marker stays and the device store must not be opened. A marker that cannot
/// be read is such an error.
pub fn finish_pending(data_dir: &Path) -> Result<Option<PageStorageToken>, WipeError> {
    run_steps(data_dir, STEPS.len())?;
    delete_leftovers(data_dir);
    Ok(PageStorageToken::read(data_dir))
}

/// The first `count` steps of a pending wipe; all of them but in a test.
fn run_steps(data_dir: &Path, count: usize) -> Result<(), WipeError> {
    let PendingReset { kind, device } = match read_marker(data_dir)? {
        Marker::Missing => return Ok(()),
        Marker::Damaged(reason) => {
            // Something was to be cleared, and it does not say what may stay:
            // nothing does.
            eprintln!("heem: the reset marker does not parse: {reason}");
            PendingReset {
                kind: ResetKind::Reset,
                device: None,
            }
        }
        Marker::Pending(pending) => pending,
    };
    let attempt = Attempt {
        data_dir,
        kind,
        device: device.filter(|_| kind == ResetKind::AnotherPerson),
        leftovers: data_dir
            .join(LEFTOVERS)
            .join(uuid::Uuid::new_v4().to_string()),
    };
    STEPS.iter().take(count).try_for_each(|step| step(&attempt))
}

fn make_leftovers_folder(attempt: &Attempt) -> Result<(), WipeError> {
    Ok(std::fs::create_dir_all(&attempt.leftovers)?)
}

/// For all but a reset, while the old database is still there: a new one with
/// the kept tables. A copy that fails stops the wipe: nothing is moved.
fn build_new_database(attempt: &Attempt) -> Result<(), WipeError> {
    let old = attempt.data_dir.join(DATABASE);
    if attempt.kind == ResetKind::Reset || !old.try_exists()? {
        return Ok(());
    }
    // One found here may be half made.
    remove_new_database(attempt.data_dir)?;
    let new = attempt.data_dir.join(NEW_DATABASE);
    if let Err(error) = copy_kept_tables(&old, &new, attempt.device.as_ref()) {
        // Left behind, it would count as complete once the old one is gone.
        remove_new_database(attempt.data_dir)?;
        return Err(WipeError::KeepChoices(error));
    }
    Ok(())
}

fn move_aside(attempt: &Attempt) -> Result<(), WipeError> {
    let stray: &[&str] = match attempt.kind {
        ResetKind::Reset => &NEW_DATABASE_FILES,
        ResetKind::SignOut | ResetKind::AnotherPerson => &[],
    };
    let server_stays = attempt.kind == ResetKind::AnotherPerson;
    DATABASE_FILES
        .iter()
        .chain(&OTHER_FILES)
        .chain(&FOLDERS)
        .chain(stray)
        .filter(|name| !(server_stays && **name == SERVER_FILE))
        .try_for_each(|name| {
            missing_is_fine(std::fs::rename(
                attempt.data_dir.join(name),
                attempt.leftovers.join(name),
            ))
        })?;
    Ok(())
}

/// Only Android keeps which notifications were shown outside the database.
fn check_notifications(attempt: &Attempt) -> Result<(), WipeError> {
    if cfg!(target_os = "android") {
        notifications_gone(attempt.data_dir)?;
    }
    Ok(())
}

/// The app deletes these preferences at its start (HeemApplication.kt). They
/// are only checked here: the process may hold them, and would write them back.
fn notifications_gone(data_dir: &Path) -> io::Result<()> {
    for name in ["notifications.xml", "notifications.xml.bak"] {
        if data_dir.join("shared_prefs").join(name).try_exists()? {
            return Err(io::Error::other(format!("{name} is still there")));
        }
    }
    Ok(())
}

/// Give the new database its place, and the page storage a new token.
fn put_in_place(attempt: &Attempt) -> Result<(), WipeError> {
    let new = attempt.data_dir.join(NEW_DATABASE);
    if attempt.kind != ResetKind::Reset && new.try_exists()? {
        std::fs::rename(new, attempt.data_dir.join(DATABASE))?;
    }
    PageStorageToken::write_new(attempt.data_dir)?;
    Ok(sync_folder(attempt.data_dir)?)
}

fn remove_marker(attempt: &Attempt) -> Result<(), WipeError> {
    std::fs::remove_file(marker_path(attempt.data_dir))?;
    Ok(sync_folder(attempt.data_dir)?)
}

/// A failure is only logged: every later start tries again.
fn delete_leftovers(data_dir: &Path) {
    if let Err(error) = missing_is_fine(std::fs::remove_dir_all(data_dir.join(LEFTOVERS))) {
        eprintln!("heem: could not delete what a reset moved aside: {error}");
    }
}

fn missing_is_fine(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn remove_new_database(data_dir: &Path) -> io::Result<()> {
    NEW_DATABASE_FILES
        .iter()
        .try_for_each(|name| missing_is_fine(std::fs::remove_file(data_dir.join(name))))
}

impl PageStorageToken {
    fn path(data_dir: &Path) -> PathBuf {
        data_dir.join("page_storage_token")
    }

    fn write_new(data_dir: &Path) -> io::Result<()> {
        let token = uuid::Uuid::new_v4().to_string();
        stored_server::write_private(&Self::path(data_dir), &token)
    }

    fn read(data_dir: &Path) -> Option<Self> {
        match std::fs::read_to_string(Self::path(data_dir)) {
            Ok(token) => Some(Self(token)),
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    eprintln!("heem: could not read the page storage token: {error}");
                }
                None
            }
        }
    }
}

/// Copy the kept tables' rows into a new database, and close both. The sign-in
/// goes along only when it is of `device`.
fn copy_kept_tables(old: &Path, new: &Path, device: Option<&DeviceId>) -> Result<(), String> {
    let text = |error: rusqlite::Error| error.to_string();
    let old = old.to_str().ok_or("the data folder's path is not text")?;
    let store = DeviceStore::open(new).map_err(|error| error.to_string())?;
    let mut connection = store.lock().map_err(|error| error.to_string())?;
    connection
        .execute("ATTACH DATABASE ?1 AS previous", [old])
        .map_err(text)?;
    let transaction = connection.transaction().map_err(text)?;
    let new_sign_in = match device {
        Some(device) => transaction
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM previous.signed_in_device WHERE device_id = ?1)",
                [&device.0],
                |row| row.get(0),
            )
            .map_err(text)?,
        None => false,
    };
    let sign_in_tables: &[&str] = if new_sign_in { &SIGNED_IN_TABLES } else { &[] };
    for table in KEPT_TABLES.iter().chain(sign_in_tables) {
        transaction
            .execute(
                &format!("INSERT INTO main.{table} SELECT * FROM previous.{table}"),
                [],
            )
            .map_err(text)?;
    }
    if new_sign_in {
        // The address that was typed may not work: the pairing went over
        // another one of the same home. Without a key none is carried.
        transaction
            .execute(
                "INSERT INTO main.server_addresses \
                 SELECT * FROM previous.server_addresses WHERE server_key_fingerprint = \
                 (SELECT lower(server_key_fingerprint) FROM previous.kept_sign_in)",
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
    use std::time::Duration;

    use super::super::lock::lock_data_folder;
    use super::super::{reset_for_sign_out, write_marker};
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
                 INSERT INTO command_shortcuts VALUES ('open_launcher', 'Alt+Space', 5);
                 INSERT INTO chosen_microphones VALUES (1, 'usb', 'Desk', 5);
                 INSERT INTO heard_microphones VALUES ('usb', 5);
                 INSERT INTO assistant_window_choices VALUES (1, 'ends', 1);
                 INSERT INTO assistant_window_sizes VALUES ('large', 1, 5);
                 INSERT INTO shared_screen_card_choices VALUES (1, 'nothing', 1, 5);
                 INSERT INTO release_candidate_choices VALUES (1, 1, 5);
                 INSERT INTO server_addresses VALUES ('pin', 'home:8443', 'home', 0, 5);
                 INSERT INTO server_addresses VALUES ('other', 'away:8443', 'home', 0, 5);
                 INSERT INTO kept_sign_in VALUES (1, 'home:8443', 'pin', 'secret');
                 INSERT INTO signed_in_device VALUES (1, 'device-2', 5);
                 INSERT INTO signed_in_person VALUES (1, 'robin', 0);
                 INSERT INTO last_page VALUES (1, 'lists');
                 INSERT INTO waiting_feedback_reports
                     VALUES ('report-1', 'bug_report', 'It stops.', '1', 'desktop', 5);
                 INSERT INTO waiting_feedback_report_log_lines
                     VALUES ('report-1', 0, 'a line');",
            )
            .unwrap();
        for name in OTHER_FILES {
            std::fs::write(dir.join(name), "{}").unwrap();
        }
        for name in FOLDERS {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            std::fs::write(dir.join(name).join("picture"), "x").unwrap();
        }
        std::fs::write(dir.join("web_view_file"), "x").unwrap();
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

    /// `sign_in_rows` is 1 when the sign-in is of the marker's device.
    fn assert_wiped(dir: &Path, kind: ResetKind, sign_in_rows: i64) {
        let gone = OTHER_FILES
            .iter()
            .chain(&FOLDERS)
            .chain(&NEW_DATABASE_FILES)
            .chain(&[LEFTOVERS]);
        for name in gone {
            let stays = kind == ResetKind::AnotherPerson && *name == SERVER_FILE;
            assert_eq!(dir.join(name).exists(), stays, "{name}");
        }
        assert!(!marker_path(dir).exists());
        assert!(dir.join("web_view_file").exists());
        match kind {
            ResetKind::Reset => {
                for name in DATABASE_FILES {
                    assert!(!dir.join(name).exists(), "{name} is still there");
                }
            }
            ResetKind::SignOut | ResetKind::AnotherPerson => {
                for table in KEPT_TABLES {
                    assert_eq!(rows(dir, table), 1, "{table}");
                }
                for table in SIGNED_IN_TABLES {
                    assert_eq!(rows(dir, table), sign_in_rows, "{table}");
                }
                // Only the addresses of the home of the new sign-in stay.
                assert_eq!(rows(dir, "server_addresses"), sign_in_rows);
                let store = DeviceStore::open(dir.join(DATABASE)).unwrap();
                let of_home = store.server_addresses("pin").unwrap().len();
                assert_eq!(i64::try_from(of_home).unwrap(), sign_in_rows);
                assert_eq!(rows(dir, "waiting_feedback_reports"), 0);
                assert_eq!(rows(dir, "waiting_feedback_report_log_lines"), 0);
                assert_eq!(rows(dir, "waiting_feedback_report_pictures"), 0);
            }
        }
    }

    #[test]
    fn a_wipe_cut_off_after_any_step_finishes_at_the_next_start() {
        // The kind, the marker's device and how many sign-ins stay. With another
        // device in the marker, the sign-in is still the first person's.
        for (kind, device, sign_ins) in [
            (ResetKind::Reset, None, 0),
            (ResetKind::SignOut, None, 0),
            (ResetKind::AnotherPerson, Some("device-2"), 1),
            (ResetKind::AnotherPerson, Some("device-3"), 0),
            (ResetKind::AnotherPerson, None, 0),
        ] {
            let device = device.map(|id: &str| DeviceId(id.to_owned()));
            // At 0 only the marker is written: a crash right after a reset
            // wrote it, before the server was asked.
            for count in 0..=STEPS.len() {
                let dir = tempfile::tempdir().unwrap();
                let dir = dir.path();
                filled(dir);
                write_marker(dir, kind, device.as_ref()).unwrap();
                run_steps(dir, count).unwrap();

                let token = finish_pending(dir).unwrap().expect("a token");
                assert_wiped(dir, kind, sign_ins);

                // A further start changes nothing.
                let again = finish_pending(dir).unwrap().expect("a token");
                assert_eq!(again.0, token.0);
                assert_wiped(dir, kind, sign_ins);
            }
        }
    }

    #[test]
    fn what_cannot_be_moved_keeps_the_marker_and_the_old_files() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        filled(dir);
        write_marker(dir, ResetKind::SignOut, None).unwrap();
        // A file where the folder for the old data belongs.
        std::fs::write(dir.join(LEFTOVERS), "in the way").unwrap();
        let database = std::fs::read(dir.join(DATABASE)).unwrap();

        assert!(matches!(finish_pending(dir), Err(WipeError::Other(_))));

        assert!(marker_path(dir).exists());
        assert_eq!(std::fs::read(dir.join(DATABASE)).unwrap(), database);
        for name in OTHER_FILES.iter().chain(&FOLDERS) {
            assert!(dir.join(name).exists(), "{name} is gone");
        }

        std::fs::remove_file(dir.join(LEFTOVERS)).unwrap();
        finish_pending(dir).unwrap();
        assert_wiped(dir, ResetKind::SignOut, 0);
    }

    #[test]
    fn notification_preferences_that_are_left_are_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let preferences = dir.path().join("shared_prefs");
        notifications_gone(dir.path()).unwrap();
        std::fs::create_dir(&preferences).unwrap();
        for name in ["notifications.xml", "notifications.xml.bak"] {
            std::fs::write(preferences.join(name), "x").unwrap();
            assert!(notifications_gone(dir.path()).is_err(), "{name}");
            std::fs::remove_file(preferences.join(name)).unwrap();
        }
        notifications_gone(dir.path()).unwrap();
    }

    fn assert_untouched(dir: &Path) {
        assert_eq!(rows(dir, "kept_sign_in"), 1);
        for name in OTHER_FILES.iter().chain(&FOLDERS) {
            assert!(dir.join(name).exists(), "{name} is gone");
        }
    }

    #[test]
    fn a_damaged_marker_clears_everything() {
        let damaged: [&[u8]; 2] = [b"{\"kind\":", b"{\"kind\":\"reset\",\"x\":\"\xff\"}"];
        for marker in damaged {
            let dir = tempfile::tempdir().unwrap();
            let dir = dir.path();
            filled(dir);
            std::fs::write(marker_path(dir), marker).unwrap();

            assert!(finish_pending(dir).unwrap().is_some());

            assert_wiped(dir, ResetKind::Reset, 0);
        }
    }

    #[test]
    fn a_marker_that_cannot_be_read_is_an_error_and_moves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        filled(dir);
        // A folder cannot be read as a file, also not by root.
        std::fs::create_dir(marker_path(dir)).unwrap();

        assert!(finish_pending(dir).is_err());

        assert!(marker_path(dir).is_dir());
        assert_untouched(dir);
    }

    #[test]
    fn a_copy_that_fails_keeps_the_source_until_a_reset_takes_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        filled(dir);
        DeviceStore::open(dir.join(DATABASE))
            .unwrap()
            .lock()
            .unwrap()
            .execute_batch("DROP TABLE chosen_microphones")
            .unwrap();
        write_marker(dir, ResetKind::SignOut, None).unwrap();

        assert!(matches!(
            finish_pending(dir),
            Err(WipeError::KeepChoices(_))
        ));

        assert!(marker_path(dir).exists());
        for name in NEW_DATABASE_FILES {
            assert!(!dir.join(name).exists(), "{name} is still there");
        }
        assert_untouched(dir);

        let held = lock_data_folder(dir, Duration::ZERO).unwrap();
        reset_for_sign_out(&held, dir).unwrap();
        finish_pending(dir).unwrap();
        assert_wiped(dir, ResetKind::Reset, 0);
    }
}
