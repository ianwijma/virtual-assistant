//! The applications installed on this computer: an index of its desktop
//! entries in the device store, kept up to date each time the launcher asks,
//! and a command that starts one.

pub(crate) mod desktop_entry;
mod icon;
pub(crate) mod launch;
#[cfg(all(test, unix))]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::storage::DeviceStore;
use crate::storage::installed_applications::{
    InstalledApplication, installed_application, installed_applications,
    replace_installed_applications,
};

pub use desktop_entry::{Environment, scan_applications};
pub use launch::launch;

/// How many icons one ask may name: the page asks for the rows on show.
const MAX_ICONS_PER_ASK: usize = 32;

/// Held for a whole refresh, so a slow older scan cannot write over a newer one.
static REFRESH: Mutex<()> = Mutex::new(());

/// The folders desktop entries are looked for in, first folder first:
/// `$XDG_DATA_HOME` (default `$HOME/.local/share`), then each of
/// `$XDG_DATA_DIRS` (default `/usr/local/share:/usr/share`). Relative folders
/// are ignored. Outside Linux there are none.
pub fn xdg_data_dirs() -> Vec<PathBuf> {
    if !cfg!(target_os = "linux") {
        return Vec::new();
    }
    let non_empty = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let mut dirs = Vec::new();
    // A relative XDG_DATA_HOME is invalid: the default user folder is used.
    match non_empty("XDG_DATA_HOME").filter(|home| PathBuf::from(home).is_absolute()) {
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
    dirs.retain(|dir| dir.is_absolute());
    dirs
}

/// Scan the data folders, make the table match, and return its rows.
pub fn refresh_index(
    store: &DeviceStore,
    data_dirs: &[PathBuf],
) -> Result<Vec<InstalledApplication>, String> {
    let _refreshing = REFRESH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let applications = scan_applications(data_dirs, &Environment::from_process());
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
/// (the fake core). The scan runs on a blocking worker, not the UI thread.
#[tauri::command]
pub async fn launcher_applications(app: AppHandle) -> Result<Vec<LauncherApplication>, String> {
    tauri::async_runtime::spawn_blocking(move || {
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
    })
    .await
    .map_err(|error| error.to_string())?
}

/// The own icons of these applications, as data addresses by desktop file ID.
/// An application whose icon is not found or cannot be shown is left out. The
/// lookup runs on a blocking worker, and only for the rows on show.
#[tauri::command]
pub async fn launcher_application_icons(
    app: AppHandle,
    desktop_file_ids: Vec<String>,
) -> Result<HashMap<String, String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
            return Ok(HashMap::new());
        };
        let mut icons = HashMap::new();
        // The person's icon theme is read once for the whole batch.
        let theme = icon::current_theme();
        for desktop_file_id in desktop_file_ids.into_iter().take(MAX_ICONS_PER_ASK) {
            let application = {
                let connection = store.lock().map_err(|error| error.to_string())?;
                installed_application(&connection, &desktop_file_id)
                    .map_err(|error| error.to_string())?
            };
            let Some(icon_name) = application.and_then(|application| application.icon_name) else {
                continue;
            };
            if let Some(url) = icon::icon_data_url(&icon_name, &theme) {
                icons.insert(desktop_file_id, url);
            }
        }
        Ok(icons)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Start the installed application with this desktop file ID. Its desktop
/// file is read again first; one that is gone or no longer launchable is
/// refused.
#[tauri::command]
pub async fn launch_application(app: AppHandle, desktop_file_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
            return Ok(());
        };
        let application = {
            let connection = store.lock().map_err(|error| error.to_string())?;
            installed_application(&connection, &desktop_file_id)
                .map_err(|error| error.to_string())?
        };
        let application =
            application.ok_or_else(|| format!("no installed application {desktop_file_id}"))?;
        launch(&application)
    })
    .await
    .map_err(|error| error.to_string())?
}
