//! Writing files that only the server's user may read.

use std::io::{self, Write};
use std::path::Path;

/// Make the data folder (and its parents) when missing, private to the server's
/// user (mode 0700). A folder that exists and is open to group or others is
/// tightened; when that fails, this fails.
pub fn create_private_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
        // A file the server creates is owned by the user the server runs as (std
        // has no `geteuid`), so compare that owner with the folder's owner.
        let probe = tempfile::NamedTempFile::new_in(path)?;
        let own_uid = probe.as_file().metadata()?.uid();
        drop(probe);
        if std::fs::metadata(path)?.uid() != own_uid {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "the data folder {} belongs to another user; it must belong to the user the server runs as",
                    path.display()
                ),
            ));
        }
        let mode = std::fs::metadata(path)?.permissions().mode();
        if mode & 0o077 != 0 {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).map_err(
                |error| {
                    io::Error::new(
                        error.kind(),
                        format!(
                            "the folder must be private to the server's user, and could not be made so ({error})"
                        ),
                    )
                },
            )?;
        }
        // A folder that others could write to may already hold keys they made.
        // It is made private first, so nobody can add a file after the check.
        if mode & 0o022 != 0 && std::fs::read_dir(path)?.next().is_some() {
            // Put the mode back, so the next start refuses the folder again.
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode & 0o7777))?;
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "the data folder {} can be written by other users; use a new private folder, or restore one from a backup you trust",
                    path.display()
                ),
            ));
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(path)
    }
}

/// Write a file atomically: the bytes go to a new, exclusively created temporary
/// file in the same folder (readable by its owner only), which is then renamed
/// over the target. An existing file or symlink at a guessable name is never used.
pub fn write_private_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    // `NamedTempFile` is created with `create_new`, a random name and mode 0600.
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::create_private_dir;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn test_folder_open_to_others_is_refused_with_files_and_tightened_when_empty() {
        let full = tempfile::tempdir().unwrap();
        std::fs::write(full.path().join("server.key"), b"x").unwrap();
        std::fs::set_permissions(full.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(create_private_dir(full.path()).is_err());
        // A second start refuses it too.
        assert!(create_private_dir(full.path()).is_err());

        let empty = tempfile::tempdir().unwrap();
        std::fs::set_permissions(empty.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
        create_private_dir(empty.path()).unwrap();
        let mode = std::fs::metadata(empty.path())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}
