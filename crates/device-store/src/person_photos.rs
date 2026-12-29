//! The photos of people on the device, so a photo seen once can be shown
//! offline. A row per person in `person_photos` holds the media type, the size
//! and the file; the image is a private file (mode 0600) in the
//! `person_photos` folder next to the database, as the figure packages are.

use heem_core::ports::PortError;
use rusqlite::{OptionalExtension, params};

use super::place::{PERSON_PHOTOS_FOLDER, is_token};
use super::signed_in_device::{SignedInGeneration, holds_sign_in};
use super::{DeviceStore, now, port_error};

impl DeviceStore {
    /// Keep a person's photo, replacing the one kept before. The photo belongs
    /// to the sign-in `generation`: it is written only when that sign-in is
    /// still the kept one, checked in the same step as the write, so a fetch that
    /// outlived a forget or a server switch cannot bring a photo back. `Ok(false)`
    /// when the sign-in is no longer the one.
    pub async fn keep_person_photo(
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
        let written = self
            .place
            .write_file(PERSON_PHOTOS_FOLDER, &file_name, photo_bytes)
            .await?;
        let file_name = written.file_name().to_owned();
        let replaced = {
            let connection = self.lock()?;
            if !holds_sign_in(&connection, generation)? {
                return Ok(false);
            }
            let replaced: Option<String> = connection
                .query_row(
                    "SELECT file_name FROM person_photos WHERE person_id = ?1",
                    params![person_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(port_error)?;
            written.publish()?;
            connection
                .execute(
                    "INSERT OR REPLACE INTO person_photos \
                     (person_id, content_type, file_name, byte_size, fetched_at_ms) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        person_id,
                        content_type,
                        file_name,
                        i64::try_from(photo_bytes.len()).unwrap_or(i64::MAX),
                        now().0
                    ],
                )
                .map_err(port_error)?;
            replaced
        };
        self.saved().await?;
        // In a browser the new photo has another file. A photo is fetched each
        // time it is asked for, so the old ones would pile up.
        if let Some(replaced) = replaced.filter(|replaced| *replaced != file_name) {
            let _ = self
                .place
                .remove_file(PERSON_PHOTOS_FOLDER, &replaced)
                .await;
        }
        Ok(true)
    }

    /// The kept photo of a person: its media type and bytes. `Ok(None)` when none
    /// is kept; an error when the store could not be read.
    pub async fn kept_person_photo(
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
        let photo_bytes = self
            .place
            .read_file(PERSON_PHOTOS_FOLDER, &file_name)
            .await?;
        Ok(photo_bytes.map(|photo_bytes| (content_type, photo_bytes)))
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
    pub async fn remove_person_photo(&self, person_id: &str) {
        let result = self.lock().and_then(|connection| {
            connection
                .query_row(
                    "DELETE FROM person_photos WHERE person_id = ?1 RETURNING file_name",
                    params![person_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(port_error)
        });
        let result = match result {
            Ok(file_name) => self.saved().await.map(|()| file_name),
            Err(error) => Err(error),
        };
        match result {
            Ok(Some(file_name)) => {
                let _ = self
                    .place
                    .remove_file(PERSON_PHOTOS_FOLDER, &file_name)
                    .await;
            }
            Ok(None) => {}
            Err(error) => eprintln!("heem: person photo {person_id}: {error}"),
        }
    }
}
