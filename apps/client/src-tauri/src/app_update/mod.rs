//! The app's own updates (`docs/design/technical/clients/desktop-updates.md`):
//! it looks on the project's GitHub releases at start and once an hour, and
//! installs a newer version when the person asks.

mod changes;
mod download;
mod github;
mod install_appimage;
mod install_deb;
mod install_form;
mod releases;
mod restart;
mod status;
mod upgrade;
mod version;

use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use heem_protocol::ids::Timestamp;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};

use self::install_form::InstallForm;
use self::releases::{GithubRelease, Offer};
use self::status::{AppUpdateStatus, OfferedUpdate, Upgrade};
use self::version::Version;
use crate::launcher::{LAUNCHER_WINDOW, show_launcher};
use crate::storage::DeviceStore;

const STATUS_EVENT: &str = "app-update-status";
/// The launcher's page hears that it is to show its update view.
const OPEN_SCREEN_EVENT: &str = "open-update-screen";
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);

#[derive(Default)]
pub struct AppUpdates {
    /// Empty while this app cannot update itself.
    form: OnceLock<InstallForm>,
    state: Mutex<State>,
    /// Held by the check that is running.
    check_turn: tokio::sync::Mutex<()>,
}

/// Only for this run: the app looks again when it starts.
#[derive(Default)]
struct State {
    releases: Vec<GithubRelease>,
    last_checked_at: Option<String>,
    checking: bool,
    check_failed: bool,
    upgrade: Upgrade,
    download: Option<JoinHandle<()>>,
}

impl AppUpdates {
    fn lock(&self) -> MutexGuard<'_, State> {
        crate::lock(&self.state)
    }
}

