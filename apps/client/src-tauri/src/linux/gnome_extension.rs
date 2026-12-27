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
use std::sync::Once;

use include_dir::{Dir, include_dir};

use super::gnome_windows;
use crate::child_environment::command;

/// Both builds of the extension, embedded at compile time.
static EXTENSION_FILES: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/../gnome-extension");

/// The extension's UUID. It must match `uuid` in both `metadata.json` files.
pub const EXTENSION_UUID: &str = "shell@app.heem.client";

/// The file of a build that names its version.
const METADATA: &str = "metadata.json";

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
    if !enabled {
        // A copy that could not be enabled is not a finished install: remove
        // it so the next start tries again.
        let _ = std::fs::remove_dir_all(&folder);
    }
    Ok(ExtensionInstall {
        build,
        folder,
        enabled,
        log_out_needed: true,
    })
}

/// On GNOME, installs and enables the extension when it is missing or older
/// than the one built into this client. For a desktop that is known to be a
/// person's: at the start, or when the set-up ends. Only the first call of a
/// run does something.
pub fn install_for_person() {
    static ASKED: Once = Once::new();
    ASKED.call_once(|| in_background(install_if_outdated));
}

/// On GNOME, disables and removes the extension: a household computer does not
/// take the notifications over, so GNOME has to keep them.
pub fn remove_for_household() {
    in_background(remove_extension);
}

/// Runs on its own thread, logs the one line of the result, and never fails the
/// app. Does nothing outside GNOME.
fn in_background(work: fn() -> String) {
    if !is_gnome_session() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("gnome-extension".into())
        .spawn(move || eprintln!("heem: {}", work()));
    if let Err(error) = spawned {
        eprintln!("heem: the GNOME extension check could not start: {error}");
    }
}

/// Takes only our own extension out of the enabled list and the person's
/// extensions folder. Gives the one log line.
fn remove_extension() -> String {
    let folder = match extensions_folder() {
        Ok(folder) => folder.join(EXTENSION_UUID),
        Err(error) => return format!("GNOME extension: could not remove it: {error}"),
    };
    let listed = shell_list(ENABLED).is_some_and(|list| is_listed(&list));
    if !folder.exists() && !listed {
        return "GNOME extension: not installed, as a household computer needs none".into();
    }
    // A running shell lets go of it at once. It may not know the extension yet;
    // the setting is then written directly.
    let _ = command("gnome-extensions")
        .args(["disable", EXTENSION_UUID])
        .status();
    if !take_out_of(ENABLED) {
        eprintln!("heem: GNOME extension: could not take it out of the enabled list");
    }
    match std::fs::remove_dir_all(&folder) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            format!("GNOME extension: could not remove it: {error}")
        }
        _ => "GNOME extension: removed, as a household computer needs none".into(),
    }
}

/// Whether the person has to sign out of the computer and in again before the
/// cards show at the top right: on GNOME with Wayland, when an extension that
/// can place them is installed and enabled, and GNOME still runs an older one
/// or none. On X11 the app places them itself. It asks programs, so not on the
/// main thread.
pub fn sign_in_needed() -> bool {
    let is_wayland = std::env::var("XDG_SESSION_TYPE").is_ok_and(|kind| kind == "wayland");
    if !is_gnome_session() || !is_wayland || gnome_windows::keeps_windows() {
        return false;
    }
    let installed = extensions_folder()
        .ok()
        .and_then(|folder| installed_metadata(&folder.join(EXTENSION_UUID)));
    let is_in = |setting| shell_list(setting).is_some_and(|list| is_listed(&list));
    installed.is_some_and(|installed| installed.version >= gnome_windows::KEEPS_WINDOWS_SINCE)
        && is_in(ENABLED)
        && !is_in(DISABLED)
}

fn is_gnome_session() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktops| {
        desktops
            .split(':')
            .any(|name| name.eq_ignore_ascii_case("GNOME"))
    })
}

/// The one log line of `install_for_person`.
fn install_if_outdated() -> String {
    let Some(major) = shell_major_version() else {
        return "GNOME extension: GNOME Shell was not found, nothing installed".into();
    };
    let build = ExtensionBuild::for_shell_version(major);
    let embedded = embedded_version(build);
    let installed_folder = extensions_folder()
        .ok()
        .map(|folder| folder.join(EXTENSION_UUID));
    let installed = installed_folder.as_deref().and_then(installed_metadata);
    // A newer one, of a later client, is left alone, whatever it holds.
    let is_broken = installed
        .as_ref()
        .is_some_and(|installed| installed.version == embedded)
        && !installed_folder
            .as_deref()
            .is_some_and(|folder| is_whole(build, folder));
    if !is_broken && !needs_install(installed, build, embedded) {
        return format!("GNOME extension: version {embedded} is already installed");
    }
    match install_extension() {
        Ok(install) if install.enabled => format!(
            "GNOME extension: installed version {embedded} and enabled it, log out and in once to load it ({})",
            install.folder.display()
        ),
        Ok(install) => format!(
            "GNOME extension: could not enable it, removed the copy to try again at the next start ({})",
            install.folder.display()
        ),
        Err(error) => format!("GNOME extension: install failed: {error}"),
    }
}

