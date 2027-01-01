//! The wallpaper tables: `wallpaper_galleries` and `wallpaper_pictures`.

use heem_core::ports::PortError;
use heem_core::ports::event_log::NewEvent;
use heem_core::ports::permission::Role;
use heem_protocol::ids::{DeviceId, GalleryId, LogId, PersonId, PictureId, Timestamp};
use rusqlite::{OptionalExtension, Row, params};

use crate::db::Database;
use crate::db::event_log::append_in;

/// One gallery row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GalleryRow {
    pub gallery_id: GalleryId,
    pub gallery_name: String,
    pub change_every_minutes: u32,
    pub members_may_add: bool,
}

/// One picture row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureRow {
    pub picture_id: PictureId,
    pub gallery_id: GalleryId,
    /// The name of the file in the wallpapers folder.
    pub file_name: String,
    /// The type of the picture: `image/jpeg`, `image/png` or `image/webp`.
    pub media_type: String,
    pub added_by: PersonId,
}

/// What came of putting the pictures of a gallery in an order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReorderOutcome {
    /// The new order is stored and logged.
    Saved,
    /// The gallery had this order already. Nothing was written.
    SameOrder,
    /// These are not exactly the pictures the gallery has now. Nothing was written.
    OtherPictures,
    /// There is no such gallery.
    NoGallery,
}

/// The wallpaper tables.
#[derive(Clone)]
pub struct WallpaperStore {
    db: Database,
}

const GALLERY_COLUMNS: &str = "gallery_id, gallery_name, change_every_minutes, members_may_add";
const PICTURE_COLUMNS: &str = "picture_id, gallery_id, file_name, media_type, added_by_person_id";

fn gallery_from_row(row: &Row<'_>) -> rusqlite::Result<GalleryRow> {
    Ok(GalleryRow {
        gallery_id: GalleryId(row.get(0)?),
        gallery_name: row.get(1)?,
        change_every_minutes: row.get(2)?,
        members_may_add: row.get(3)?,
    })
}

fn picture_from_row(row: &Row<'_>) -> rusqlite::Result<PictureRow> {
    Ok(PictureRow {
        picture_id: PictureId(row.get(0)?),
        gallery_id: GalleryId(row.get(1)?),
        file_name: row.get(2)?,
        media_type: row.get(3)?,
        added_by: PersonId(row.get(4)?),
    })
}