/// Start looking for versions. Call once, at the start of the app.
pub fn start(app: &AppHandle) {
    // What a run that was cut off left of a download.
    if let Ok(folder) = upgrade::downloads_folder(app) {
        let _ = std::fs::remove_dir_all(folder);
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let found = tauri::async_runtime::spawn_blocking(install_form::detect).await;
        let Ok(Some(form)) = found else {
            return;
        };
        let _ = app.state::<AppUpdates>().form.set(form);
        tell_pages(&app);
        loop {
            check(&app).await;
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

fn installed_version(app: &AppHandle) -> Option<Version> {
    Version::parse(&app.package_info().version.to_string())
}

/// How this app updates itself; `None` when it does not. A household computer
/// has no launcher, and a fake core no device store.
fn supported_form(app: &AppHandle) -> Option<InstallForm> {
    installed_version(app)?;
    let store = app.try_state::<Arc<DeviceStore>>()?;
    if crate::signed_in_as_household(&store) {
        return None;
    }
    app.state::<AppUpdates>().form.get().cloned()
}

/// The switch as the person left it. Never moved: on for a candidate.
fn candidates_allowed(app: &AppHandle) -> bool {
    app.try_state::<Arc<DeviceStore>>()
        .and_then(|store| store.release_candidate_choice().ok().flatten())
        .unwrap_or_else(|| installed_version(app).is_some_and(Version::is_candidate))
}

fn current_offer(app: &AppHandle, releases: &[GithubRelease]) -> Option<Offer> {
    let form = supported_form(app)?;
    releases::offer(
        releases,
        installed_version(app)?,
        form.kind,
        candidates_allowed(app),
    )
}

fn status(app: &AppHandle) -> AppUpdateStatus {
    let updates = app.state::<AppUpdates>();
    let supported = supported_form(app).is_some();
    let release_candidates_allowed = candidates_allowed(app);
    let state = updates.lock();
    let offered = current_offer(app, &state.releases).map(|offer| OfferedUpdate {
        version: offer.version.to_string(),
        package_bytes: offer.package.size_bytes,
        releases: offer.releases,
    });
    AppUpdateStatus {
        supported,
        installed_version: app.package_info().version.to_string(),
        release_candidates_allowed,
        last_checked_at: state.last_checked_at.clone(),
        checking: state.checking,
        check_failed: state.check_failed,
        offered,
        upgrade: state.upgrade,
    }
}

fn tell_pages(app: &AppHandle) {
    if let Err(error) = app.emit(STATUS_EVENT, status(app)) {
        eprintln!("heem: could not tell the pages about updates: {error}");
    }
}

/// Look for versions. A failure is quiet and keeps what was found before.
async fn check(app: &AppHandle) {
    if supported_form(app).is_none() {
        return;
    }
    let updates = app.state::<AppUpdates>();
    let Ok(_turn) = updates.check_turn.try_lock() else {
        // One is running: its answer is this one's too.
        drop(updates.check_turn.lock().await);
        return;
    };
    updates.lock().checking = true;
    tell_pages(app);
    let found = match github::client() {
        Ok(client) => github::list_releases(&client).await,
        Err(error) => Err(error),
    };
    {
        let mut state = updates.lock();
        state.checking = false;
        state.check_failed = found.is_err();
        match found {
            Ok(releases) => {
                state.releases = releases;
                state.last_checked_at =
                    Some(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true));
            }
            Err(error) => eprintln!("heem: could not look for a new version: {error}"),
        }
    }
    tell_pages(app);
}

#[tauri::command]
pub fn app_update_status(app: AppHandle) -> AppUpdateStatus {
    status(&app)
}

#[tauri::command]
pub async fn check_app_update(app: AppHandle) -> AppUpdateStatus {
    check(&app).await;
    status(&app)
}

#[tauri::command]
pub fn set_release_candidates_allowed(
    app: AppHandle,
    allowed: bool,
) -> Result<AppUpdateStatus, String> {
    let store = app
        .try_state::<Arc<DeviceStore>>()
        .ok_or("there is no device store")?;
    let now = Timestamp(chrono::Utc::now().timestamp_millis());
    store
        .choose_release_candidates(allowed, now)
        .map_err(|error| error.to_string())?;
    tell_pages(&app);
    Ok(status(&app))
}

#[tauri::command]
pub fn start_app_upgrade(app: AppHandle, version: String) -> Result<(), String> {
    let form = supported_form(&app).ok_or("this app does not update itself")?;
    let updates = app.state::<AppUpdates>();
    {
        let mut state = updates.lock();
        if !matches!(state.upgrade, Upgrade::None | Upgrade::Failed) {
            return Err("an upgrade is running".to_owned());
        }
        let offer = current_offer(&app, &state.releases)
            .filter(|offer| offer.version.to_string() == version)
            .ok_or("that version is not offered")?;
        state.upgrade = Upgrade::Downloading {
            received_bytes: 0,
            total_bytes: offer.package.size_bytes,
        };
        let running = upgrade::run(app.clone(), offer.package, form);
        state.download = Some(tauri::async_runtime::spawn(running));
    }
    tell_pages(&app);
    Ok(())
}

/// Stops a download. An install that began goes on.
#[tauri::command]
pub fn cancel_app_upgrade(app: AppHandle) {
    let updates = app.state::<AppUpdates>();
    {
        let mut state = updates.lock();
        if !matches!(state.upgrade, Upgrade::Downloading { .. }) {
            return;
        }
        state.upgrade = Upgrade::None;
        // Dropping the download removes its folder.
        if let Some(download) = state.download.take() {
            download.abort();
        }
    }
    tell_pages(&app);
}

/// "Upgrade" in the settings: the launcher, on its update screen.
#[tauri::command]
pub fn open_update_screen(app: AppHandle) -> Result<(), String> {
    if app.get_webview_window(LAUNCHER_WINDOW).is_none() {
        return Err("there is no launcher".to_owned());
    }
    show_launcher(&app, None);
    app.emit_to(LAUNCHER_WINDOW, OPEN_SCREEN_EVENT, ())
        .map_err(|error| error.to_string())
}
