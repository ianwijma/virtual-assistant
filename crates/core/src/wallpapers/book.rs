//! The galleries of the household, folded from the `gallery.*` events of its log.

use std::collections::HashMap;

use heem_protocol::ids::{GalleryId, PictureId};
use heem_protocol::sync::LogEvent;
use heem_protocol::wallpapers::{
    DeviceGallery, DeviceWallpaperPicture, GALLERY_PICTURE_ADDED, GALLERY_PICTURE_REMOVED,
    GALLERY_PICTURES_REORDERED, GALLERY_REMOVED, GALLERY_SAVED, GalleryPictureAddedEvent,
    GalleryPictureRemovedEvent, GalleryPicturesReorderedEvent, GalleryRemovedEvent,
    GallerySavedEvent,
};

/// The galleries of the household log, with their pictures in the order they are shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WallpaperBook {
    galleries: Vec<DeviceGallery>,
}

impl WallpaperBook {
    /// The book of these events, which are in log order.
    pub fn from_events(events: impl IntoIterator<Item = LogEvent>) -> Self {
        let mut book = Self::default();
        for event in events {
            book.apply(&event);
        }
        book
    }

    /// Take one more event into the book. Other kinds and broken payloads are ignored.
    pub fn apply(&mut self, event: &LogEvent) {
        match event.kind.as_str() {
            GALLERY_SAVED => {
                let Ok(saved) = serde_json::from_value::<GallerySavedEvent>(event.data.clone())
                else {
                    return;
                };
                match self.gallery_mut(&saved.gallery_id) {
                    Some(gallery) => gallery.change_every_minutes = saved.change_every_minutes,
                    None => self.galleries.push(DeviceGallery {
                        gallery_id: saved.gallery_id,
                        change_every_minutes: saved.change_every_minutes,
                        pictures: Vec::new(),
                    }),
                }
            }
            GALLERY_REMOVED => {
                if let Ok(removed) =
                    serde_json::from_value::<GalleryRemovedEvent>(event.data.clone())
                {
                    self.galleries
                        .retain(|gallery| gallery.gallery_id != removed.gallery_id);
                }
            }
            GALLERY_PICTURE_ADDED => {
                let Ok(added) =
                    serde_json::from_value::<GalleryPictureAddedEvent>(event.data.clone())
                else {
                    return;
                };
                let Some(gallery) = self.gallery_mut(&added.gallery_id) else {
                    return;
                };
                if gallery
                    .pictures
                    .iter()
                    .all(|picture| picture.picture_id != added.picture_id)
                {
                    gallery.pictures.push(DeviceWallpaperPicture {
                        picture_id: added.picture_id,
                        picture_path: added.picture_path,
                    });
                }
            }
            GALLERY_PICTURE_REMOVED => {
                let Ok(removed) =
                    serde_json::from_value::<GalleryPictureRemovedEvent>(event.data.clone())
                else {
                    return;
                };
                if let Some(gallery) = self.gallery_mut(&removed.gallery_id) {
                    gallery
                        .pictures
                        .retain(|picture| picture.picture_id != removed.picture_id);
                }
            }
            GALLERY_PICTURES_REORDERED => {
                let Ok(reordered) =
                    serde_json::from_value::<GalleryPicturesReorderedEvent>(event.data.clone())
                else {
                    return;
                };
                if let Some(gallery) = self.gallery_mut(&reordered.gallery_id) {
                    // The event names every picture the gallery has at this point of the log.
                    let places: HashMap<&PictureId, usize> = reordered
                        .picture_ids
                        .iter()
                        .enumerate()
                        .map(|(place, picture_id)| (picture_id, place))
                        .collect();
                    gallery.pictures.sort_by_key(|picture| {
                        places
                            .get(&picture.picture_id)
                            .copied()
                            .unwrap_or(usize::MAX)
                    });
                }
            }
            _ => {}
        }
    }

    fn gallery_mut(&mut self, id: &GalleryId) -> Option<&mut DeviceGallery> {
        self.galleries
            .iter_mut()
            .find(|gallery| &gallery.gallery_id == id)
    }

