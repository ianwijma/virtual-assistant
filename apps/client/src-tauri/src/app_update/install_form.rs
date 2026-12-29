//! How this app was installed: only an installed `.deb` and a started AppImage
//! can update themselves.

use std::path::{Path, PathBuf};

use super::releases::PackageKind;
use crate::child_environment::{self, own_mount};

#[derive(Clone, Debug)]
pub struct InstallForm {
    pub kind: PackageKind,
    /// What is started again after an update: the AppImage's file, or the
    /// program the `.deb` installed. Read at start, since a running program
    /// whose file was replaced no longer has its path.
    pub program: PathBuf,
}

/// The name of the package of the `.deb`.
const DEB_PACKAGE: &str = "heem";

/// `None` for a development build, another processor than the packages are
/// built for, and an app that came another way.
pub fn detect() -> Option<InstallForm> {
    if cfg!(debug_assertions) || tauri::is_dev() || !cfg!(target_arch = "x86_64") {
        return None;
    }
    let program = std::env::current_exe().ok()?;
    let app_image = std::env::var_os("APPIMAGE").zip(std::env::var_os("APPDIR"));
    // The app of an installed package can be started from inside another app's
    // AppImage, so the program has to be in the mount.
    if let Some((file, mount)) = app_image
        && own_mount(Path::new(&mount), &program).is_some()
    {
        let file = Path::new(&file).canonicalize().ok()?;
        return file.is_file().then_some(InstallForm {
            kind: PackageKind::AppImage,
            program: file,
        });
    }
    from_deb(&program).then_some(InstallForm {
        kind: PackageKind::Deb,
        program,
    })
}

fn from_deb(program: &Path) -> bool {
    let output = child_environment::command("/usr/bin/dpkg-query")
        .arg("--search")
        .arg(program)
        .output();
    output.is_ok_and(|output| {
        output.status.success()
            && String::from_utf8_lossy(&output.stdout).starts_with(&format!("{DEB_PACKAGE}:"))
    })
}
