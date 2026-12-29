//! The store of an installed app: SQLite writes its own file, and the other
//! files are in folders next to it.

use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};

use heem_core::ports::PortError;

use super::{SaveFailureObserver, StoreError, StorePlace, WrittenFile};
use crate::clipboard::create_private_dir_all;

/// The folder the database is in.
pub(crate) struct FolderOnDisk(pub(crate) PathBuf);

fn file_error(folder: &str, error: &io::Error) -> PortError {
    PortError::other(format!("device store: {folder}: {error}"))
}

/// A missing file or folder is as good as a removed one.
fn unless_missing(folder: &str, removed: io::Result<()>) -> Result<(), PortError> {
    match removed {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(file_error(folder, &error)),
        _ => Ok(()),
    }
}

/// A new file only its owner may read (mode 0600).
fn new_private_file(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;

        options.mode(0o600);
    }
    options.open(path)
}

/// Write to a new temporary file in `folder`, so a crash never leaves half a
/// file under the final name. Gives its path, and the path it has once it is
/// renamed into place.
pub(crate) fn write_temp_file(
    folder: &Path,
    file_name: &str,
    content: &mut dyn Read,
) -> io::Result<(PathBuf, PathBuf)> {
    create_private_dir_all(folder)?;
    let temp_path = folder.join(format!("{file_name}.{}.tmp", uuid::Uuid::new_v4()));
    let written = new_private_file(&temp_path).and_then(|mut file| {
        io::copy(content, &mut file)?;
        file.sync_all()
    });
    if let Err(error) = written {
        let _ = std::fs::remove_file(&temp_path);
        return Err(error);
    }
    Ok((temp_path, folder.join(file_name)))
}

#[async_trait::async_trait]
impl StorePlace for FolderOnDisk {
    // SQLite stores each write itself, before it returns.

    fn database_changed(&self) {}

    async fn saved(&self) -> Result<(), StoreError> {
        Ok(())
    }

    fn when_saved(&self, then: Box<dyn FnOnce()>) {
        then();
    }

    fn observe_save_failures(&self, _observer: Box<dyn SaveFailureObserver>) {}

    async fn write_file(
        &self,
        folder: &str,
        file_name: &str,
        mut content: &[u8],
    ) -> Result<Box<dyn WrittenFile>, PortError> {
        let (temp_path, final_path) =
            write_temp_file(&self.0.join(folder), file_name, &mut content)
                .map_err(|error| file_error(folder, &error))?;
        Ok(Box::new(TempFile {
            file_name: file_name.to_owned(),
            temp_path,
            final_path,
        }))
    }

    async fn read_file(&self, folder: &str, file_name: &str) -> Result<Option<Vec<u8>>, PortError> {
        match std::fs::read(self.0.join(folder).join(file_name)) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(file_error(folder, &error)),
        }
    }

    async fn remove_file(&self, folder: &str, file_name: &str) -> Result<(), PortError> {
        let path = self.0.join(folder).join(file_name);
        unless_missing(folder, std::fs::remove_file(path))
    }

    fn drop_file(&self, folder: &str, file_name: &str) {
        let _ = std::fs::remove_file(self.0.join(folder).join(file_name));
    }

    async fn remove_folder(&self, folder: &str) -> Result<(), PortError> {
        let removed = unless_missing(folder, std::fs::remove_dir_all(self.0.join(folder)));
        if let Err(error) = removed {
            eprintln!("heem: {error}");
        }
        Ok(())
    }
}

struct TempFile {
    file_name: String,
    temp_path: PathBuf,
    final_path: PathBuf,
}

impl WrittenFile for TempFile {
    fn file_name(&self) -> &str {
        &self.file_name
    }

    fn publish(self: Box<Self>) -> Result<(), PortError> {
        std::fs::rename(&self.temp_path, &self.final_path)
            .map_err(|error| PortError::other(format!("device store: {error}")))
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        // Once published there is no file with this name any more.
        let _ = std::fs::remove_file(&self.temp_path);
    }
}
