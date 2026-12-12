//! The photos of people on the device, so a photo seen once can be shown
//! offline. A row per person in `person_photos` holds the media type, the size
//! and the file; the image is a private file (mode 0600) in the
//! `person_photos` folder next to the database, as the figure packages are.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use heem_core::ports::PortError;
use rusqlite::{OptionalExtension, params};

use super::signed_in_device::SignedInGeneration;
use super::{DeviceStore, port_error};

/// Now, in milliseconds since 1970.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

/// An id is a plain token, so it can never name a path outside the folder.
fn is_token(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn io_error(error: std::io::Error) -> PortError {
    PortError::other(format!("person photo: {error}"))
}

impl DeviceStore {
    /// Keep a person's photo, replacing the one kept before. The photo belongs
    /// to the sign-in `generation`: the row is written only when that sign-in is
    /// still the kept one, checked in the same step as the write, so a fetch that
    /// outlived a forget or a server switch cannot bring a photo back. `Ok(false)`
    /// when the sign-in is no longer the one.
    pub fn keep_person_photo(
        &self,
        generation: Option<&SignedInGeneration>,
        person_id: &str,
        content_type: &str,
        photo_bytes: &[u8],
    ) -> Result<bool, PortError> {
        if !is_token(person_id) {
            return Err(PortError::other("person photo: not an id"));
        }
        let file_name = format!("{person_id}.photo");
        // Written to a unique temp file and renamed, so a crash never leaves
        // half a photo under the final name.
        std::fs::create_dir_all(&self.person_photos_folder).map_err(io_error)?;
        static WRITE_COUNTER: AtomicU64 = AtomicU64::new(0);
        let temp_path = self.person_photos_folder.join(format!(
            "{person_id}.{}-{}.tmp",
            std::process::id(),
            WRITE_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let written = (|| {
            let mut file = private_file(&temp_path)?;
            file.write_all(photo_bytes)?;
            file.sync_all()?;
            std::fs::rename(&temp_path, self.person_photos_folder.join(&file_name))
        })();
        if let Err(error) = written {
            let _ = std::fs::remove_file(&temp_path);
            return Err(io_error(error));
        }
        let byte_size = i64::try_from(photo_bytes.len()).unwrap_or(i64::MAX);
        let connection = self.lock()?;
        let signed_in: bool = connection
            .query_row("SELECT EXISTS (SELECT 1 FROM kept_sign_in)", [], |row| {
                row.get(0)
            })
            .map_err(port_error)?;
        let now_kept: Option<(String, i64)> = connection
            .query_row(
                "SELECT device_id, signed_in_at FROM signed_in_device WHERE id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(port_error)?;
        let same = now_kept.as_ref().map(|(device, at)| (device.as_str(), *at))
            == generation.map(|kept| (kept.device.0.as_str(), kept.signed_in_at_ms));
        if !signed_in || !same {
            drop(connection);
            let _ = std::fs::remove_file(self.person_photos_folder.join(&file_name));
            return Ok(false);
        }
        connection
            .execute(
                "INSERT OR REPLACE INTO person_photos \
                 (person_id, content_type, file_name, byte_size, fetched_at_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![person_id, content_type, file_name, byte_size, now_ms()],
            )
            .map_err(port_error)?;
        Ok(true)
    }

    /// The kept photo of a person: its media type and bytes. `Ok(None)` when none
    /// is kept; an error when the store could not be read.
    pub fn kept_person_photo(
        &self,
        person_id: &str,
    ) -> Result<Option<(String, Vec<u8>)>, PortError> {
        let row: Option<(String, String)> = self
            .lock()?
            .query_row(
                "SELECT content_type, file_name FROM person_photos WHERE person_id = ?1",
                params![person_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(port_error)?;
        let Some((content_type, file_name)) = row else {
            return Ok(None);
        };
        match std::fs::read(self.person_photos_folder.join(file_name)) {
            Ok(bytes) => Ok(Some((content_type, bytes))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(io_error(error)),
        }
    }

    /// Whether a photo is kept for a person.
    pub fn has_kept_person_photo(&self, person_id: &str) -> bool {
        self.lock()
            .and_then(|connection| {
                connection
                    .query_row(
                        "SELECT 1 FROM person_photos WHERE person_id = ?1",
                        params![person_id],
                        |_| Ok(()),
                    )
                    .optional()
                    .map_err(port_error)
            })
            .inspect_err(|error| eprintln!("heem: person photo {person_id}: {error}"))
            .ok()
            .flatten()
            .is_some()
    }

    /// Forget a person's kept photo, with its file.
    pub fn remove_person_photo(&self, person_id: &str) {
        let result = self.lock().and_then(|connection| {
            connection
                .execute(
                    "DELETE FROM person_photos WHERE person_id = ?1",
                    params![person_id],
                )
                .map_err(port_error)
        });
        if let Err(error) = result {
            eprintln!("heem: person photo {person_id}: {error}");
            return;
        }
        if is_token(person_id) {
            let _ =
                std::fs::remove_file(self.person_photos_folder.join(format!("{person_id}.photo")));
        }
    }

    /// Remove every photo file. The rows go with the sync state, in the same
    /// transaction as the sign-in is forgotten or switched.
    pub(super) fn remove_person_photo_files(&self) {
        match std::fs::remove_dir_all(&self.person_photos_folder) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => eprintln!("heem: person photos: {error}"),
        }
    }
}

/// A new file only its owner may read (mode 0600).
#[cfg(unix)]
fn private_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;

    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn private_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}
