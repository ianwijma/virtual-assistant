//! One lock on the data folder for the life of the process. Two processes can
//! run at once (Linux without a session bus), and after a restart the new one
//! can start while the old one still holds the database.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

/// Never moved or deleted by a wipe.
const LOCK_FILE: &str = "heem.lock";
const TRY_EVERY: Duration = Duration::from_millis(100);

/// The lock is held until this is dropped.
pub struct DataFolderLock {
    _file: File,
}

/// Lock the data folder, waiting at most `wait` for another process to let go.
/// The error's kind is `WouldBlock` when it did not.
pub fn lock_data_folder(data_dir: &Path, wait: Duration) -> io::Result<DataFolderLock> {
    std::fs::create_dir_all(data_dir)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(data_dir.join(LOCK_FILE))?;
    let started = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(DataFolderLock { _file: file }),
            Err(TryLockError::WouldBlock) if started.elapsed() < wait => thread::sleep(TRY_EVERY),
            Err(TryLockError::WouldBlock) => return Err(io::ErrorKind::WouldBlock.into()),
            Err(TryLockError::Error(error)) => return Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_holder_waits_gives_up_and_gets_it_once_the_first_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let wait = Duration::from_millis(200);
        let first = lock_data_folder(dir, wait).unwrap();

        let started = Instant::now();
        let second = lock_data_folder(dir, wait);
        assert!(second.is_err_and(|error| error.kind() == io::ErrorKind::WouldBlock));
        assert!(started.elapsed() >= wait);

        drop(first);
        lock_data_folder(dir, wait).unwrap();
    }
}
