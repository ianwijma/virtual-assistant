//! Reset and sign out. The page asks with `reset_begin`, which writes a
//! marker, and `reset_restart`. At the next start, before anything opens the
//! device store, `finish_pending` wipes what the marker asks for.
//!
//! What the server answered to this device's own removal decides what may be
//! asked (`ServerRemoval`).
//!
//! A reset needs no answer, so it works without the server; a crash after its
//! marker is written finishes it. It is refused when the server said that an
//! admin has to confirm: a household tablet then clears nothing. A household
//! tablet that is signed in also waits for the server's answer. A sign-out
//! needs an answer: the removal is done, or the server refused it, and then the
//! server keeps the device until an admin removes it. A crash before the marker
//! is written leaves the data here, and a reset still works from there. When a
//! sign-out cannot keep the computer's choices, the failure page can make a
//! reset of it, which needs no copy of the old database.

mod lock;
mod wipe;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use heem_bridge::relay::OwnRemoval;
use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::stored_server;

use lock::DataFolderLock;
use wipe::{WipeError, finish_pending};

/// The page the app shows, and does nothing else, when a wipe did not finish.
const FAILED_PAGE: &str = "start-failed.html";
/// The same page, saying that another process still holds the data folder.
const STILL_RUNNING_PAGE: &str = "start-failed.html?reason=still_running";
/// The same page for a sign-out that could not keep the computer's choices,
/// which offers a reset too.
const SIGN_OUT_PAGE: &str = "start-failed.html?reason=sign_out";
/// How long a start waits for another process to let the data folder go.
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// In the app's state when this process showed that page and started nothing.
struct StartFailed {
    /// A sign-out could not keep the computer's choices: a reset may take its
    /// place.
    choices_not_kept: bool,
}

/// What has to happen before anything opens the device store: this process
/// takes the data folder, then finishes a wipe left to do. On an error, gives
/// the page that says so, and nothing else may start.
pub fn before_the_store(app: &tauri::App, data_dir: &Path) -> Result<(), &'static str> {
    let failed = |page| {
        app.manage(StartFailed {
            choices_not_kept: page == SIGN_OUT_PAGE,
        });
        Err(page)
    };
    match lock::lock_data_folder(data_dir, LOCK_WAIT) {
        Ok(lock) => {
            app.manage(lock);
        }
        Err(error) => {
            eprintln!("heem: could not lock the data folder: {error}");
            return failed(if error.kind() == io::ErrorKind::WouldBlock {
                STILL_RUNNING_PAGE
            } else {
                FAILED_PAGE
            });
        }
    }
    match finish_pending(data_dir) {
        Ok(token) => {
            if let Some(token) = token {
                app.manage(token);
            }
            Ok(())
        }
        // Old data is still there.
        Err(error) => {
            eprintln!("heem: could not finish the reset: {error}");
            failed(match error {
                WipeError::KeepChoices(_) => SIGN_OUT_PAGE,
                WipeError::Other(_) => FAILED_PAGE,
            })
        }
    }
}

/// The two ways a device is cleared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResetKind {
    /// Everything the device holds is cleared.
    Reset,
    /// As a reset, but the computer's own choices stay.
    SignOut,
}

/// What the marker file holds.
#[derive(Serialize, Deserialize)]
struct PendingReset {
    kind: ResetKind,
}

/// The marker as found. One that cannot be read is an error, not one of these:
/// it may still ask for a wipe.
enum Marker {
    Missing,
    /// It was read and does not parse.
    Damaged(String),
    Pending(ResetKind),
}

/// What the server answered to this device's own removal, and whether a
/// household tablet is signed in. An answer stays until a new removal or a
/// sign-in replaces it, or a marker is written for it. The lock is also held
/// while a marker is checked and written.
#[derive(Clone, Default)]
pub struct ServerRemoval {
    state: Arc<Mutex<Removal>>,
    /// Whether this is the Android app. A phone can never be a household
    /// device, so a sign-in without a person there is a household tablet.
    android: bool,
}

