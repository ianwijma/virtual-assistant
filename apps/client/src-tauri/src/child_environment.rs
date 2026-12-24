//! The environment of a program the app starts. An AppImage sets
//! `LD_LIBRARY_PATH`, `PYTHONHOME` and the GTK, GIO and GStreamer paths into
//! its own mount. A program of the system that inherits them loads the
//! AppImage's libraries and crashes, so a child gets them taken out again.
//! Outside an AppImage nothing changes.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Set by the AppImage's start scripts and not a path into the mount. None of
/// them keeps the value from before.
const APPIMAGE_ONLY: [&str; 6] = [
    "APPIMAGE",
    "ARGV0",
    "OWD",
    "GTK_THEME",
    "GST_REGISTRY_REUSE_PLUGIN_SCANNER",
    "PYTHONDONTWRITEBYTECODE",
];

/// [`Command::new`] for a program of the system, with the environment the app
/// had before the AppImage added to it. Every program the app starts is made
/// here.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    let mount = std::env::var_os("APPDIR")
        .zip(std::env::current_exe().ok())
        .and_then(|(appdir, exe)| own_mount(Path::new(&appdir), &exe));
    if let Some(mount) = mount {
        for (name, value) in changes(std::env::vars_os(), &mount) {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
    }
    command
}

/// The mount of the AppImage that the program `exe` runs from: as `appdir`
/// (`$APPDIR`) names it, and with symlinks resolved, as `exe` and some start
/// scripts have it (a temporary folder can be a link). `None` when `exe` is not
/// in it: the app of an installed package can be started from inside another
/// app's AppImage.
pub fn own_mount(appdir: &Path, exe: &Path) -> Option<[PathBuf; 2]> {
    let resolved = appdir.canonicalize().ok()?;
    exe.starts_with(&resolved)
        .then(|| [appdir.to_path_buf(), resolved])
}

/// What to change in `variables`: the new value, or `None` to unset.
fn changes(
    variables: impl Iterator<Item = (OsString, OsString)>,
    mount: &[PathBuf],
) -> Vec<(OsString, Option<OsString>)> {
    let added = |entry: &Path| mount.iter().any(|appdir| is_in_mount(entry, appdir));
    variables
        .filter_map(|(name, value)| {
            if APPIMAGE_ONLY.iter().any(|only| name == OsStr::new(only)) {
                return Some((name, None));
            }
            if !std::env::split_paths(&value).any(|entry| added(&entry)) {
                return None;
            }
            let mut kept: Vec<PathBuf> = std::env::split_paths(&value)
                .filter(|entry| !entry.as_os_str().is_empty() && !added(entry))
                .collect();
            // The GTK start script also puts this one in front.
            if name == "XDG_DATA_DIRS"
                && kept
                    .first()
                    .is_some_and(|first| first == Path::new("/usr/share"))
            {
                kept.remove(0);
            }
            // Entries that were split apart can always be joined again.
            let rest = std::env::join_paths(&kept)
                .ok()
                .filter(|_| !kept.is_empty());
            Some((name, rest))
        })
        .collect()
}

/// Whether `path` is in the AppImage's mount, or in a mount an earlier run of
/// the same AppImage left in the environment of a restart. A mount is named
/// `.mount_<name><6 random characters>`.
fn is_in_mount(path: &Path, appdir: &Path) -> bool {
    if path.starts_with(appdir) {
        return true;
    }
    let (Some(parent), Some(name)) = (appdir.parent(), appdir.file_name()) else {
        return false;
    };
    let name = name.as_encoded_bytes();
    if !name.starts_with(b".mount_") || name.len() < b".mount_".len() + 6 {
        return false;
    }
    let same_app = &name[..name.len() - 6];
    path.strip_prefix(parent)
        .ok()
        .and_then(|rest| rest.components().next())
        .is_some_and(|first| {
            let first = first.as_os_str().as_encoded_bytes();
            first.len() == name.len() && first.starts_with(same_app)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mount_behind_a_linked_temporary_folder_is_found_and_taken_out() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let real = root.join("real/.mount_Heem.AabcDEF");
        std::fs::create_dir_all(real.join("usr/bin")).unwrap();
        std::os::unix::fs::symlink(root.join("real"), root.join("link")).unwrap();
        let linked = root.join("link/.mount_Heem.AabcDEF");
        let exe = real.join("usr/bin/heem-client");

        let mount = own_mount(&linked, &exe).unwrap();
        assert_eq!(own_mount(&linked, Path::new("/usr/bin/heem-client")), None);

        let path = std::env::join_paths([
            linked.join("usr/bin"),
            real.join("usr/sbin"),
            PathBuf::from("/usr/bin"),
        ])
        .unwrap();
        assert_eq!(
            changes([("PATH".into(), path)].into_iter(), &mount),
            [("PATH".into(), Some("/usr/bin".into()))]
        );
    }

    #[test]
    fn only_what_the_appimage_added_is_taken_out() {
        let appdir = Path::new("/tmp/.mount_Heem.AabcDEF");
        let variables = [
            ("APPDIR", "/tmp/.mount_Heem.AabcDEF"),
            ("APPIMAGE", "/home/a/Heem.AppImage"),
            ("GTK_THEME", "Adwaita:light"),
            ("LD_LIBRARY_PATH", "/tmp/.mount_Heem.AabcDEF/usr/lib/:"),
            ("PYTHONHOME", "/tmp/.mount_Heem.AabcDEF/usr/"),
            (
                "PATH",
                "/tmp/.mount_Heem.AabcDEF/usr/bin/:/tmp/.mount_Heem.Azz9999/usr/bin/:/usr/bin:/bin",
            ),
            (
                "XDG_DATA_DIRS",
                "/tmp/.mount_Heem.AabcDEF/usr/share/:/tmp/.mount_Heem.AabcDEF/usr/share:/usr/share:/usr/local/share:/usr/share",
            ),
            ("HOME", "/home/a"),
            ("OTHER_MOUNT", "/tmp/.mount_OtherXabcDEF/usr/lib"),
        ];
        let mut result = changes(
            variables
                .into_iter()
                .map(|(name, value)| (name.into(), value.into())),
            &[appdir.to_path_buf()],
        );
        result.sort();
        let expected: Vec<(OsString, Option<OsString>)> = [
            ("APPDIR", None),
            ("APPIMAGE", None),
            ("GTK_THEME", None),
            ("LD_LIBRARY_PATH", None),
            ("PATH", Some("/usr/bin:/bin")),
            ("PYTHONHOME", None),
            ("XDG_DATA_DIRS", Some("/usr/local/share:/usr/share")),
        ]
        .into_iter()
        .map(|(name, value)| (name.into(), value.map(OsString::from)))
        .collect();
        assert_eq!(result, expected);
    }
}
