//! Installs the GNOME Shell extension of the client (`apps/client/gnome-extension`).
//!
//! Two builds ship inside the client, since the extension format changed in
//! GNOME 45: `esm` for GNOME 45 and later, `legacy` for before. This unpacks
//! the fitting one into the person's extensions folder and enables it. GNOME
//! Shell loads an extension in the next session on Wayland, so the person must
//! log out once. See `docs/design/technical/clients/desktop.md`, "Linux desktops".
//! While enabled, the extension releases `org.freedesktop.Notifications` so the
//! client can own it (see `notifications`); that reading of decision 727 is still
//! to be confirmed by the owner.

use std::path::{Path, PathBuf};
use std::process::Command;

use include_dir::{Dir, include_dir};

/// Both builds of the extension, embedded at compile time.
static EXTENSION_FILES: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../gnome-extension");

/// The extension's UUID. It must match `uuid` in both `metadata.json` files.
pub const EXTENSION_UUID: &str = "shell@app.heem.client";

/// The first GNOME Shell version that loads extensions as ES modules.
const FIRST_ESM_SHELL_VERSION: u32 = 45;

/// Which build of the extension fits a GNOME Shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionBuild {
    /// GNOME 45 and later, in the folder `esm`.
    Esm,
    /// Before GNOME 45, in the folder `legacy`.
    Legacy,
}

impl ExtensionBuild {
    pub fn for_shell_version(shell_major_version: u32) -> Self {
        if shell_major_version >= FIRST_ESM_SHELL_VERSION {
            Self::Esm
        } else {
            Self::Legacy
        }
    }

    fn folder_name(self) -> &'static str {
        match self {
            Self::Esm => "esm",
            Self::Legacy => "legacy",
        }
    }
}

/// What `install_extension` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionInstall {
    pub build: ExtensionBuild,
    pub folder: PathBuf,
    /// Whether the extension is now in the list of enabled extensions.
    pub enabled: bool,
    /// GNOME Shell loads the extension at the next login, so the person must
    /// log out and in once. Always true for now: the extension is never loaded
    /// by the session that installed it.
    pub log_out_needed: bool,
}

/// Unpacks the fitting build into the person's extensions folder, enables it,
/// and reports that a log-out is needed. For the architect to call from the
/// settings or setup flow; it has no screen of its own.
pub fn install_extension() -> Result<ExtensionInstall, String> {
    let major = shell_major_version().ok_or("GNOME Shell was not found")?;
    let build = ExtensionBuild::for_shell_version(major);
    let folder = extensions_folder()?.join(EXTENSION_UUID);
    unpack_build(build, &folder)?;
    let enabled = enable_extension();
    Ok(ExtensionInstall {
        build,
        folder,
        enabled,
        log_out_needed: true,
    })
}

/// The major version of the installed GNOME Shell, from `gnome-shell --version`.
pub fn shell_major_version() -> Option<u32> {
    let output = Command::new("gnome-shell").arg("--version").output().ok()?;
    parse_shell_major_version(&String::from_utf8_lossy(&output.stdout))
}

/// Reads the major version out of `GNOME Shell 50.1` (or `GNOME Shell 42.9`).
fn parse_shell_major_version(version_output: &str) -> Option<u32> {
    let version = version_output.split_whitespace().last()?;
    version.split('.').next()?.parse().ok()
}

fn extensions_folder() -> Result<PathBuf, String> {
    let data_home = match std::env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
        Some(data_home) => PathBuf::from(data_home),
        None => {
            PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?).join(".local/share")
        }
    };
    Ok(data_home.join("gnome-shell/extensions"))
}

/// Writes the files of one build into `folder`, replacing what is there.
/// Both builds are flat folders, so no subfolders are made.
fn unpack_build(build: ExtensionBuild, folder: &Path) -> Result<(), String> {
    let build_files = EXTENSION_FILES
        .get_dir(build.folder_name())
        .ok_or("the extension build is missing from the client")?;
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|error| error.to_string())?;
    }
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    for file in build_files.files() {
        let name = file
            .path()
            .file_name()
            .ok_or("an extension file has no name")?;
        std::fs::write(folder.join(name), file.contents()).map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Adds the extension to the enabled list. GNOME Shell does not know a freshly
/// copied extension yet, so `gnome-extensions enable` often fails; the setting
/// is then written directly, and GNOME Shell reads it at the next login.
fn enable_extension() -> bool {
    let enabled_by_command = Command::new("gnome-extensions")
        .args(["enable", EXTENSION_UUID])
        .status()
        .is_ok_and(|status| status.success());
    enabled_by_command || enable_in_settings()
}

fn enable_in_settings() -> bool {
    let Ok(output) = Command::new("gsettings")
        .args(["get", "org.gnome.shell", "enabled-extensions"])
        .output()
    else {
        return false;
    };
    let current = String::from_utf8_lossy(&output.stdout);
    let Some(updated) = with_extension_enabled(current.trim()) else {
        return false;
    };
    Command::new("gsettings")
        .args(["set", "org.gnome.shell", "enabled-extensions", &updated])
        .status()
        .is_ok_and(|status| status.success())
}

/// Takes the text of the `enabled-extensions` setting, such as `['a@b']` or
/// `@as []`, and returns it with our UUID in the list. None when the text is
/// not a list.
fn with_extension_enabled(current: &str) -> Option<String> {
    let list = current.strip_prefix("@as ").unwrap_or(current);
    let inner = list.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.contains(&format!("'{EXTENSION_UUID}'")) {
        return Some(list.to_string());
    }
    if inner.is_empty() {
        Some(format!("['{EXTENSION_UUID}']"))
    } else {
        Some(format!("[{inner}, '{EXTENSION_UUID}']"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_build_follows_the_shell_version() {
        assert_eq!(
            ExtensionBuild::for_shell_version(42),
            ExtensionBuild::Legacy
        );
        assert_eq!(
            ExtensionBuild::for_shell_version(44),
            ExtensionBuild::Legacy
        );
        assert_eq!(ExtensionBuild::for_shell_version(45), ExtensionBuild::Esm);
        assert_eq!(ExtensionBuild::for_shell_version(50), ExtensionBuild::Esm);
    }

    #[test]
    fn the_shell_version_is_read_from_its_output() {
        assert_eq!(parse_shell_major_version("GNOME Shell 50.1\n"), Some(50));
        assert_eq!(parse_shell_major_version("GNOME Shell 42.9\n"), Some(42));
        assert_eq!(parse_shell_major_version(""), None);
    }

    #[test]
    fn the_extension_is_added_to_the_enabled_list_once() {
        assert_eq!(
            with_extension_enabled("@as []").as_deref(),
            Some("['shell@app.heem.client']")
        );
        assert_eq!(
            with_extension_enabled("['a@b']").as_deref(),
            Some("['a@b', 'shell@app.heem.client']")
        );
        assert_eq!(
            with_extension_enabled("['shell@app.heem.client']").as_deref(),
            Some("['shell@app.heem.client']")
        );
        assert_eq!(with_extension_enabled("nonsense"), None);
    }

    #[test]
    fn both_builds_unpack_with_the_uuid_of_the_constant() {
        for build in [ExtensionBuild::Esm, ExtensionBuild::Legacy] {
            let folder = tempfile::tempdir().unwrap();
            unpack_build(build, folder.path()).unwrap();
            let metadata = std::fs::read_to_string(folder.path().join("metadata.json")).unwrap();
            assert!(metadata.contains(&format!("\"uuid\": \"{EXTENSION_UUID}\"")));
            assert!(folder.path().join("extension.js").is_file());
        }
    }
}
