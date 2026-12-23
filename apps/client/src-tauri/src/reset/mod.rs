//! Reset and sign out. The page asks with `reset_begin`, which writes a
//! marker, and `reset_restart`. At the next start, before anything opens the
//! device store, `finish_pending` wipes what the marker asks for.
//!
//! A reset writes its marker before the server is asked, so a crash after that
//! finishes the reset. A sign-out writes it after the server's yes; a crash in
//! between leaves the data here with a credential the server refuses, and a
//! reset still works from there.

mod lock;
mod wipe;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::stored_server;

use lock::DataFolderLock;
use wipe::finish_pending;

/// The page the app shows, and does nothing else, when a wipe did not finish.
const FAILED_PAGE: &str = "start-failed.html";
/// The same page, saying that another process still holds the data folder.
const STILL_RUNNING_PAGE: &str = "start-failed.html?reason=still_running";
/// How long a start waits for another process to let the data folder go.
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// In the app's state when this process showed that page and started nothing.
struct StartFailed;

/// What has to happen before anything opens the device store: this process
/// takes the data folder, then finishes a wipe left to do. On an error, gives
/// the page that says so, and nothing else may start.
pub fn before_the_store(app: &tauri::App, data_dir: &Path) -> Result<(), &'static str> {
    let failed = |page| {
        app.manage(StartFailed);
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
            failed(FAILED_PAGE)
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

/// Whether the server has removed this device since its last sign-in, which a
/// sign-out needs. The lock is also held while a marker is checked and written.
#[derive(Clone, Default)]
pub struct ServerRemoval(Arc<Mutex<bool>>);

impl ServerRemoval {
    pub fn set(&self, removed: bool) {
        *self.lock() = removed;
    }

    fn lock(&self) -> MutexGuard<'_, bool> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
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
    let removed = removal.lock();
    match read_marker(data_dir).map_err(|error| error.to_string())? {
        // Asked again, such as after a restart that failed.
        Marker::Pending(pending) if pending == kind => Ok(()),
        Marker::Pending(_) => Err("Another reset is waiting for a restart.".to_owned()),
        _ if kind == ResetKind::SignOut && !*removed => {
            Err("The server has not removed this device.".to_owned())
        }
        _ => write_marker(data_dir, kind).map_err(|error| error.to_string()),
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
    fn a_sign_out_needs_the_servers_yes_and_a_damaged_marker_blocks_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let removal = ServerRemoval::default();
        let held = lock::lock_data_folder(dir, Duration::ZERO).unwrap();
        let ask = |kind| begin(&held, dir, &removal, kind);
        std::fs::write(marker_path(dir), "not a marker").unwrap();

        assert!(ask(ResetKind::SignOut).is_err());
        removal.set(true);
        ask(ResetKind::SignOut).unwrap();

        // The same again is fine; the other kind may not take its place.
        removal.set(false);
        ask(ResetKind::SignOut).unwrap();
        assert!(ask(ResetKind::Reset).is_err());
        assert!(matches!(
            read_marker(dir),
            Ok(Marker::Pending(ResetKind::SignOut))
        ));
    }
}
