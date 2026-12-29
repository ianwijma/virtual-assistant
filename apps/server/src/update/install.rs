//! Installing a verified release as a program: unpack it next to the others,
//! write the pending update and ask the server to stop. The supervisor then
//! copies the database and switches the `current` link, once the server has
//! stopped, so no write lands after the copy.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flate2::read::GzDecoder;
use heem_core::ports::PortError;
use tokio::sync::Notify;

use super::layout::{
    PROGRAM_NAME, PendingUpdate, UpdatePhase, current_link, link_version, pending_path, point_link,
    version_dir, versions_dir, write_hand_off,
};
use super::running_version;
use super::service::Installer;
use crate::bootstrap::{INSTALLED_ADMIN_DIR_NAME, INSTALLED_WEB_APP_DIR_NAME};

/// Installs a release into the `versions` folder of the data folder.
pub struct ProgramInstaller {
    data_dir: PathBuf,
    /// Told when the server must stop, so the supervisor starts the new version.
    stop_requested: Arc<Notify>,
    /// The admin panel folder the running server serves, kept with the program.
    admin_dir: Option<PathBuf>,
    /// The web app folder the running server serves, kept with the program.
    web_app_dir: Option<PathBuf>,
}

impl ProgramInstaller {
    pub fn new(
        data_dir: PathBuf,
        stop_requested: Arc<Notify>,
        admin_dir: Option<PathBuf>,
        web_app_dir: Option<PathBuf>,
    ) -> Self {
        Self {
            data_dir,
            stop_requested,
            admin_dir,
            web_app_dir,
        }
    }

    fn install(&self, version: &str, archive_bytes: &[u8]) -> Result<(), PortError> {
        let data_dir = &self.data_dir;
        let running = running_version();
        self.keep_running_program(&running)?;
        unpack(data_dir, version, archive_bytes)?;
        let pending = PendingUpdate {
            target: version.to_owned(),
            from: running,
            copy_name: None,
            phase: UpdatePhase::Forward,
        };
        write_hand_off(&pending_path(data_dir), &pending.to_text())
    }

    /// The first install: there is no `current` yet, so the program that runs
    /// now is kept as a version of its own, to go back to.
    fn keep_running_program(&self, running: &str) -> Result<(), PortError> {
        let data_dir = &self.data_dir;
        if link_version(&current_link(data_dir)).is_some() {
            return Ok(());
        }
        let folder = version_dir(data_dir, running);
        std::fs::create_dir_all(&folder)
            .map_err(|e| PortError::other(format!("cannot make {}: {e}", folder.display())))?;
        let kept = folder.join(PROGRAM_NAME);
        let own = std::env::current_exe()
            .map_err(|e| PortError::other(format!("cannot find the running program: {e}")))?;
        let _ = std::fs::remove_file(&kept);
        // A hard link costs nothing; a copy is the way when the folders are on
        // different disks.
        if std::fs::hard_link(&own, &kept).is_err() {
            std::fs::copy(&own, &kept)
                .map_err(|e| PortError::other(format!("cannot keep the running program: {e}")))?;
        }
        // The rest of the package, so a rollback gets all of it back.
        for (name, served) in [
            (INSTALLED_ADMIN_DIR_NAME, &self.admin_dir),
            (INSTALLED_WEB_APP_DIR_NAME, &self.web_app_dir),
        ] {
            if let Some(served) = served.as_deref().filter(|dir| dir.is_dir()) {
                let kept_dir = folder.join(name);
                let _ = std::fs::remove_dir_all(&kept_dir);
                link_or_copy_dir(served, &kept_dir)
                    .map_err(|e| PortError::other(format!("cannot keep the {name} folder: {e}")))?;
            }
        }
        if let Some(license) = own.parent().map(|dir| dir.join("LICENSE"))
            && license.is_file()
        {
            let kept_license = folder.join("LICENSE");
            let _ = std::fs::remove_file(&kept_license);
            if std::fs::hard_link(&license, &kept_license).is_err() {
                std::fs::copy(&license, &kept_license)
                    .map_err(|e| PortError::other(format!("cannot keep the licence: {e}")))?;
            }
        }
        point_link(data_dir, &current_link(data_dir), running)
    }
}

/// Copy a folder with everything in it: a hard link per file, a copy when the
/// link cannot be made.
fn link_or_copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            link_or_copy_dir(&entry.path(), &target)?;
        } else if std::fs::hard_link(entry.path(), &target).is_err() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Unpack the archive into `versions/<version>/`, replacing what was there.
fn unpack(data_dir: &Path, version: &str, archive_bytes: &[u8]) -> Result<(), PortError> {
    let folder = version_dir(data_dir, version);
    let staging = versions_dir(data_dir).join(format!(".{version}.unpacking"));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)
        .map_err(|e| PortError::other(format!("cannot make {}: {e}", staging.display())))?;
    tar::Archive::new(GzDecoder::new(archive_bytes))
        .unpack(&staging)
        .map_err(|e| PortError::other(format!("cannot unpack the release: {e}")))?;
    let program = staging.join(PROGRAM_NAME);
    if !program.is_file() {
        return Err(PortError::other(format!(
            "the release has no {PROGRAM_NAME}"
        )));
    }
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| PortError::other(format!("cannot make the program runnable: {e}")))?;
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::rename(&staging, &folder)
        .map_err(|e| PortError::other(format!("cannot place {}: {e}", folder.display())))
}

#[async_trait::async_trait]
impl Installer for ProgramInstaller {
    async fn apply(&self, version: &str, archive_bytes: Vec<u8>) -> Result<(), PortError> {
        let installer = ProgramInstaller::new(
            self.data_dir.clone(),
            self.stop_requested.clone(),
            self.admin_dir.clone(),
            self.web_app_dir.clone(),
        );
        let version = version.to_owned();
        tokio::task::spawn_blocking(move || installer.install(&version, &archive_bytes))
            .await
            .map_err(|e| PortError::other(format!("the install stopped: {e}")))??;
        // The supervisor starts the new program once this one has stopped.
        self.stop_requested.notify_one();
        Ok(())
    }
}
