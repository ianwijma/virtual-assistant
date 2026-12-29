//! One upgrade: download, check, install, restart.

use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::download::{DownloadFolder, download};
use super::install_deb::DebOutcome;
use super::install_form::InstallForm;
use super::releases::{PackageFile, PackageKind};
use super::status::Upgrade;
use super::{AppUpdates, github, install_appimage, install_deb, restart, tell_pages};

/// How often the pages hear how far a download is, at most.
const PROGRESS_EVERY: Duration = Duration::from_millis(200);

/// The folder under the app's cache that downloads go into.
pub fn downloads_folder(app: &AppHandle) -> tauri::Result<std::path::PathBuf> {
    Ok(app.path().app_cache_dir()?.join("updates"))
}

/// Run the attempt with this number: once it is cancelled it changes nothing.
pub async fn run(
    app: AppHandle,
    attempt: u64,
    version: String,
    package: PackageFile,
    form: InstallForm,
) {
    if let Err(error) = try_run(&app, attempt, version, package, form).await {
        eprintln!("heem: the update was not installed: {error}");
        set(&app, attempt, Upgrade::Failed);
    }
}

async fn try_run(
    app: &AppHandle,
    attempt: u64,
    version: String,
    package: PackageFile,
    form: InstallForm,
) -> Result<(), String> {
    let parent = downloads_folder(app).map_err(|error| error.to_string())?;
    let folder = DownloadFolder::create(&parent).map_err(|error| error.to_string())?;
    let client = github::client()?;
    let total_bytes = package.size_bytes;
    let mut told_at: Option<Instant> = None;
    let checked = download(&client, &package, folder.path(), |received_bytes| {
        let due = told_at.is_none_or(|at| at.elapsed() >= PROGRESS_EVERY);
        if due || received_bytes == total_bytes {
            told_at = Some(Instant::now());
            let downloading = Upgrade::Downloading {
                received_bytes,
                total_bytes,
            };
            leave_download(app, attempt, downloading);
        }
    })
    .await?;

    let next = match form.kind {
        PackageKind::Deb => Upgrade::WaitingForPassword,
        PackageKind::AppImage => Upgrade::Installing,
    };
    // From here on it cannot be cancelled; cancelled just now, it stops.
    if !leave_download(app, attempt, next) {
        return Ok(());
    }
    let installing = app.clone();
    let target = form.program.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        // Kept until the install is over.
        let _folder = folder;
        match form.kind {
            PackageKind::Deb => install_deb::install(&version, &checked, || {
                set(&installing, attempt, Upgrade::Installing);
            }),
            PackageKind::AppImage => {
                install_appimage::replace(&checked.path, &target, &checked.sha256)
                    .map(|()| DebOutcome::Installed)
                    .map_err(|error| format!("could not replace the AppImage: {error}"))
            }
        }
    })
    .await
    .map_err(|error| error.to_string())??;

    match outcome {
        DebOutcome::Dismissed => set(app, attempt, Upgrade::None),
        DebOutcome::Installed => {
            set(app, attempt, Upgrade::Restarting);
            restart::restart(app, &form.program).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn set(app: &AppHandle, attempt: u64, upgrade: Upgrade) {
    let changed = app.state::<AppUpdates>().lock().advance(attempt, upgrade);
    if changed {
        tell_pages(app);
    }
}

/// Progress, or the step to the install, unless the download was cancelled.
fn leave_download(app: &AppHandle, attempt: u64, next: Upgrade) -> bool {
    let changed = app
        .state::<AppUpdates>()
        .lock()
        .leave_download(attempt, next);
    if changed {
        tell_pages(app);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_update::releases::offer;
    use crate::app_update::version::Version;

    /// From the real list to a checked package. By hand:
    /// `cargo nextest run --run-ignored only a_real_release`
    #[test]
    #[ignore = "asks GitHub and downloads a package"]
    fn a_real_release_is_found_downloaded_and_genuine() {
        tauri::async_runtime::block_on(async {
            let client = github::client().unwrap();
            let releases = github::list_releases(&client).await.unwrap();
            let installed = Version::parse("0.0.1-rc.5").unwrap();
            let offer = offer(&releases, installed, PackageKind::Deb, true).unwrap();
            assert!(offer.version > installed);
            for release in &offer.releases {
                println!("{} {}", release.version, release.published_at);
                for change in &release.changes {
                    println!("  - {change}");
                }
            }
            let parent = tempfile::tempdir().unwrap();
            let folder = DownloadFolder::create(parent.path()).unwrap();
            let mut most_received = 0;
            let checked = download(&client, &offer.package, folder.path(), |received| {
                most_received = received;
            })
            .await
            .unwrap();
            assert_eq!(most_received, offer.package.size_bytes);
            assert!(checked.path.is_file());
        });
    }
}