/// What `metadata.json` of an installed extension says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct InstalledExtension {
    version: u32,
    /// The `heem-build` field: the folder name of the build that was unpacked.
    build_folder: Option<String>,
}

/// Whether the installed extension (None when missing or unreadable) is
/// older than the embedded one, or is the other build than the one that fits
/// the running shell (after a GNOME upgrade across 45).
fn needs_install(
    installed: Option<InstalledExtension>,
    build: ExtensionBuild,
    embedded: u32,
) -> bool {
    installed.is_none_or(|installed| {
        installed.version < embedded
            || installed.build_folder.as_deref() != Some(build.folder_name())
    })
}

/// The `version` of the build inside this client; 0 when it has none.
fn embedded_version(build: ExtensionBuild) -> u32 {
    EXTENSION_FILES
        .get_file(format!("{}/metadata.json", build.folder_name()))
        .and_then(|file| file.contents_utf8())
        .and_then(parse_installed_metadata)
        .map_or(0, |metadata| metadata.version)
}

/// The `metadata.json` of an installed extension folder.
fn installed_metadata(folder: &Path) -> Option<InstalledExtension> {
    parse_installed_metadata(&std::fs::read_to_string(folder.join(METADATA)).ok()?)
}

fn parse_installed_metadata(metadata: &str) -> Option<InstalledExtension> {
    let value: serde_json::Value = serde_json::from_str(metadata).ok()?;
    Some(InstalledExtension {
        version: u32::try_from(value.get("version")?.as_u64()?).ok()?,
        build_folder: value
            .get("heem-build")
            .and_then(|build| build.as_str())
            .map(str::to_string),
    })
}

