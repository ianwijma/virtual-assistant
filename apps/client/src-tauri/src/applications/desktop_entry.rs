//! Reading desktop entries (`*.desktop`) and scanning the data folders for
//! the applications they describe.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::storage::installed_applications::InstalledApplication;

/// The keys of a desktop entry's `[Desktop Entry]` group the launcher uses.
/// String values are unescaped (`\s`, `\n`, `\t`, `\r`, `\\`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopEntry {
    pub entry_type: Option<String>,
    pub name: Option<String>,
    /// The localised names, as (locale, name): `Name[de_DE]=...`.
    pub localized_names: Vec<(String, String)>,
    pub exec: Option<String>,
    pub icon: Option<String>,
    pub path: Option<String>,
    pub no_display: bool,
    pub hidden: bool,
    pub terminal: bool,
    pub try_exec: Option<String>,
    pub only_show_in: Vec<String>,
    pub not_show_in: Vec<String>,
    /// What the application opens, from `MimeType=`.
    pub mime_types: Vec<String>,
}

/// Unescape a string value of a desktop entry.
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        match characters.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn list_of(value: &str) -> Vec<String> {
    value
        .split(';')
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Read the `[Desktop Entry]` group of a desktop entry. Other groups and
/// comments are ignored.
pub fn parse_desktop_entry(text: &str) -> DesktopEntry {
    let mut entry = DesktopEntry::default();
    let mut in_group = false;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_group = line == "[Desktop Entry]";
            continue;
        }
        if !in_group {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if let Some(locale) = key
            .strip_prefix("Name[")
            .and_then(|rest| rest.strip_suffix(']'))
        {
            entry
                .localized_names
                .push((locale.to_owned(), unescape(value)));
            continue;
        }
        match key {
            "Type" => entry.entry_type = Some(value.to_owned()),
            "Name" => entry.name = Some(unescape(value)),
            "Exec" => entry.exec = Some(unescape(value)),
            "Icon" => entry.icon = Some(unescape(value)),
            "Path" => entry.path = Some(unescape(value)),
            "NoDisplay" => entry.no_display = value == "true",
            "Hidden" => entry.hidden = value == "true",
            "Terminal" => entry.terminal = value == "true",
            "TryExec" => entry.try_exec = Some(unescape(value)),
            "OnlyShowIn" => entry.only_show_in = list_of(value),
            "NotShowIn" => entry.not_show_in = list_of(value),
            "MimeType" => entry.mime_types = list_of(value),
            _ => {}
        }
    }
    entry
}

/// What a desktop entry is judged against: the person's language and desktop.
#[derive(Clone, Debug, Default)]
pub struct Environment {
    /// The locale, such as `de_DE.UTF-8`, if one is set.
    pub locale: Option<String>,
    /// `XDG_CURRENT_DESKTOP`, split at `:`.
    pub desktops: Vec<String>,
}

impl Environment {
    pub fn from_process() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        Self {
            locale: var("LC_ALL")
                .or_else(|| var("LC_MESSAGES"))
                .or_else(|| var("LANG")),
            desktops: var("XDG_CURRENT_DESKTOP")
                .map(|value| value.split(':').map(str::to_owned).collect())
                .unwrap_or_default(),
        }
    }
}

/// The keys `Name[...]` is tried under for a locale, best match first:
/// `lang_COUNTRY@MODIFIER`, `lang_COUNTRY`, `lang@MODIFIER`, `lang`.
fn locale_keys(locale: &str) -> Vec<String> {
    let without_encoding = |text: &str| text.split('.').next().unwrap_or("").to_owned();
    let (rest, modifier) = match locale.split_once('@') {
        Some((rest, modifier)) => (rest, Some(modifier)),
        None => (locale, None),
    };
    let rest = without_encoding(rest);
    let (language, country) = match rest.split_once('_') {
        Some((language, country)) => (language.to_owned(), Some(country.to_owned())),
        None => (rest, None),
    };
    if language.is_empty() || language == "C" || language == "POSIX" {
        return Vec::new();
    }
    let mut keys = Vec::new();
    if let Some(country) = &country {
        if let Some(modifier) = modifier {
            keys.push(format!("{language}_{country}@{modifier}"));
        }
        keys.push(format!("{language}_{country}"));
    }
    if let Some(modifier) = modifier {
        keys.push(format!("{language}@{modifier}"));
    }
    keys.push(language);
    keys
}

