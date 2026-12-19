//! Installing a verified release as a program: unpack it next to the others,
//! copy the database, switch the `current` link and ask the server to stop so
//! the supervisor starts the new program.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use flate2::read::GzDecoder;
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use tokio::sync::Notify;

use super::copies::make_copy;
use super::layout::{
    PROGRAM_NAME, current_link, link_version, pending_path, point_link, previous_link, version_dir,
    versions_dir, write_hand_off,
};
use super::running_version;
use super::service::Installer;
use crate::db::Database;

/// Installs a release into the `versions` folder of the data folder.
pub struct ProgramInstaller {
    database: Database,
    data_dir: PathBuf,
    clock: Arc<dyn Clock>,
    /// Told when the server must stop, so the supervisor starts the new version.
    stop_requested: Arc<Notify>,
}

impl ProgramInstaller {
    pub fn new(
        database: Database,
        data_dir: PathBuf,
        clock: Arc<dyn Clock>,
        stop_requested: Arc<Notify>,
    ) -> Self {
        Self {
            database,
            data_dir,
            clock,
            stop_requested,
        }
    }

    fn install(&self, version: &str, archive_bytes: &[u8]) -> Result<(), PortError> {
        let data_dir = &self.data_dir;
        let running = running_version();
        self.keep_running_program(&running)?;
        unpack(data_dir, version, archive_bytes)?;
        // The copy holds the database of the version that runs now, which is
        // what a rollback needs.
        let copy = make_copy(&self.database, data_dir, &running, self.clock.now())?;
        let copy_name = copy
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| PortError::other("the copy's name is not text"))?;
        if let Some(before) = link_version(&current_link(data_dir)) {
            point_link(data_dir, &previous_link(data_dir), &before)?;
        }
        point_link(data_dir, &current_link(data_dir), version)?;
        write_hand_off(
            &pending_path(data_dir),
            &format!("{version}\n{copy_name}\n"),
        )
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
        point_link(data_dir, &current_link(data_dir), running)
    }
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
            self.database.clone(),
            self.data_dir.clone(),
            self.clock.clone(),
            self.stop_requested.clone(),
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