    /// The gallery a device shows: the one its own setting names, else the one the
    /// household setting names. A value that names a gallery that does not exist counts as
    /// no value. `None` when no value names a gallery.
    pub fn gallery_for(
        &self,
        device_value: Option<&GalleryId>,
        household_value: Option<&GalleryId>,
    ) -> Option<DeviceGallery> {
        let existing = |wanted: Option<&GalleryId>| {
            let wanted = wanted?;
            self.galleries
                .iter()
                .find(|gallery| &gallery.gallery_id == wanted)
                .cloned()
        };
        existing(device_value).or_else(|| existing(household_value))
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::{Seq, Timestamp};
    use serde_json::json;

    use super::*;

    fn event(seq: u64, kind: &str, data: serde_json::Value) -> LogEvent {
        LogEvent {
            seq: Seq(seq),
            kind: kind.to_string(),
            record_key: None,
            by: None,
            at: Timestamp(0),
            data,
        }
    }

    fn saved(seq: u64, gallery: &str, minutes: u32) -> LogEvent {
        event(
            seq,
            GALLERY_SAVED,
            json!({ "gallery_id": gallery, "gallery_name": gallery,
                    "change_every_minutes": minutes, "members_may_add": false }),
        )
    }

    fn added(seq: u64, gallery: &str, picture: &str) -> LogEvent {
        event(
            seq,
            GALLERY_PICTURE_ADDED,
            json!({ "picture_id": picture, "gallery_id": gallery,
                    "picture_path": format!("/wallpapers/pictures/{picture}"),
                    "added_by": "ann" }),
        )
    }

    fn id(text: &str) -> GalleryId {
        GalleryId(text.to_string())
    }

    #[test]
    fn pictures_keep_log_order_and_the_device_value_wins() {
        let book = WallpaperBook::from_events([
            saved(1, "a", 1),
            saved(2, "b", 15),
            added(3, "a", "p1"),
            added(4, "a", "p2"),
            added(5, "b", "p3"),
        ]);
        let a = book.gallery_for(Some(&id("a")), Some(&id("b"))).unwrap();
        assert_eq!(a.change_every_minutes, 1);
        let ids: Vec<_> = a.pictures.iter().map(|p| p.picture_id.0.as_str()).collect();
        assert_eq!(ids, ["p1", "p2"]);
        let b = book.gallery_for(None, Some(&id("b"))).unwrap();
        assert_eq!(b.pictures.len(), 1);
        assert_eq!(book.gallery_for(None, None), None);
    }

    #[test]
    fn a_new_order_is_followed_and_so_is_what_comes_after_it() {
        let shown = |book: &WallpaperBook| -> Vec<String> {
            book.gallery_for(Some(&id("a")), None)
                .unwrap()
                .pictures
                .into_iter()
                .map(|picture| picture.picture_id.0)
                .collect()
        };
        let mut book = WallpaperBook::from_events([
            saved(1, "a", 1),
            added(2, "a", "p1"),
            added(3, "a", "p2"),
            added(4, "a", "p3"),
            event(
                5,
                GALLERY_PICTURES_REORDERED,
                json!({ "gallery_id": "a", "picture_ids": ["p3", "p1", "p2"] }),
            ),
        ]);
        assert_eq!(shown(&book), ["p3", "p1", "p2"]);
        book.apply(&added(6, "a", "p4"));
        book.apply(&event(
            7,
            GALLERY_PICTURE_REMOVED,
            json!({ "picture_id": "p1", "gallery_id": "a" }),
        ));
        assert_eq!(shown(&book), ["p3", "p2", "p4"]);
    }

    #[test]
    fn a_value_naming_a_missing_gallery_counts_as_no_value() {
        let book = WallpaperBook::from_events([saved(1, "b", 15)]);
        // The device value is gone: the household value applies.
        let shown = book.gallery_for(Some(&id("gone")), Some(&id("b"))).unwrap();
        assert_eq!(shown.gallery_id, id("b"));
        // A household value that is gone: nothing is shown.
        assert_eq!(book.gallery_for(None, Some(&id("gone"))), None);
        assert_eq!(book.gallery_for(Some(&id("gone")), Some(&id("gone"))), None);
    }

    #[test]
    fn removals_and_changes_are_followed() {
        let mut book = WallpaperBook::from_events([
            saved(1, "a", 1),
            added(2, "a", "p1"),
            added(3, "a", "p2"),
            event(
                4,
                GALLERY_PICTURE_REMOVED,
                json!({ "picture_id": "p1", "gallery_id": "a" }),
            ),
            saved(5, "a", 30),
        ]);
        let gallery = book.gallery_for(Some(&id("a")), None).unwrap();
        assert_eq!(gallery.change_every_minutes, 30);
        assert_eq!(gallery.pictures.len(), 1);
        book.apply(&event(6, GALLERY_REMOVED, json!({ "gallery_id": "a" })));
        assert_eq!(book.gallery_for(Some(&id("a")), None), None);
    }
}
