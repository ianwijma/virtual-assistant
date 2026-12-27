//! The app starts when a person logs in, in the tray and without a window
//! (decision 2370). The desktop starts what has a file in its autostart folder.
//! That file is the one place that says whether it does, so the switch in our
//! settings and the one in the desktop's own settings are the same switch.
//! Without a file it was never chosen, and the app writes one that is on.

use std::io;
use std::path::{Path, PathBuf};

use crate::listening::desktop_file::{FILE_NAME, own_program, quoted_exec};

/// The flag of a start at login: no window opens.
pub const IN_TRAY_FLAG: &str = "--in-tray";

/// The lines by which a desktop marks a file that it does not start.
const OFF_LINES: [&str; 2] = ["Hidden=true", "X-GNOME-Autostart-enabled=false"];

fn exec_line(program: &Path) -> String {
    format!("Exec={} {IN_TRAY_FLAG}", quoted_exec(program))
}

fn is_our_exec_line(line: &str) -> bool {
    line.starts_with("Exec=") && line.ends_with(&format!(" {IN_TRAY_FLAG}"))
}

fn content(program: &Path, on: bool) -> String {
    content_with(&exec_line(program), on)
}

fn content_with(exec_line: &str, on: bool) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Heem\n{exec_line}\nIcon=app.heem.client\n\
         Terminal=false\nHidden={}\n",
        !on
    )
}

/// What the file says. Without one it is on: that is how it starts.
fn read(folder: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(folder.join(FILE_NAME)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn says_on(text: &str) -> bool {
    !text.lines().any(|line| OFF_LINES.contains(&line.trim()))
}

fn write(folder: &Path, program: &Path, on: bool) -> io::Result<()> {
    std::fs::create_dir_all(folder)?;
    std::fs::write(folder.join(FILE_NAME), content(program, on))
}

/// Write the file when there is none, and let one of ours start this program
/// when it names another: an app that was updated may have another path.
/// Whether it is on stays as it is.
fn keep_current(folder: &Path, program: &Path) -> io::Result<()> {
    let Some(text) = read(folder)? else {
        return write(folder, program, true);
    };
    let names_another = |line: &str| is_our_exec_line(line) && line != exec_line(program);
    if text.lines().any(names_another) {
        write(folder, program, says_on(&text))?;
    }
    Ok(())
}

/// Take away a file that is as the app wrote it and starts the app. One that a
/// person changed or switched off stays.
fn remove_own(folder: &Path) -> io::Result<()> {
    let Some(text) = read(folder)? else {
        return Ok(());
    };
    let Some(exec) = text.lines().find(|line| is_our_exec_line(line)) else {
        return Ok(());
    };
    if text == content_with(exec, true) {
        std::fs::remove_file(folder.join(FILE_NAME))?;
    }
    Ok(())
}

fn autostart_folder() -> io::Result<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|config| config.join("autostart"))
        .ok_or_else(|| io::Error::other("no folder for the settings of the desktop"))
}

/// Whether this process was started at login.
pub fn started_in_tray() -> bool {
    std::env::args().any(|argument| argument == IN_TRAY_FLAG)
}

/// Whether the app starts at login.
pub fn is_on() -> bool {
    autostart_folder()
        .and_then(|folder| read(&folder))
        .inspect_err(|error| eprintln!("heem: could not read the start at login: {error}"))
        .ok()
        .flatten()
        .is_none_or(|text| says_on(&text))
}

/// Switch it on or off.
pub fn set(on: bool) -> io::Result<()> {
    write(&autostart_folder()?, &own_program()?, on)
}

/// A person's own computer: the app starts at login from now on, unless that
/// was switched off. A development build leaves the computer alone.
pub fn keep_for_person() {
    if cfg!(debug_assertions) {
        return;
    }
    let kept = autostart_folder().and_then(|folder| keep_current(&folder, &own_program()?));
    if let Err(error) = kept {
        eprintln!("heem: could not set the start at login: {error}");
    }
}

/// A household computer: what the app wrote while it was a person's goes.
pub fn remove_for_household() {
    if cfg!(debug_assertions) {
        return;
    }
    if let Err(error) = autostart_folder().and_then(|folder| remove_own(&folder)) {
        eprintln!("heem: could not take the start at login away: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_household_computer_loses_only_the_file_the_app_wrote() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path();
        let program = Path::new("/apps/Heem.AppImage");
        remove_own(folder).unwrap();
        write(folder, program, true).unwrap();
        remove_own(folder).unwrap();
        assert_eq!(read(folder).unwrap(), None);

        let changed = content(program, true) + "X-GNOME-Autostart-Delay=5\n";
        for kept in [content(program, false), changed] {
            std::fs::write(folder.join(FILE_NAME), &kept).unwrap();
            remove_own(folder).unwrap();
            assert_eq!(read(folder).unwrap(), Some(kept));
        }
    }

    #[test]
    fn it_is_on_until_a_person_switches_it_off() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("autostart");
        let is_on = || read(&folder).unwrap().is_none_or(|text| says_on(&text));
        let old = Path::new("/apps/Heem 1.AppImage");
        assert!(is_on());
        keep_current(&folder, old).unwrap();
        assert!(is_on());
        let text = read(&folder).unwrap().unwrap();
        assert!(text.contains("\nExec=\"/apps/Heem 1.AppImage\" --in-tray\n"));

        // Off stays off, also when the app has another path.
        write(&folder, old, false).unwrap();
        let new = Path::new("/apps/Heem 2.AppImage");
        keep_current(&folder, new).unwrap();
        assert!(!is_on());
        assert!(read(&folder).unwrap().unwrap().contains("Heem 2"));

        // Switched off in the settings of the desktop.
        let by_desktop = content(new, true) + "X-GNOME-Autostart-enabled=false\n";
        std::fs::write(folder.join(FILE_NAME), &by_desktop).unwrap();
        keep_current(&folder, new).unwrap();
        assert_eq!(read(&folder).unwrap(), Some(by_desktop));
        assert!(!is_on());

        // A command the person wrote is left alone.
        let own = "[Desktop Entry]\nExec=heem-client --open-launcher\n";
        std::fs::write(folder.join(FILE_NAME), own).unwrap();
        keep_current(&folder, new).unwrap();
        assert_eq!(read(&folder).unwrap().as_deref(), Some(own));
    }
}
