//! The photos of people on the device: a row per person in `person_photos`,
//! so a photo seen once can be shown offline.

use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{OptionalExtension, params};

use super::DeviceStore;

/// Now, in milliseconds since 1970.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

impl DeviceStore {
    /// Keep a person's photo, replacing the one kept before.
    pub fn keep_person_photo(&self, person_id: &str, content_type: &str, photo_bytes: &[u8]) {
        let result = self.lock().and_then(|connection| {
            connection
                .execute(
                    "INSERT OR REPLACE INTO person_photos \
                     (person_id, content_type, photo_bytes, fetched_at) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![person_id, content_type, photo_bytes, now_ms()],
                )
                .map_err(super::port_error)
        });
        if let Err(error) = result {
            eprintln!("heem: person photo {person_id}: {error}");
        }
    }

    /// The kept photo of a person: its media type and bytes.
    pub fn kept_person_photo(&self, person_id: &str) -> Option<(String, Vec<u8>)> {
        let connection = self
            .lock()
            .inspect_err(|error| eprintln!("heem: person photo {person_id}: {error}"))
            .ok()?;
        connection
            .query_row(
                "SELECT content_type, photo_bytes FROM person_photos WHERE person_id = ?1",
                params![person_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .inspect_err(|error| eprintln!("heem: person photo {person_id}: {error}"))
            .ok()?
    }

    /// Forget a person's kept photo.
    pub fn remove_person_photo(&self, person_id: &str) {
        let result = self.lock().and_then(|connection| {
            connection
                .execute(
                    "DELETE FROM person_photos WHERE person_id = ?1",
                    params![person_id],
                )
                .map_err(super::port_error)
        });
        if let Err(error) = result {
            eprintln!("heem: person photo {person_id}: {error}");
        }
    }
}