#[derive(Default)]
struct Removal {
    answer: OwnRemoval,
    /// The open connection has signed in a household tablet.
    household_tablet_signed_in: bool,
}

impl ServerRemoval {
    pub fn new(android: bool) -> Self {
        Self {
            android,
            ..Self::default()
        }
    }

    pub fn set(&self, answer: OwnRemoval) {
        self.lock().answer = answer;
    }

    /// The server signed this device in, with a person or without one.
    pub fn signed_in(&self, person: bool) {
        self.lock().household_tablet_signed_in = self.android && !person;
    }

    /// A needed confirmation holds for its connection only: it never allows
    /// anything, and without home a household tablet may be reset by anyone.
    /// The other answers stay, as the connection may end right after them.
    pub fn connection_ended(&self) {
        let mut removal = self.lock();
        removal.household_tablet_signed_in = false;
        if removal.answer == OwnRemoval::ConfirmationNeeded {
            removal.answer = OwnRemoval::Unanswered;
        }
    }

    fn lock(&self) -> MutexGuard<'_, Removal> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Made anew by each wipe, and kept, so that the page storage is cleared once
/// for each wipe, however often the app stops in between.
pub struct PageStorageToken(String);

impl PageStorageToken {
    /// Clears `localStorage` before any page script, unless it was already
    /// cleared for this token.
    pub fn page_storage_script(&self) -> String {
        let token = format!("{:?}", self.0);
        format!(
            "if (localStorage.getItem(\"heem.reset\") !== {token}) {{ \
             localStorage.clear(); localStorage.setItem(\"heem.reset\", {token}); }}"
        )
    }
}

fn marker_path(data_dir: &Path) -> PathBuf {
    data_dir.join("pending_reset.json")
}

fn read_marker(data_dir: &Path) -> io::Result<Marker> {
    let bytes = match std::fs::read(marker_path(data_dir)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Marker::Missing),
        read => read?,
    };
    let parsed = String::from_utf8(bytes)
        .map_err(|error| error.to_string())
        .and_then(|text| {
            serde_json::from_str::<PendingReset>(&text).map_err(|error| error.to_string())
        });
    Ok(match parsed {
        Ok(pending) => Marker::Pending(pending.kind),
        Err(reason) => Marker::Damaged(reason),
    })
}

/// Makes renames and deletes in the folder last over a power cut.
fn sync_folder(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    std::fs::File::open(dir)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

fn write_marker(data_dir: &Path, kind: ResetKind) -> io::Result<()> {
    std::fs::create_dir_all(data_dir)?;
    let text = serde_json::to_string(&PendingReset { kind })?;
    stored_server::write_private(&marker_path(data_dir), &text)?;
    // The marker has its name now, so the next start wipes: that is a success,
    // also when the folder cannot be synced.
    if let Err(error) = sync_folder(data_dir) {
        eprintln!("heem: could not sync the folder of the reset marker: {error}");
    }
    Ok(())
}

/// Keep what is to be cleared, unless that may not be asked now. Only the
/// process that holds the data folder may: the lock is asked for as proof.
fn begin(
    _held: &DataFolderLock,
    data_dir: &Path,
    removal: &ServerRemoval,
    kind: ResetKind,
) -> Result<(), String> {
    let mut removal = removal.lock();
    match read_marker(data_dir).map_err(|error| error.to_string())? {
        // Asked again, such as after a restart that failed.
        Marker::Pending(pending) if pending == kind => return Ok(()),
        Marker::Pending(_) => return Err("Another reset is waiting for a restart.".to_owned()),
        Marker::Missing | Marker::Damaged(_) => {}
    }
    let refusal = match (kind, removal.answer) {
        // With home in reach, a household tablet's reset waits for its answer.
        (ResetKind::Reset, OwnRemoval::Unanswered) if removal.household_tablet_signed_in => {
            Some("The server has not answered the removal of this device.")
        }
        (ResetKind::SignOut, OwnRemoval::Unanswered) => {
            Some("The server has not answered the removal of this device.")
        }
        (ResetKind::SignOut, OwnRemoval::ConfirmationNeeded) => {
            Some("An admin has to confirm before this device can be signed out.")
        }
        (ResetKind::Reset, OwnRemoval::ConfirmationNeeded) => {
            Some("An admin has to confirm before this device can be reset.")
        }
        _ => None,
    };
    if let Some(refusal) = refusal {
        return Err(refusal.to_owned());
    }
    write_marker(data_dir, kind).map_err(|error| error.to_string())?;
    // The marker has used the answer up.
    removal.answer = OwnRemoval::Unanswered;
    Ok(())
}

/// Make a reset of the sign-out that waits: the next start then clears
/// everything, which needs nothing of the old database.
fn reset_for_sign_out(_held: &DataFolderLock, data_dir: &Path) -> Result<(), String> {
    match read_marker(data_dir).map_err(|error| error.to_string())? {
        Marker::Pending(ResetKind::SignOut) => {
            write_marker(data_dir, ResetKind::Reset).map_err(|error| error.to_string())
        }
        _ => Err("No sign out is waiting.".to_owned()),
    }
}

/// Only the main window has the settings and the failure page, so only it may
/// ask.
fn main_only(window: &tauri::WebviewWindow) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Only the main window may reset this device.".to_owned());
    }
    Ok(())
}

