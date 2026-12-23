//! Reset and sign out. The page asks with `reset_begin`, which writes a
//! marker, and `reset_restart`. At the next start, before anything opens the
//! device store, `finish_pending` wipes what the marker asks for.

mod wipe;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::stored_server;

pub use wipe::finish_pending;

/// The page the app shows, and does nothing else, when a wipe did not finish.
pub const FAILED_PAGE: &str = "reset-failed.html";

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

/// The marker as found.
enum Marker {
    Missing,
    /// It is there, but cannot be read or does not parse.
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

fn read_marker(data_dir: &Path) -> Marker {
    match std::fs::read_to_string(marker_path(data_dir)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Marker::Missing,
        Err(error) => Marker::Damaged(error.to_string()),
        Ok(text) => match serde_json::from_str::<PendingReset>(&text) {
            Ok(pending) => Marker::Pending(pending.kind),
            Err(error) => Marker::Damaged(error.to_string()),
        },
    }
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
    sync_folder(data_dir)
}

/// Keep what is to be cleared, unless that may not be asked now.
fn begin(data_dir: &Path, removal: &ServerRemoval, kind: ResetKind) -> Result<(), String> {
    let removed = removal.lock();
    match read_marker(data_dir) {
        // Asked again, such as after a restart that failed.
        Marker::Pending(pending) if pending == kind => Ok(()),
        Marker::Pending(_) => Err("Another reset is waiting for a restart.".to_owned()),
        _ if kind == ResetKind::SignOut && !*removed => {
            Err("The server has not removed this device.".to_owned())
        }
        _ => write_marker(data_dir, kind).map_err(|error| error.to_string()),
    }
}

/// Only the main window has the settings, so only it may ask.
fn data_dir_for(window: &tauri::WebviewWindow) -> Result<PathBuf, String> {
    if window.label() != "main" {
        return Err("Only the main window may reset this device.".to_owned());
    }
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
    begin(&data_dir_for(&window)?, &removal, kind)
}

/// Restart the app, which then clears the device.
#[tauri::command]
pub fn reset_restart(window: tauri::WebviewWindow) -> Result<(), String> {
    if !matches!(read_marker(&data_dir_for(&window)?), Marker::Pending(_)) {
        return Err("No reset was begun.".to_owned());
    }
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
        crate::app_settings::call_activity(&window, "restartApp")
    }
    #[cfg(not(any(desktop, target_os = "android")))]
    Err("This device cannot restart the app yet. Close it and open it again.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_out_needs_the_servers_yes_and_a_damaged_marker_blocks_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let removal = ServerRemoval::default();
        std::fs::write(marker_path(dir), "not a marker").unwrap();

        assert!(begin(dir, &removal, ResetKind::SignOut).is_err());
        removal.set(true);
        begin(dir, &removal, ResetKind::SignOut).unwrap();

        // The same again is fine; the other kind may not take its place.
        removal.set(false);
        begin(dir, &removal, ResetKind::SignOut).unwrap();
        assert!(begin(dir, &removal, ResetKind::Reset).is_err());
        assert!(matches!(
            read_marker(dir),
            Marker::Pending(ResetKind::SignOut)
        ));
    }
}
