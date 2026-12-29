//! One upgrade: download, check, install, restart.

use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use super::download::{CheckedPackage, DownloadFolder, download};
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

pub async fn run(app: AppHandle, package: PackageFile, form: InstallForm) {
    if let Err(error) = try_run(&app, package, form).await {
        eprintln!("heem: the update was not installed: {error}");
        set(&app, Upgrade::Failed);
    }
}

async fn try_run(app: &AppHandle, package: PackageFile, form: InstallForm) -> Result<(), String> {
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
            set_while_downloading(app, downloading);
        }
    })
    .await?;

    let next = match form.kind {
        PackageKind::Deb => Upgrade::WaitingForPassword,
        PackageKind::AppImage => Upgrade::Installing,
    };
    // From here on it cannot be cancelled; cancelled just now, it stops.
    if !set_while_downloading(app, next) {
        return Ok(());
    }
    let installing = app.clone();
    let target = form.program.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        // Kept until the install is over.
        let _folder = folder;
        install(&installing, &checked, form.kind, &target)
    })
    .await
    .map_err(|error| error.to_string())??;

    match outcome {
        DebOutcome::Dismissed => set(app, Upgrade::None),
        DebOutcome::Installed => {
            set(app, Upgrade::Restarting);
            restart::restart(app, &form.program).map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

fn install(
    app: &AppHandle,
    package: &CheckedPackage,
    kind: PackageKind,
    program: &std::path::Path,
) -> Result<DebOutcome, String> {
    match kind {
        PackageKind::Deb => install_deb::install(package, || set(app, Upgrade::Installing)),
        PackageKind::AppImage => install_appimage::replace(&package.path, program)
            .map(|()| DebOutcome::Installed)
            .map_err(|error| format!("could not replace the AppImage: {error}")),
    }
}

fn set(app: &AppHandle, upgrade: Upgrade) {
    app.state::<AppUpdates>().lock().upgrade = upgrade;
    tell_pages(app);
}

/// Go on to `upgrade` unless the download was cancelled.
fn set_while_downloading(app: &AppHandle, upgrade: Upgrade) -> bool {
    {
        let updates = app.state::<AppUpdates>();
        let mut state = updates.lock();
        if !matches!(state.upgrade, Upgrade::Downloading { .. }) {
            return false;
        }
        state.upgrade = upgrade;
    }
    tell_pages(app);
    true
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
