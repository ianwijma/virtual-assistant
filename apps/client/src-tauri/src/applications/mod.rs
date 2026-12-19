//! The applications installed on this computer: an index of its desktop
//! entries in the device store, kept up to date each time the launcher asks,
//! and a command that starts one.

mod desktop_entry;
mod launch;
#[cfg(all(test, unix))]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::storage::DeviceStore;
use crate::storage::installed_applications::{
    InstalledApplication, installed_application, installed_applications,
    replace_installed_applications,
};

pub use desktop_entry::scan_applications;
pub use launch::launch;

/// The folders desktop entries are looked for in, first folder first:
/// `$XDG_DATA_HOME` (default `$HOME/.local/share`), then each of
/// `$XDG_DATA_DIRS` (default `/usr/local/share:/usr/share`).
pub fn xdg_data_dirs() -> Vec<PathBuf> {
    let non_empty = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let mut dirs = Vec::new();
    match non_empty("XDG_DATA_HOME") {
        Some(home) => dirs.push(PathBuf::from(home)),
        None => {
            if let Some(home) = non_empty("HOME") {
                dirs.push(PathBuf::from(home).join(".local/share"));
            }
        }
    }
    let system = non_empty("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(
        system
            .split(':')
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from),
    );
    dirs
}

/// Scan the data folders, make the table match, and return its rows.
pub fn refresh_index(
    store: &DeviceStore,
    data_dirs: &[PathBuf],
) -> Result<Vec<InstalledApplication>, String> {
    let applications = scan_applications(data_dirs);
    let mut connection = store.lock().map_err(|error| error.to_string())?;
    replace_installed_applications(&mut connection, &applications)
        .map_err(|error| error.to_string())?;
    installed_applications(&connection).map_err(|error| error.to_string())
}

/// Fill the index once in the background, so it is ready at the first open.
pub fn refresh_at_start(store: Arc<DeviceStore>) {
    std::thread::spawn(move || {
        if let Err(error) = refresh_index(&store, &xdg_data_dirs()) {
            eprintln!("heem: could not index the installed applications: {error}");
        }
    });
}

/// What the launcher shows of an installed application.
#[derive(Clone, Debug, Serialize)]
pub struct LauncherApplication {
    pub desktop_file_id: String,
    pub application_name: String,
}

/// The installed applications, after a fresh scan: what was installed or
/// removed since the last open is picked up. Empty without a device store
/// (the fake core).
#[tauri::command]
pub fn launcher_applications(app: AppHandle) -> Result<Vec<LauncherApplication>, String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(Vec::new());
    };
    Ok(refresh_index(&store, &xdg_data_dirs())?
        .into_iter()
        .map(|application| LauncherApplication {
            desktop_file_id: application.desktop_file_id,
            application_name: application.application_name,
        })
        .collect())
}

/// Start the installed application with this desktop file ID.
#[tauri::command]
pub fn launch_application(app: AppHandle, desktop_file_id: String) -> Result<(), String> {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return Ok(());
    };
    let application = {
        let connection = store.lock().map_err(|error| error.to_string())?;
        installed_application(&connection, &desktop_file_id).map_err(|error| error.to_string())?
    };
    let application =
        application.ok_or_else(|| format!("no installed application {desktop_file_id}"))?;
    launch(&application)
}
