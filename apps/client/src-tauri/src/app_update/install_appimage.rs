//! Replacing the AppImage's own file in one step.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

/// Write `new` beside `target` and rename it over it. On an error `target` is
/// as it was.
pub fn replace(new: &Path, target: &Path) -> io::Result<()> {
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
    let written = write(new, &beside, target).and_then(|()| fs::rename(&beside, target));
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

fn write(new: &Path, beside: &Path, target: &Path) -> io::Result<()> {
    let mode = fs::metadata(target)?.permissions().mode();
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(beside)?;
    io::copy(&mut File::open(new)?, &mut file)?;
    file.set_permissions(fs::Permissions::from_mode((mode & 0o777) | 0o111))?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_replaced_and_stays_executable() {
        let folder = tempfile::tempdir().unwrap();
        let new = folder.path().join("downloaded");
        let target = folder.path().join("Heem 1.AppImage");
        fs::write(&new, "new").unwrap();
        fs::write(&target, "old").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o744)).unwrap();

        replace(&new, &target).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        let mode = fs::metadata(&target).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);

        // A download that is gone leaves the file as it was.
        fs::remove_file(&new).unwrap();
        assert!(replace(&new, &target).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}
