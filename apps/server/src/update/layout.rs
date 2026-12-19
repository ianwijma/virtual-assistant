//! Where the installed programs and the hand-off files are in the data folder.
//!
//! ```text
//! versions/<version>/heem-server   one folder per installed version (and admin/)
//! versions/current                 link to the folder that runs
//! versions/previous                link to the folder that ran before
//! update/pending                   "<new version>\n<database copy file name>", until the new version is ready
//! update/ready                     the running version, written once the listeners are up
//! update/rolled-back               the version that could not start, until the admins are told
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

pub fn rolled_back_path(data_dir: &Path) -> PathBuf {
    update_dir(data_dir).join("rolled-back")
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

/// Write a hand-off file, making the `update` folder when needed.
pub fn write_hand_off(path: &Path, text: &str) -> Result<(), PortError> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|e| PortError::other(format!("cannot make {}: {e}", folder.display())))?;
    }
    std::fs::write(path, text)
        .map_err(|e| PortError::other(format!("cannot write {}: {e}", path.display())))
}

/// At the start of the server: it is not ready yet.
pub fn clear_ready(data_dir: &Path) {
    let _ = std::fs::remove_file(ready_path(data_dir));
}

/// Once the migrations ran and the listeners are up: say so to the supervisor.
pub fn write_ready(data_dir: &Path) {
    if let Err(error) = write_hand_off(&ready_path(data_dir), &super::running_version()) {
        tracing::warn!("cannot tell the supervisor the server is ready: {error}");
    }
}