fn data_dir_for(window: &tauri::WebviewWindow) -> Result<PathBuf, String> {
    main_only(window)?;
    window
        .app_handle()
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())
}

/// Keep that the device is to be cleared at the next start.
#[tauri::command]
pub fn reset_begin(
    window: tauri::WebviewWindow,
    removal: tauri::State<'_, ServerRemoval>,
    kind: ResetKind,
) -> Result<(), String> {
    let data_dir = data_dir_for(&window)?;
    match window.try_state::<DataFolderLock>() {
        Some(held) => begin(&held, &data_dir, &removal, kind),
        None => simulated(&window, kind),
    }
}

/// The fake core takes no lock, and the data folder may be a developer's own:
/// a reset only seems to work there, and nothing is written. A fake server
/// never removes a device, so a sign-out is refused.
fn simulated(window: &tauri::WebviewWindow, kind: ResetKind) -> Result<(), String> {
    if window.try_state::<StartFailed>().is_some() || kind == ResetKind::SignOut {
        return Err("This process may not clear the device.".to_owned());
    }
    Ok(())
}

/// Restart the app, which then clears the device.
#[tauri::command]
pub fn reset_restart(window: tauri::WebviewWindow) -> Result<(), String> {
    let data_dir = data_dir_for(&window)?;
    if window.try_state::<DataFolderLock>().is_none() {
        return simulated(&window, ResetKind::Reset);
    }
    let marker = read_marker(&data_dir).map_err(|error| error.to_string())?;
    if !matches!(marker, Marker::Pending(_)) {
        return Err("No reset was begun.".to_owned());
    }
    restart(&window)
}

/// The failure page's "Try again": restart the app, which tries the start anew.
#[tauri::command]
pub fn start_again(window: tauri::WebviewWindow) -> Result<(), String> {
    main_only(&window)?;
    if window.try_state::<StartFailed>().is_none() {
        return Err("Heem did not fail to start.".to_owned());
    }
    restart(&window)
}

/// The failure page's "Reset this app": clear everything instead of the
/// sign-out that could not keep the computer's choices, then restart.
#[tauri::command]
pub fn reset_instead(window: tauri::WebviewWindow) -> Result<(), String> {
    let data_dir = data_dir_for(&window)?;
    let Some(failed) = window.try_state::<StartFailed>() else {
        return Err("Heem did not fail to start.".to_owned());
    };
    if !failed.choices_not_kept {
        return Err("A reset is not offered for this failure.".to_owned());
    }
    let Some(held) = window.try_state::<DataFolderLock>() else {
        return Err("Another Heem holds the data folder.".to_owned());
    };
    reset_for_sign_out(&held, &data_dir)?;
    restart(&window)
}