/// The name to show: the best localised name for the locale, else `Name`.
pub fn display_name(entry: &DesktopEntry, locale: Option<&str>) -> Option<String> {
    let localized = locale.into_iter().flat_map(locale_keys).find_map(|key| {
        entry
            .localized_names
            .iter()
            .find(|(candidate, _)| *candidate == key)
            .map(|(_, name)| name.clone())
    });
    localized
        .or_else(|| entry.name.clone())
        .filter(|name| !name.is_empty())
}

/// Whether `OnlyShowIn` and `NotShowIn` allow the entry on these desktops.
/// They are read in the order of `XDG_CURRENT_DESKTOP`: the first desktop
/// that either list names decides. When none is named, the entry is shown
/// unless it has an `OnlyShowIn`.
pub fn shown_in(entry: &DesktopEntry, desktops: &[String]) -> bool {
    for desktop in desktops {
        if entry.only_show_in.contains(desktop) {
            return true;
        }
        if entry.not_show_in.contains(desktop) {
            return false;
        }
    }
    entry.only_show_in.is_empty()
}

/// An executable regular file (a symlink is followed).
fn is_executable_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        metadata.is_file()
    }
}

/// Whether the program a `TryExec` names is installed: an absolute path to an
/// executable file, or a name found as one in a folder of `PATH`.
fn try_exec_resolves(try_exec: &str) -> bool {
    if try_exec.starts_with('/') {
        return is_executable_file(Path::new(try_exec));
    }
    std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|dir| is_executable_file(&dir.join(try_exec)))
    })
}

/// Whether the launcher lists and may start this entry here.
pub fn is_listed(entry: &DesktopEntry, environment: &Environment) -> bool {
    entry.entry_type.as_deref() == Some("Application")
        && !entry.no_display
        && !entry.hidden
        && !entry.terminal
        && entry.exec.as_deref().is_some_and(|exec| !exec.is_empty())
        && display_name(entry, environment.locale.as_deref()).is_some()
        && shown_in(entry, &environment.desktops)
        && entry.try_exec.as_deref().is_none_or(try_exec_resolves)
}

/// Read a desktop entry. Only a regular file is read (a named pipe would
/// block), and a symlink to one counts.
pub fn read_entry(path: &Path) -> Option<DesktopEntry> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    Some(parse_desktop_entry(&text))
}

/// Every `*.desktop` file under `folder`, with its path relative to `root`.
/// Symlinks are followed; a folder met twice (a cycle) is read once.
/// Unreadable folders are skipped.
fn desktop_files(
    root: &Path,
    folder: &Path,
    visited: &mut HashSet<PathBuf>,
    found: &mut Vec<(String, PathBuf)>,
) {
    let Ok(real) = folder.canonicalize() else {
        return;
    };
    if !visited.insert(real) {
        return;
    }
    let Ok(read) = std::fs::read_dir(folder) else {
        return;
    };
    let mut paths: Vec<PathBuf> = read
        .filter_map(|entry| entry.ok())
        .map(|e| e.path())
        .collect();
    paths.sort();
    for path in paths {
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        if metadata.is_dir() {
            desktop_files(root, &path, visited, found);
        } else if metadata.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == "desktop")
            && let Ok(relative) = path.strip_prefix(root)
        {
            let id = relative
                .components()
                .map(|part| part.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("-");
            found.push((id, path));
        }
    }
}

/// The installed applications of the data folders. The first folder that has a
/// desktop file ID wins, also when its entry is hidden.
pub fn scan_applications(
    data_dirs: &[PathBuf],
    environment: &Environment,
) -> Vec<InstalledApplication> {
    let mut seen = HashSet::new();
    let mut applications = Vec::new();
    for data_dir in data_dirs {
        let root = data_dir.join("applications");
        let mut files = Vec::new();
        desktop_files(&root, &root, &mut HashSet::new(), &mut files);
        for (id, path) in files {
            if !seen.insert(id.clone()) {
                continue;
            }
            let Some(entry) = read_entry(&path) else {
                continue;
            };
            if !is_listed(&entry, environment) {
                continue;
            }
            let Some(application_name) = display_name(&entry, environment.locale.as_deref()) else {
                continue;
            };
            applications.push(InstalledApplication {
                desktop_file_id: id,
                application_name,
                desktop_file_path: path.to_string_lossy().into_owned(),
                icon_name: entry.icon.filter(|icon| !icon.is_empty()),
            });
        }
    }
    applications
}