impl WallpaperStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Every gallery, oldest first.
    pub fn galleries(&self) -> Result<Vec<GalleryRow>, PortError> {
        self.db.with(|c| {
            c.prepare(&format!(
                "SELECT {GALLERY_COLUMNS} FROM wallpaper_galleries ORDER BY rowid"
            ))?
            .query_map([], gallery_from_row)?
            .collect()
        })
    }

    /// One gallery.
    pub fn gallery(&self, id: &GalleryId) -> Result<Option<GalleryRow>, PortError> {
        self.db.with(|c| {
            c.query_row(
                &format!("SELECT {GALLERY_COLUMNS} FROM wallpaper_galleries WHERE gallery_id = ?1"),
                [&id.0],
                gallery_from_row,
            )
            .optional()
        })
    }

    /// Add a gallery, and its event to the household log in the same transaction.
    pub fn insert_gallery(
        &self,
        row: &GalleryRow,
        at: Timestamp,
        event: &NewEvent,
    ) -> Result<(), PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            tx.execute(
                "INSERT INTO wallpaper_galleries
                     (gallery_id, gallery_name, change_every_minutes, members_may_add, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    row.gallery_id.0,
                    row.gallery_name,
                    row.change_every_minutes,
                    row.members_may_add,
                    at.0
                ],
            )?;
            append_in(&tx, &LogId::Household, at, event)?;
            tx.commit()
        })
    }

    /// Change a gallery, and log the event in the same transaction. `false` when there is none.
    pub fn update_gallery(
        &self,
        row: &GalleryRow,
        at: Timestamp,
        event: &NewEvent,
    ) -> Result<bool, PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            let changed = tx.execute(
                "UPDATE wallpaper_galleries
                 SET gallery_name = ?2, change_every_minutes = ?3, members_may_add = ?4
                 WHERE gallery_id = ?1",
                params![
                    row.gallery_id.0,
                    row.gallery_name,
                    row.change_every_minutes,
                    row.members_may_add
                ],
            )?;
            if changed == 0 {
                return Ok(false);
            }
            append_in(&tx, &LogId::Household, at, event)?;
            tx.commit()?;
            Ok(true)
        })
    }

    /// Remove a gallery with its pictures, and log the event in the same transaction.
    /// Gives the file names of the pictures. `in_transaction` runs first, in the same
    /// transaction: when anything fails, none of it is kept.
    pub fn delete_gallery(
        &self,
        id: &GalleryId,
        at: Timestamp,
        event: &NewEvent,
        in_transaction: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<()>,
    ) -> Result<Vec<String>, PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            in_transaction(&tx)?;
            let files = tx
                .prepare("SELECT file_name FROM wallpaper_pictures WHERE gallery_id = ?1")?
                .query_map([&id.0], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            tx.execute(
                "DELETE FROM wallpaper_pictures WHERE gallery_id = ?1",
                [&id.0],
            )?;
            tx.execute(
                "DELETE FROM wallpaper_galleries WHERE gallery_id = ?1",
                [&id.0],
            )?;
            append_in(&tx, &LogId::Household, at, event)?;
            tx.commit()?;
            Ok(files)
        })
    }

    /// The pictures of a gallery, in the order they are shown.
    pub fn pictures(&self, gallery: &GalleryId) -> Result<Vec<PictureRow>, PortError> {
        self.db.with(|c| {
            c.prepare(&format!(
                "SELECT {PICTURE_COLUMNS} FROM wallpaper_pictures
                 WHERE gallery_id = ?1 ORDER BY picture_position"
            ))?
            .query_map([&gallery.0], picture_from_row)?
            .collect()
        })
    }

    /// One picture.
    pub fn picture(&self, id: &PictureId) -> Result<Option<PictureRow>, PortError> {
        self.db.with(|c| {
            c.query_row(
                &format!("SELECT {PICTURE_COLUMNS} FROM wallpaper_pictures WHERE picture_id = ?1"),
                [&id.0],
                picture_from_row,
            )
            .optional()
        })
    }

    /// Add a picture after the others, and log the event in the same transaction. `allowed`
    /// judges the gallery as it is in that transaction (`None` when it is gone), with the
    /// role the device `by_device` has in it now (`None` when the device is revoked or signed
    /// out, or its person is gone or is not `row.added_by`); when it says no, nothing is added
    /// and the answer is `false`.
    pub fn insert_picture(
        &self,
        row: &PictureRow,
        by_device: &DeviceId,
        added_at: Timestamp,
        event: &NewEvent,
        allowed: impl FnOnce(Option<Role>, Option<&GalleryRow>) -> bool,
    ) -> Result<bool, PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            let role: Option<String> = tx
                .query_row(
                    "SELECT p.role FROM devices d JOIN people p ON p.person_id = d.person_id
                     WHERE d.device_id = ?1 AND p.person_id = ?2
                       AND d.revoked_at IS NULL AND d.signed_out_at IS NULL
                       AND p.removed_at IS NULL",
                    [&by_device.0, &row.added_by.0],
                    |found| found.get(0),
                )
                .optional()?;
            let role = role.map(|role| {
                if role == "admin" {
                    Role::Admin
                } else {
                    Role::Member
                }
            });
            let gallery = tx
                .query_row(
                    &format!(
                        "SELECT {GALLERY_COLUMNS} FROM wallpaper_galleries WHERE gallery_id = ?1"
                    ),
                    [&row.gallery_id.0],
                    gallery_from_row,
                )
                .optional()?;
            if !allowed(role, gallery.as_ref()) {
                return Ok(false);
            }
            tx.execute(
                "INSERT INTO wallpaper_pictures
                     (picture_id, gallery_id, file_name, media_type, added_by_person_id, added_at,
                      picture_position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6,
                         (SELECT COALESCE(MAX(picture_position), 0) + 1
                          FROM wallpaper_pictures WHERE gallery_id = ?2))",
                params![
                    row.picture_id.0,
                    row.gallery_id.0,
                    row.file_name,
                    row.media_type,
                    row.added_by.0,
                    added_at.0
                ],
            )?;
            append_in(&tx, &LogId::Household, added_at, event)?;
            tx.commit()?;
            Ok(true)
        })
    }

    /// Put the pictures of a gallery in this order, and log the event in the same
    /// transaction. `picture_ids` must be exactly the pictures the gallery has in that
    /// transaction, each once; otherwise nothing changes.
    pub fn reorder_pictures(
        &self,
        gallery: &GalleryId,
        picture_ids: &[PictureId],
        at: Timestamp,
        event: &NewEvent,
    ) -> Result<ReorderOutcome, PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            let exists: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM wallpaper_galleries WHERE gallery_id = ?1)",
                [&gallery.0],
                |row| row.get(0),
            )?;
            if !exists {
                return Ok(ReorderOutcome::NoGallery);
            }
            let current = tx
                .prepare(
                    "SELECT picture_id FROM wallpaper_pictures
                     WHERE gallery_id = ?1 ORDER BY picture_position",
                )?
                .query_map([&gallery.0], |row| row.get(0).map(PictureId))?
                .collect::<rusqlite::Result<Vec<PictureId>>>()?;
            if current == picture_ids {
                return Ok(ReorderOutcome::SameOrder);
            }
            // Sorted lists are equal only when each picture is in both equally often.
            let sorted = |ids: &[PictureId]| {
                let mut ids: Vec<String> = ids.iter().map(|id| id.0.clone()).collect();
                ids.sort_unstable();
                ids
            };
            if sorted(&current) != sorted(picture_ids) {
                return Ok(ReorderOutcome::OtherPictures);
            }
            {
                // Each picture goes after all the others in turn, so every number is new and
                // no two rows share one midway.
                let mut move_last = tx.prepare(
                    "UPDATE wallpaper_pictures
                     SET picture_position =
                         (SELECT MAX(picture_position) + 1
                          FROM wallpaper_pictures WHERE gallery_id = ?1)
                     WHERE gallery_id = ?1 AND picture_id = ?2",
                )?;
                for picture_id in picture_ids {
                    move_last.execute([&gallery.0, &picture_id.0])?;
                }
            }
            append_in(&tx, &LogId::Household, at, event)?;
            tx.commit()?;
            Ok(ReorderOutcome::Saved)
        })
    }

    /// Remove a picture, and log the event in the same transaction.
    pub fn delete_picture(
        &self,
        id: &PictureId,
        at: Timestamp,
        event: &NewEvent,
    ) -> Result<(), PortError> {
        self.db.with(|c| {
            let tx = c.transaction()?;
            tx.execute(
                "DELETE FROM wallpaper_pictures WHERE picture_id = ?1",
                [&id.0],
            )?;
            append_in(&tx, &LogId::Household, at, event)?;
            tx.commit()
        })
    }
}
