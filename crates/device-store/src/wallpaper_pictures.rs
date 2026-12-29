//! The wallpaper pictures of the gallery assigned to this device, kept so the
//! idle screen shows them while home cannot be reached. A row per picture in
//! `device_wallpaper_pictures`; the picture is a private file in the
//! `wallpapers` folder next to the database.

use heem_core::ports::PortError;
use rusqlite::{Connection, OptionalExtension, params};

use super::place::{WALLPAPERS_FOLDER, is_token};
use super::signed_in_device::{SignedInGeneration, holds_sign_in};
use super::{DeviceStore, now, port_error};

/// A kept picture: its media type, when known, and its bytes.
pub type KeptPicture = (Option<String>, Vec<u8>);

fn kept_picture_ids(connection: &Connection) -> Result<Vec<String>, PortError> {
    let mut statement = connection
        .prepare("SELECT picture_id FROM device_wallpaper_pictures")
        .map_err(port_error)?;
    statement
        .query_map([], |row| row.get(0))
        .map_err(port_error)?
        .collect::<Result<_, _>>()
        .map_err(port_error)
}

impl DeviceStore {
    /// Keep a picture of the assigned gallery, replacing the one kept before.
    /// Nothing is kept once the sign-in is gone or is not the `generation` the
    /// work started for, or when `still_wanted` says the picture left the
    /// gallery. `Ok(false)` then. The check and the publication of the file
    /// happen under the store lock, the one pruning takes too.
    pub async fn keep_wallpaper_picture(
        &self,
        generation: Option<&SignedInGeneration>,
        gallery_id: &str,
        picture_id: &str,
        media_type: &str,
        picture_bytes: &[u8],
        still_wanted: impl FnOnce() -> bool,
    ) -> Result<bool, PortError> {
        if !is_token(picture_id) {
            return Err(PortError::other("wallpaper picture: not an id"));
        }
        let file_name = format!("{picture_id}.picture");
        let written = self
            .place
            .write_file(WALLPAPERS_FOLDER, &file_name, picture_bytes)
            .await?;
        let file_name = written.file_name().to_owned();
        {
            let connection = self.lock()?;
            if !holds_sign_in(&connection, generation)? || !still_wanted() {
                return Ok(false);
            }
            // Published only now, with the checks passed and the lock still held.
            written.publish()?;
            connection
                .execute(
                    "INSERT OR REPLACE INTO device_wallpaper_pictures \
                     (picture_id, gallery_id, media_type, picture_file_name, kept_at_ms) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![picture_id, gallery_id, media_type, file_name, now().0],
                )
                .map_err(port_error)?;
        }
        self.saved().await?;
        Ok(true)
    }

    /// The kept picture: its media type and bytes. `Ok(None)` when none is kept.
    pub async fn kept_wallpaper_picture(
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
        let picture_bytes = self.place.read_file(WALLPAPERS_FOLDER, &file_name).await?;
        Ok(picture_bytes.map(|picture_bytes| (media_type, picture_bytes)))
    }

    /// The ids of the pictures kept.
    pub fn kept_wallpaper_picture_ids(&self) -> Result<Vec<String>, PortError> {
        kept_picture_ids(&*self.lock()?)
    }

    /// Drop every kept picture that is not in `wanted`, with its file.
    pub async fn drop_wallpaper_pictures_except(&self, wanted: &[String]) -> Result<(), PortError> {
        let dropped = self.drop_picture_rows_except(wanted)?;
        self.saved().await?;
        // A picture that is kept again meanwhile has the same file name on a
        // disk. Publishing it takes this lock too, so its file stays.
        let connection = self.lock()?;
        for file_name in &dropped {
            let named_again: bool = connection
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM device_wallpaper_pictures \
                     WHERE picture_file_name = ?1)",
                    params![file_name],
                    |row| row.get(0),
                )
                .map_err(port_error)?;
            if !named_again {
                self.place.drop_file(WALLPAPERS_FOLDER, file_name);
            }
        }
        Ok(())
    }

    /// The files of the pictures whose rows went.
    fn drop_picture_rows_except(&self, wanted: &[String]) -> Result<Vec<String>, PortError> {
        // One lock for the listing and the deletes, so a picture is not
        // published between them.
        let connection = self.lock()?;
        let mut dropped = kept_picture_ids(&connection)?;
        dropped.retain(|picture_id| !wanted.contains(picture_id));
        dropped
            .iter()
            .map(|picture_id| {
                connection
                    .query_row(
                        "DELETE FROM device_wallpaper_pictures WHERE picture_id = ?1 \
                         RETURNING picture_file_name",
                        params![picture_id],
                        |row| row.get(0),
                    )
                    .map_err(port_error)
            })
            .collect()
    }
}
