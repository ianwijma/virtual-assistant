//! Where the installed programs and the hand-off files are in the data folder.
//!
//! ```text
//! versions/<version>/heem-server   one folder per installed version (and admin/, web-app/)
//! versions/current                 link to the folder that runs
//! versions/previous                link to the folder that ran before
//! update/pending                   "<new version>\n<old version>\n<database copy file name>\n<phase>", until the new version is ready
//!                                  (the copy name is empty until the supervisor has made the copy;
//!                                  the phase is `forward` or `rolling_back`)
//! update/ready                     the running version, written once the migrations ran
//! update/committed                 the version the supervisor committed, written when it is ready; the server waits for it before serving
//! update/rolled-back              the version that could not start, until the admins are told
//! update/not-installed             the version whose database could not be copied, until the admins are told
//! ```
//!
//! The server and the supervisor read and write these files, and nothing else
//! passes between them.

use std::path::{Path, PathBuf};

use heem_core::ports::PortError;

/// The name of the program file inside a version's folder.
pub const PROGRAM_NAME: &str = "heem-server";

pub fn versions_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("versions")
}

pub fn version_dir(data_dir: &Path, version: &str) -> PathBuf {
    versions_dir(data_dir).join(version)
}

/// The link to the version that runs.
pub fn current_link(data_dir: &Path) -> PathBuf {
    versions_dir(data_dir).join("current")
}

/// The link to the version that ran before.
pub fn previous_link(data_dir: &Path) -> PathBuf {
    versions_dir(data_dir).join("previous")
}

pub fn update_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("update")
}

pub fn pending_path(data_dir: &Path) -> PathBuf {
    update_dir(data_dir).join("pending")
}

pub fn ready_path(data_dir: &Path) -> PathBuf {
    update_dir(data_dir).join("ready")
}

pub fn committed_path(data_dir: &Path) -> PathBuf {
    update_dir(data_dir).join("committed")
}

pub fn rolled_back_path(data_dir: &Path) -> PathBuf {
    update_dir(data_dir).join("rolled-back")
}

pub fn not_installed_path(data_dir: &Path) -> PathBuf {
    update_dir(data_dir).join("not-installed")
}

/// The version a link in `versions` points to, as the folder's name.
pub fn link_version(link: &Path) -> Option<String> {
    let target = std::fs::read_link(link).ok()?;
    Some(target.file_name()?.to_str()?.to_owned())
}

/// Point a link at the folder of a version. The link is replaced in one step.
pub fn point_link(data_dir: &Path, link: &Path, version: &str) -> Result<(), PortError> {
    let versions = versions_dir(data_dir);
    let staging = versions.join(format!(".{version}.link"));
    let _ = std::fs::remove_file(&staging);
    std::os::unix::fs::symlink(version, &staging)
        .and_then(|()| std::fs::rename(&staging, link))
        .map_err(|e| PortError::other(format!("cannot point {}: {e}", link.display())))
}

/// Write a hand-off file in one step (a temporary file, then a rename), making
/// the `update` folder when needed.
pub fn write_hand_off(path: &Path, text: &str) -> Result<(), PortError> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|e| PortError::other(format!("cannot make {}: {e}", folder.display())))?;
    }
    let mut staging_name = path.file_name().unwrap_or_default().to_os_string();
    staging_name.push(".tmp");
    let staging = path.with_file_name(staging_name);
    std::fs::write(&staging, text)
        .and_then(|()| std::fs::rename(&staging, path))
        .map_err(|e| PortError::other(format!("cannot write {}: {e}", path.display())))
}

/// The update that is installed but not yet ready, in `update/pending`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingUpdate {
    /// The version to start.
    pub target: String,
    /// The version that ran when the update was accepted, to go back to.
    pub from: String,
    /// The database copy of `from`, once the supervisor has made it.
    pub copy_name: Option<String>,
    /// Forward, or going back to `from` (a rollback that may be finished again).
    pub phase: UpdatePhase,
}

/// How far the pending update is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdatePhase {
    #[default]
    Forward,
    RollingBack,
}

impl PendingUpdate {
    pub fn to_text(&self) -> String {
        let phase = match self.phase {
            UpdatePhase::Forward => "forward",
            UpdatePhase::RollingBack => "rolling_back",
        };
        format!(
            "{}\n{}\n{}\n{phase}\n",
            self.target,
            self.from,
            self.copy_name.as_deref().unwrap_or_default()
        )
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        let target = lines.next().filter(|line| !line.is_empty())?;
        let from = lines.next().filter(|line| !line.is_empty())?;
        let copy_name = lines
            .next()
            .filter(|line| !line.is_empty())
            .map(str::to_owned);
        let phase = match lines.next() {
            Some("rolling_back") => UpdatePhase::RollingBack,
            _ => UpdatePhase::Forward,
        };
        Some(Self {
            target: target.to_owned(),
            from: from.to_owned(),
            copy_name,
            phase,
        })
    }
}

/// At the start of the server: it is not ready yet, and nothing is committed.
pub fn clear_ready(data_dir: &Path) {
    let _ = std::fs::remove_file(ready_path(data_dir));
    let _ = std::fs::remove_file(committed_path(data_dir));
}

/// Once the migrations ran: say so to the supervisor.
pub fn write_ready(data_dir: &Path) {
    if let Err(error) = write_hand_off(&ready_path(data_dir), &super::running_version()) {
        tracing::warn!("cannot tell the supervisor the server is ready: {error}");
    }
}