/// The major version of the installed GNOME Shell, from `gnome-shell --version`.
pub fn shell_major_version() -> Option<u32> {
    let output = command("gnome-shell").arg("--version").output().ok()?;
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
    // The one that names the version goes last: without it the next start
    // unpacks everything again.
    let (metadata, others): (Vec<_>, Vec<_>) = build_files
        .files()
        .partition(|file| file.path().ends_with(METADATA));
    for file in others.into_iter().chain(metadata) {
        let name = file
            .path()
            .file_name()
            .ok_or("an extension file has no name")?;
        std::fs::write(folder.join(name), file.contents()).map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Whether every file of the build is in `folder`, as this client has it.
fn is_whole(build: ExtensionBuild, folder: &Path) -> bool {
    EXTENSION_FILES
        .get_dir(build.folder_name())
        .is_some_and(|files| {
            files.files().all(|file| {
                file.path().file_name().is_some_and(|name| {
                    std::fs::read(folder.join(name))
                        .is_ok_and(|contents| contents == file.contents())
                })
            })
        })
}

/// Adds the extension to the enabled list. GNOME Shell does not know a freshly
/// copied extension yet, so `gnome-extensions enable` often fails; the setting
/// is then written directly, and GNOME Shell reads it at the next login.
fn enable_extension() -> bool {
    let enabled_by_command = command("gnome-extensions")
        .args(["enable", EXTENSION_UUID])
        .status()
        .is_ok_and(|status| status.success());
    enabled_by_command || enable_in_settings()
}

/// The disabled list wins over the enabled one, and `gnome-extensions disable`
/// puts the extension there, so it is taken out too.
fn enable_in_settings() -> bool {
    let enabled = shell_list(ENABLED)
        .and_then(|list| with_extension_enabled(&list))
        .is_some_and(|list| set_shell_list(ENABLED, &list));
    enabled && take_out_of(DISABLED)
}

/// The settings of GNOME Shell with the extensions that are on, and those that
/// are off whatever the first says. An older GNOME may lack the second.
const ENABLED: &str = "enabled-extensions";
const DISABLED: &str = "disabled-extensions";

/// The text of one of the two settings. None when there is no such setting.
fn shell_list(setting: &str) -> Option<String> {
    let output = command("gsettings")
        .args(["get", "org.gnome.shell", setting])
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn set_shell_list(setting: &str, list: &str) -> bool {
    command("gsettings")
        .args(["set", "org.gnome.shell", setting, list])
        .status()
        .is_ok_and(|status| status.success())
}

/// Takes our UUID out of one of the two settings, which is only written when it
/// is in there. False when that failed.
fn take_out_of(setting: &str) -> bool {
    match shell_list(setting) {
        Some(list) if is_listed(&list) => {
            without_extension(&list).is_some_and(|list| set_shell_list(setting, &list))
        }
        _ => true,
    }
}

fn is_listed(list: &str) -> bool {
    list.contains(&format!("'{EXTENSION_UUID}'"))
}

/// The text of such a list without our UUID, the others as they were. None when
/// the text is not a list.
fn without_extension(current: &str) -> Option<String> {
    let list = current.strip_prefix("@as ").unwrap_or(current);
    let inner = list.strip_prefix('[')?.strip_suffix(']')?;
    let ours = format!("'{EXTENSION_UUID}'");
    let others: Vec<&str> = inner
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty() && *name != ours)
        .collect();
    Some(if others.is_empty() {
        "@as []".to_owned()
    } else {
        format!("[{}]", others.join(", "))
    })
}

/// Takes the text of the `enabled-extensions` setting, such as `['a@b']` or
/// `@as []`, and returns it with our UUID in the list. None when the text is
/// not a list.
fn with_extension_enabled(current: &str) -> Option<String> {
    let list = current.strip_prefix("@as ").unwrap_or(current);
    let inner = list.strip_prefix('[')?.strip_suffix(']')?.trim();
    if is_listed(inner) {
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
    fn only_a_missing_older_or_wrong_build_extension_is_installed() {
        let installed = |version, build: &str| {
            Some(InstalledExtension {
                version,
                build_folder: Some(build.to_string()),
            })
        };
        let esm = ExtensionBuild::Esm;
        assert!(needs_install(None, esm, 1));
        assert!(needs_install(installed(1, "esm"), esm, 2));
        assert!(!needs_install(installed(2, "esm"), esm, 2));
        assert!(!needs_install(installed(3, "esm"), esm, 2));
        // Upgraded across GNOME 45: same version, other build.
        assert!(needs_install(installed(2, "legacy"), esm, 2));
        assert!(needs_install(
            Some(InstalledExtension {
                version: 2,
                build_folder: None
            }),
            esm,
            2
        ));
        assert_eq!(
            parse_installed_metadata(r#"{"version": 4, "heem-build": "esm"}"#),
            installed(4, "esm")
        );
        assert_eq!(parse_installed_metadata(r#"{"name": "x"}"#), None);
        assert!(embedded_version(ExtensionBuild::Esm) >= 1);
        assert!(embedded_version(ExtensionBuild::Legacy) >= 1);
    }

    /// Writes into XDG_DATA_HOME and the gsettings of the session it runs in:
    /// run it only with both pointed at a throwaway folder (see the report of
    /// `scripts/linux-glue/gnome-extension-proof.sh`).
    #[test]
    #[ignore = "writes to XDG_DATA_HOME and gsettings: run in an isolated session"]
    fn the_install_at_start_installs_then_leaves_it_alone() {
        let first = install_if_outdated();
        println!("{first}");
        assert!(first.contains("installed version"), "{first}");
        let second = install_if_outdated();
        println!("{second}");
        assert!(second.contains("already installed"), "{second}");

        // Personal, household, personal: it is on again.
        let removed = remove_extension();
        assert!(removed.contains("removed"), "{removed}");
        let third = install_if_outdated();
        assert!(third.contains("installed version"), "{third}");
        let on = |setting| shell_list(setting).is_some_and(|list| is_listed(&list));
        assert!(on(ENABLED) && !on(DISABLED));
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
    fn only_our_extension_is_taken_out_of_a_list() {
        for (before, after) in [
            ("['a@b', 'shell@app.heem.client', 'c@d']", "['a@b', 'c@d']"),
            ("['shell@app.heem.client']", "@as []"),
            ("['a@b']", "['a@b']"),
            ("@as []", "@as []"),
        ] {
            assert_eq!(without_extension(before).as_deref(), Some(after));
        }
        assert_eq!(without_extension("nonsense"), None);
    }

    #[test]
    fn both_builds_unpack_with_the_uuid_of_the_constant() {
        for build in [ExtensionBuild::Esm, ExtensionBuild::Legacy] {
            let folder = tempfile::tempdir().unwrap();
            unpack_build(build, folder.path()).unwrap();
            let metadata = std::fs::read_to_string(folder.path().join("metadata.json")).unwrap();
            assert!(metadata.contains(&format!("\"uuid\": \"{EXTENSION_UUID}\"")));
            assert!(is_whole(build, folder.path()));
            // An upgrade that broke off, or a damaged file.
            std::fs::write(folder.path().join("windows.js"), "").unwrap();
            assert!(!is_whole(build, folder.path()));
            std::fs::remove_file(folder.path().join("windows.js")).unwrap();
            assert!(!is_whole(build, folder.path()));
        }
    }
}
