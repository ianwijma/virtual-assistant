//! Reset and sign out. The page asks with `reset_begin`, which writes a
//! marker, and `reset_restart`. At the next start, before anything opens the
//! device store, `finish_pending` wipes what the marker asks for.

mod wipe;

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::stored_server;

pub use wipe::finish_pending;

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

/// This start wiped the device, so the windows clear the page storage.
pub struct Wiped {
    /// Random, so that each wipe clears the page storage once.
    token: String,
}

impl Wiped {
    fn new() -> Self {
        Self {
            token: uuid::Uuid::new_v4().to_string(),
        }
    }

    /// Clears `localStorage` before any page script, the first time a page of
    /// this wipe loads. A later load finds the token and clears nothing.
    pub fn page_storage_script(&self) -> String {
        let token = &self.token;
        format!(
            "if (localStorage.getItem(\"heem.reset\") !== \"{token}\") {{ \
             localStorage.clear(); localStorage.setItem(\"heem.reset\", \"{token}\"); }}"
        )
    }
}

fn marker_path(data_dir: &Path) -> PathBuf {
    data_dir.join("pending_reset.json")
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
pub fn reset_begin(window: tauri::WebviewWindow, kind: ResetKind) -> Result<(), String> {
    write_marker(&data_dir_for(&window)?, kind).map_err(|error| error.to_string())
}

/// Restart the app, which then clears the device.
#[tauri::command]
pub fn reset_restart(window: tauri::WebviewWindow) -> Result<(), String> {
    if !marker_path(&data_dir_for(&window)?).exists() {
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
