//! The desktop file of the app (Linux). The GlobalShortcuts portal knows the
//! app by it, a Wayland desktop finds the icon of its windows by it, and the
//! person can bind a command in the desktop's own settings to it. A package may
//! install one for every user; then the app writes none. A file the person
//! changed is never overwritten.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::child_environment::own_mount;

/// The name of the desktop file: the app's identifier from `tauri.conf.json`.
pub(crate) const FILE_NAME: &str = "app.heem.client.desktop";

/// The app's own file, before and after the program.
const BEFORE_EXEC: &str = "[Desktop Entry]\nType=Application\nName=Heem\nExec=";
const AFTER_EXEC: &str = "\nIcon=app.heem.client\nTerminal=false\nNoDisplay=true\n";

/// The icon that file names, and where it goes in the person's data folder. An
/// AppImage installs none.
#[cfg(any(test, target_os = "linux"))]
const ICON_FILE: &str = "icons/hicolor/256x256/apps/app.heem.client.png";
#[cfg(target_os = "linux")]
const ICON_PNG: &[u8] = include_bytes!("../../icons/256x256.png");

/// Write the icon into `data_home`, over an older one.
#[cfg(any(test, target_os = "linux"))]
fn write_icon(data_home: &Path, png: &[u8]) -> std::io::Result<()> {
    let path = data_home.join(ICON_FILE);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, png)
}

/// The program the desktop file starts. An AppImage runs from a temporary
/// mount, so it is the AppImage file itself (`$APPIMAGE`), but only when the
/// running program is in that mount (`$APPDIR`): a build started from another
/// app's AppImage inherits both.
fn program(appimage: Option<OsString>, appdir: Option<OsString>, current_exe: PathBuf) -> PathBuf {
    let ours = appdir.is_some_and(|appdir| own_mount(Path::new(&appdir), &current_exe).is_some());
    match appimage.filter(|value| ours && !value.is_empty()) {
        Some(appimage) => PathBuf::from(appimage),
        None => current_exe,
    }
}

/// The program a desktop file of this process starts.
#[cfg(target_os = "linux")]
pub(crate) fn own_program() -> std::io::Result<PathBuf> {
    Ok(program(
        std::env::var_os("APPIMAGE"),
        std::env::var_os("APPDIR"),
        std::env::current_exe()?,
    ))
}

/// Write the desktop file into `applications_dir` when it is missing, or when
/// it is the app's own and its program is gone. When one of `system_data_dirs`
/// holds the file, nothing is written and such a left-over file is removed.
/// Returns whether it was written.
pub fn write_when_needed(
    applications_dir: &Path,
    system_data_dirs: &[PathBuf],
    exe: &Path,
) -> std::io::Result<bool> {
    let path = applications_dir.join(FILE_NAME);
    let present = path.exists();
    let stale = present && is_stale(&std::fs::read_to_string(&path)?);
    if system_data_dirs
        .iter()
        .any(|dir| dir.join("applications").join(FILE_NAME).exists())
    {
        // It would stand in front of the packaged one.
        if stale {
            std::fs::remove_file(path)?;
        }
        return Ok(false);
    }
    if present && !stale {
        return Ok(false);
    }
    std::fs::create_dir_all(applications_dir)?;
    let content = format!("{BEFORE_EXEC}{}{AFTER_EXEC}", quoted_exec(exe));
    std::fs::write(path, content)?;
    Ok(true)
}

/// Whether `content` is exactly as the app writes it, for a program that no
/// longer exists.
fn is_stale(content: &str) -> bool {
    content
        .strip_prefix(BEFORE_EXEC)
        .and_then(|rest| rest.strip_suffix(AFTER_EXEC))
        .and_then(unquoted_exec)
        .is_some_and(|exe| matches!(exe.try_exists(), Ok(false)))
}

/// The executable of an `Exec=` value that [`quoted_exec`] made. `None` for
/// any other value.
fn unquoted_exec(value: &str) -> Option<PathBuf> {
    let inner = value.strip_prefix('"')?.strip_suffix('"')?;
    let mut chars = inner.chars();
    let mut exe = String::new();
    while let Some(c) = chars.next() {
        match c {
            // Two backslashes stand before an escaped character; an escaped
            // backslash is two more.
            '\\' => {
                chars.next()?;
                let escaped = chars.next()?;
                if escaped == '\\' {
                    chars.next()?;
                }
                exe.push(escaped);
            }
            '%' => {
                chars.next()?;
                exe.push('%');
            }
            _ => exe.push(c),
        }
    }
    let exe = PathBuf::from(exe);
    (quoted_exec(&exe) == value).then_some(exe)
}

