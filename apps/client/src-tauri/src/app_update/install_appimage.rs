//! Replacing the AppImage's own file in one step.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use sha2::{Digest, Sha256};

use super::download::hex;

/// Write `new` beside `target` and rename it over it, only when what was
/// written has the checked checksum. On an error `target` is as it was.
pub fn replace(new: &Path, target: &Path, sha256: &str) -> io::Result<()> {
    let (Some(folder), Some(name)) = (target.parent(), target.file_name()) else {
        return Err(io::Error::other("the AppImage has no folder"));
    };
    let mut beside_name = std::ffi::OsString::from(".");
    beside_name.push(name);
    beside_name.push(".update");
    let beside = folder.join(beside_name);
    // One left by an update that was cut off.
    match fs::remove_file(&beside) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let written = write(new, &beside, target, sha256).and_then(|()| fs::rename(&beside, target));
    if written.is_err() {
        let _ = fs::remove_file(&beside);
        return written;
    }
    // The new file is in place either way.
    if let Err(error) = File::open(folder).and_then(|folder| folder.sync_all()) {
        eprintln!("heem: could not sync the folder of the AppImage: {error}");
    }
    Ok(())
}

fn write(new: &Path, beside: &Path, target: &Path, sha256: &str) -> io::Result<()> {
    let mode = fs::metadata(target)?.permissions().mode();
    let mut source = File::open(new)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(beside)?;
    // Hashed as it is written: the download could have changed since its check.
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = source.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
    }
    if hex(hasher) != sha256 {
        return Err(io::Error::other("the download changed after its check"));
    }
    file.set_permissions(fs::Permissions::from_mode((mode & 0o777) | 0o111))?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checksum(text: &str) -> String {
        hex(Sha256::new_with_prefix(text))
    }

    #[test]
    fn the_file_is_replaced_only_by_the_checked_bytes() {
        let folder = tempfile::tempdir().unwrap();
        let new = folder.path().join("downloaded");
        let target = folder.path().join("Heem 1.AppImage");
        fs::write(&new, "new").unwrap();
        fs::write(&target, "old").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o744)).unwrap();
        let untouched = || {
            assert_eq!(fs::read_to_string(&target).unwrap(), "old");
            assert!(fs::read_dir(folder.path()).unwrap().count() <= 2);
        };

        // Bytes that changed after the check.
        assert!(replace(&new, &target, &checksum("checked")).is_err());
        untouched();
        // A download that is gone.
        assert!(replace(&folder.path().join("gone"), &target, &checksum("new")).is_err());
        untouched();

        replace(&new, &target, &checksum("new")).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        let mode = fs::metadata(&target).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
    }
}