fn restart(window: &tauri::WebviewWindow) -> Result<(), String> {
    #[cfg(desktop)]
    {
        // Not `restart()`: on the main thread it skips the exit events, and
        // the single-instance name must be given up first.
        window.app_handle().request_restart();
        Ok(())
    }
    // Tauri's restart does not suit an Android app, so the activity does it.
    #[cfg(target_os = "android")]
    {
        crate::app_settings::call_activity(window, "restartApp")
    }
    #[cfg(not(any(desktop, target_os = "android")))]
    {
        let _ = window;
        Err("This device cannot restart the app yet. Close it and open it again.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_servers_answer_decides_what_may_begin_and_a_damaged_marker_blocks_nothing() {
        use OwnRemoval::{ConfirmationNeeded, Refused, Removed, Unanswered};
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let removal = ServerRemoval::default();
        let held = lock::lock_data_folder(dir, Duration::ZERO).unwrap();
        let ask = |kind| begin(&held, dir, &removal, kind);

        // An answer is used up once its marker is written.
        removal.set(Removed);
        ask(ResetKind::SignOut).unwrap();
        assert_eq!(removal.lock().answer, Unanswered);

        // The answer, then whether a sign-out and a reset may begin.
        for (answer, sign_out, reset) in [
            (Unanswered, false, true),
            (Removed, true, true),
            (ConfirmationNeeded, false, false),
            (Refused, true, true),
        ] {
            for (kind, allowed) in [(ResetKind::SignOut, sign_out), (ResetKind::Reset, reset)] {
                removal.set(answer);
                std::fs::write(marker_path(dir), "not a marker").unwrap();
                assert_eq!(ask(kind).is_ok(), allowed, "{answer:?} {kind:?}");
            }
        }

        // The same again is fine; the other kind may not take its place.
        std::fs::remove_file(marker_path(dir)).unwrap();
        removal.set(Removed);
        ask(ResetKind::SignOut).unwrap();
        ask(ResetKind::SignOut).unwrap();
        assert!(ask(ResetKind::Reset).is_err());
        assert!(matches!(
            read_marker(dir),
            Ok(Marker::Pending(ResetKind::SignOut))
        ));
    }

    #[test]
    fn only_a_needed_confirmation_ends_with_its_connection() {
        use OwnRemoval::{ConfirmationNeeded, Refused, Removed, Unanswered};
        let removal = ServerRemoval::default();
        for (answer, kept) in [
            (Refused, Refused),
            (ConfirmationNeeded, Unanswered),
            (Removed, Removed),
        ] {
            removal.set(answer);
            removal.connection_ended();
            assert_eq!(removal.lock().answer, kept);
        }
    }

    #[test]
    fn a_signed_in_household_tablet_is_reset_only_after_an_answer() {
        use OwnRemoval::{ConfirmationNeeded, Refused, Removed, Unanswered};
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let held = lock::lock_data_folder(dir, Duration::ZERO).unwrap();

        // Household tablet, signed in, answer, then whether a reset may begin.
        for (household, signed_in, answer, allowed) in [
            (true, true, Unanswered, false),
            (true, true, Removed, true),
            (true, true, Refused, true),
            (true, true, ConfirmationNeeded, false),
            (true, false, Unanswered, true),
            (false, true, Unanswered, true),
        ] {
            let removal = ServerRemoval::new(true);
            // A signed-in device with a person is no household tablet.
            removal.signed_in(!household);
            if !signed_in {
                removal.connection_ended();
            }
            removal.set(answer);
            let began = begin(&held, dir, &removal, ResetKind::Reset);
            assert_eq!(began.is_ok(), allowed, "{household} {signed_in} {answer:?}");
            let _ = std::fs::remove_file(marker_path(dir));
        }

        // A desktop without a person keeps writing the marker first.
        let desktop = ServerRemoval::new(false);
        desktop.signed_in(false);
        begin(&held, dir, &desktop, ResetKind::Reset).unwrap();
    }
}