/// The executable as one argument of `Exec=`: in double quotes, with `"`, `` ` ``,
/// `$` and `\` escaped by a backslash, and `%` doubled. The value is also a
/// string of the file, where every backslash is written twice.
pub(crate) fn quoted_exec(exe: &Path) -> String {
    let mut quoted = String::from("\"");
    for c in exe.display().to_string().chars() {
        match c {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(c);
            }
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// Write the desktop file of this app into the user's applications folder
/// when it is needed. A failure is logged and ignored.
#[cfg(target_os = "linux")]
pub fn write_in_app() {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let Some(data_home) = data_home else {
        eprintln!("heem: no data folder for the desktop file");
        return;
    };
    let exe = match own_program() {
        Ok(exe) => exe,
        Err(error) => {
            eprintln!("heem: could not write the desktop file: {error}");
            return;
        }
    };
    let system_data_dirs = std::env::var_os("XDG_DATA_DIRS")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let system_data_dirs: Vec<PathBuf> = std::env::split_paths(&system_data_dirs)
        .filter(|dir| dir.is_absolute())
        .collect();
    let applications_dir = data_home.join("applications");
    let written = write_when_needed(&applications_dir, &system_data_dirs, &exe).and_then(|new| {
        if new {
            write_icon(&data_home, ICON_PNG)?;
        }
        Ok(())
    });
    if let Err(error) = written {
        eprintln!("heem: could not write the desktop file: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_a_space_is_one_quoted_argument() {
        assert_eq!(
            quoted_exec(Path::new("/opt/Heem Client/heem-client")),
            "\"/opt/Heem Client/heem-client\""
        );
        assert_eq!(
            quoted_exec(Path::new("/a\"b$c\\d")),
            "\"/a\\\\\"b\\\\$c\\\\\\\\d\""
        );
    }

    #[test]
    fn the_program_is_the_appimage_file_when_it_runs_from_it() {
        let directory = tempfile::tempdir().unwrap();
        let appdir = directory.path().canonicalize().unwrap();
        let exe = appdir.join("usr/bin/heem-client");
        let appimage = || Some(OsString::from("/home/a/Heem.AppImage"));
        let mount = || Some(appdir.clone().into_os_string());

        assert_eq!(
            program(appimage(), mount(), exe.clone()),
            PathBuf::from("/home/a/Heem.AppImage")
        );
        assert_eq!(program(Some("".into()), mount(), exe.clone()), exe);
        assert_eq!(program(None, mount(), exe.clone()), exe);
        // Started from another app's AppImage, whose variables it inherited.
        let built = PathBuf::from("/home/a/target/release/heem-client");
        assert_eq!(program(appimage(), mount(), built.clone()), built);
        assert_eq!(program(appimage(), None, built.clone()), built);
    }

    #[test]
    fn not_written_when_a_package_installed_it() {
        let directory = tempfile::tempdir().unwrap();
        let applications = directory.path().join("home/applications");
        let system = directory.path().join("share");
        std::fs::create_dir_all(system.join("applications")).unwrap();
        std::fs::write(system.join("applications").join(FILE_NAME), "packaged").unwrap();

        let exe = Path::new("/usr/bin/heem-client");
        let system = [system];
        assert!(!write_when_needed(&applications, &system, exe).unwrap());
        assert!(!applications.join(FILE_NAME).exists());

        // A left-over file of the app is removed; a changed one stays.
        let gone = directory.path().join("gone");
        assert!(write_when_needed(&applications, &[], &gone).unwrap());
        assert!(!write_when_needed(&applications, &system, exe).unwrap());
        assert!(!applications.join(FILE_NAME).exists());

        std::fs::write(applications.join(FILE_NAME), "mine").unwrap();
        assert!(!write_when_needed(&applications, &system, exe).unwrap());
        assert!(applications.join(FILE_NAME).exists());
    }

    #[test]
    fn only_the_apps_own_file_for_a_gone_program_is_rewritten() {
        let directory = tempfile::tempdir().unwrap();
        let applications = directory.path().join("applications");
        let file = applications.join(FILE_NAME);
        let exe = directory.path().join("Heem 100% \"$new\" \\ one");
        std::fs::write(&exe, "").unwrap();
        let gone = directory.path().join("Heem 100% \"$old\" \\ one");

        assert!(write_when_needed(&applications, &[], &gone).unwrap());
        assert!(write_when_needed(&applications, &[], &exe).unwrap());
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(written.contains(&format!("Exec={}\n", quoted_exec(&exe))));
        assert!(written.contains("NoDisplay=true"));
        // The icon it names is the one that is written.
        write_icon(directory.path(), b"png").unwrap();
        assert!(written.contains("\nIcon=app.heem.client\n"));
        let icon = "icons/hicolor/256x256/apps/app.heem.client.png";
        assert_eq!(std::fs::read(directory.path().join(icon)).unwrap(), b"png");
        // Its program exists.
        assert!(!write_when_needed(&applications, &[], &gone).unwrap());

        for mine in [
            "mine".to_owned(),
            format!("{BEFORE_EXEC}/gone/heem{AFTER_EXEC}"),
            format!("{BEFORE_EXEC}\"/gone/heem\" --toggle-microphone{AFTER_EXEC}"),
            format!("{BEFORE_EXEC}\"/gone/heem\"{AFTER_EXEC}Icon=heem\n"),
        ] {
            std::fs::write(&file, &mine).unwrap();
            assert!(!write_when_needed(&applications, &[], &exe).unwrap());
            assert_eq!(std::fs::read_to_string(&file).unwrap(), mine);
        }
    }
}
