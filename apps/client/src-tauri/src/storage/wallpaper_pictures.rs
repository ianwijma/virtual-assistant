//! The wallpaper pictures of the gallery assigned to this device, kept so the
//! idle screen shows them while home cannot be reached. A row per picture in
//! `device_wallpaper_pictures`; the picture is a private file in the
//! `wallpapers` folder next to the database.

use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use heem_core::ports::PortError;
use rusqlite::{OptionalExtension, params};

use super::signed_in_device::SignedInGeneration;
use super::{DeviceStore, port_error};

/// A kept picture: its media type, when known, and its bytes.
pub type KeptPicture = (Option<String>, Vec<u8>);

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
    PortError::other(format!("wallpaper picture: {error}"))
}

impl DeviceStore {
    /// Keep a picture of the assigned gallery, replacing the one kept before.
    /// Nothing is kept once the sign-in is gone or is not the `generation` the
    /// work started for. `Ok(false)` then.
    pub fn keep_wallpaper_picture(
        &self,
        generation: Option<&SignedInGeneration>,
        gallery_id: &str,
        picture_id: &str,
        media_type: &str,
        picture_bytes: &[u8],
    ) -> Result<bool, PortError> {
        if !is_token(picture_id) {
            return Err(PortError::other("wallpaper picture: not an id"));
        }
        let file_name = format!("{picture_id}.picture");
        std::fs::create_dir_all(&self.wallpapers_folder).map_err(io_error)?;
        static WRITE_COUNTER: AtomicU64 = AtomicU64::new(0);
        let temp_path = self.wallpapers_folder.join(format!(
            "{picture_id}.{}-{}.tmp",
            std::process::id(),
            WRITE_COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let written = (|| {
            let mut file = private_file(&temp_path)?;
            file.write_all(picture_bytes)?;
            file.sync_all()?;
            std::fs::rename(&temp_path, self.wallpapers_folder.join(&file_name))
        })();
        if let Err(error) = written {
            let _ = std::fs::remove_file(&temp_path);
            return Err(io_error(error));
        }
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
            let _ = std::fs::remove_file(self.wallpapers_folder.join(&file_name));
            return Ok(false);
        }
        connection
            .execute(
                "INSERT OR REPLACE INTO device_wallpaper_pictures \
                 (picture_id, gallery_id, media_type, picture_file_name, kept_at_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![picture_id, gallery_id, media_type, file_name, now_ms()],
            )
            .map_err(port_error)?;
        Ok(true)
    }

    /// The kept picture: its media type and bytes. `Ok(None)` when none is kept.
    pub fn kept_wallpaper_picture(
        &self,
        picture_id: &str,
    ) -> Result<Option<KeptPicture>, PortError> {
        let row: Option<(Option<String>, String)> = self
            .lock()?
            .query_row(
                "SELECT media_type, picture_file_name FROM device_wallpaper_pictures \
                 WHERE picture_id = ?1",
                params![picture_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(port_error)?;
        let Some((media_type, file_name)) = row else {
            return Ok(None);
        };
        match std::fs::read(self.wallpapers_folder.join(file_name)) {
            Ok(bytes) => Ok(Some((media_type, bytes))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(io_error(error)),
        }
    }

    /// The ids of the pictures kept.
    pub fn kept_wallpaper_picture_ids(&self) -> Result<Vec<String>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT picture_id FROM device_wallpaper_pictures")
            .map_err(port_error)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(port_error)?
            .collect::<Result<_, _>>()
            .map_err(port_error)
    }

    /// Drop every kept picture that is not in `wanted`, with its file.
    pub fn drop_wallpaper_pictures_except(&self, wanted: &[String]) -> Result<(), PortError> {
        for picture_id in self.kept_wallpaper_picture_ids()? {
            if wanted.contains(&picture_id) {
                continue;
            }
            self.lock()?
                .execute(
                    "DELETE FROM device_wallpaper_pictures WHERE picture_id = ?1",
                    params![picture_id],
                )
                .map_err(port_error)?;
            if is_token(&picture_id) {
                let _ = std::fs::remove_file(
                    self.wallpapers_folder.join(format!("{picture_id}.picture")),
                );
            }
        }
        Ok(())
    }

    /// Remove every picture file. The rows go with the sync state.
    pub(super) fn remove_wallpaper_picture_files(&self) {
        match std::fs::remove_dir_all(&self.wallpapers_folder) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => eprintln!("heem: wallpaper pictures: {error}"),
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
