//! Reading desktop entries (`*.desktop`) and scanning the data folders for
//! the applications they describe.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::storage::installed_applications::InstalledApplication;

/// The keys of a desktop entry's `[Desktop Entry]` group the launcher uses.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesktopEntry {
    pub entry_type: Option<String>,
    pub name: Option<String>,
    pub exec: Option<String>,
    pub icon: Option<String>,
    pub no_display: bool,
    pub hidden: bool,
    pub terminal: bool,
    pub try_exec: Option<String>,
}

/// Read the `[Desktop Entry]` group of a desktop entry. Other groups,
/// comments and localised keys (`Name[de]`) are ignored.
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
        match key {
            "Type" => entry.entry_type = Some(value.to_owned()),
            "Name" => entry.name = Some(value.to_owned()),
            "Exec" => entry.exec = Some(value.to_owned()),
            "Icon" => entry.icon = Some(value.to_owned()),
            "NoDisplay" => entry.no_display = value == "true",
            "Hidden" => entry.hidden = value == "true",
            "Terminal" => entry.terminal = value == "true",
            "TryExec" => entry.try_exec = Some(value.to_owned()),
            _ => {}
        }
    }
    entry
}

/// Whether the program a `TryExec` names exists: an absolute path that exists,
/// or a name found in a folder of `PATH`.
fn try_exec_resolves(try_exec: &str) -> bool {
    if try_exec.starts_with('/') {
        return Path::new(try_exec).exists();
    }
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(try_exec).exists()))
}

/// The application a desktop entry describes, when the launcher should list it.
fn application_of(
    desktop_file_id: String,
    path: &Path,
    entry: DesktopEntry,
) -> Option<InstalledApplication> {
    if entry.entry_type.as_deref() != Some("Application")
        || entry.no_display
        || entry.hidden
        || entry.terminal
    {
        return None;
    }
    if entry
        .try_exec
        .as_deref()
        .is_some_and(|try_exec| !try_exec_resolves(try_exec))
    {
        return None;
    }
    Some(InstalledApplication {
        desktop_file_id,
        application_name: entry.name.filter(|name| !name.is_empty())?,
        exec_line: entry.exec.filter(|exec| !exec.is_empty())?,
        desktop_file_path: path.to_string_lossy().into_owned(),
        icon_name: entry.icon.filter(|icon| !icon.is_empty()),
    })
}

/// Every `*.desktop` file under `folder`, with its path relative to `root`.
/// Unreadable folders are skipped.
fn desktop_files(root: &Path, folder: &Path, found: &mut Vec<(String, PathBuf)>) {
    let Ok(read) = std::fs::read_dir(folder) else {
        return;
    };
    let mut paths: Vec<PathBuf> = read
        .filter_map(|entry| entry.ok())
        .map(|e| e.path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            desktop_files(root, &path, found);
        } else if path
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
pub fn scan_applications(data_dirs: &[PathBuf]) -> Vec<InstalledApplication> {
    let mut seen = HashSet::new();
    let mut applications = Vec::new();
    for data_dir in data_dirs {
        let root = data_dir.join("applications");
        let mut files = Vec::new();
        desktop_files(&root, &root, &mut files);
        for (id, path) in files {
            if !seen.insert(id.clone()) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if let Some(application) = application_of(id, &path, parse_desktop_entry(&text)) {
                applications.push(application);
            }
        }
    }
    applications
}
