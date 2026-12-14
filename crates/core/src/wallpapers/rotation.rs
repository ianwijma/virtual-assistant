//! The picture a device shows now, and when it changes to the next.

use heem_protocol::ids::{PictureId, Timestamp};
use heem_protocol::wallpapers::DeviceGallery;

const MS_PER_MINUTE: i64 = 60_000;

/// The pictures of a gallery in order, and which one is on show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WallpaperRotation {
    pictures: Vec<PictureId>,
    interval_minutes: u32,
    current_index: usize,
    shown_since: Timestamp,
}

impl WallpaperRotation {
    /// Start at the first picture, shown since `now`.
    pub fn new(pictures: Vec<PictureId>, interval_minutes: u32, now: Timestamp) -> Self {
        Self {
            pictures,
            interval_minutes,
            current_index: 0,
            shown_since: now,
        }
    }

    /// The picture on show. None when the gallery has no pictures.
    pub fn current(&self) -> Option<&PictureId> {
        self.pictures.get(self.current_index)
    }

    /// When the picture on show appeared.
    pub fn shown_since(&self) -> Timestamp {
        self.shown_since
    }

    /// Move to the next picture when the interval has passed since the current one
    /// appeared. It moves one picture at a time, so none is skipped, and wraps from the
    /// last to the first. True when the picture changed.
    pub fn tick(&mut self, now: Timestamp) -> bool {
        if self.pictures.len() < 2 {
            return false;
        }
        let interval_ms = i64::from(self.interval_minutes) * MS_PER_MINUTE;
        if now.0 - self.shown_since.0 < interval_ms {
            return false;
        }
        self.current_index = (self.current_index + 1) % self.pictures.len();
        self.shown_since = now;
        true
    }

    /// Take a new version of the gallery. The picture on show stays when it is still
    /// there, with its time; otherwise the first picture shows from `now`.
    pub fn replace_gallery(&mut self, gallery: &DeviceGallery, now: Timestamp) {
        let new_pictures: Vec<PictureId> = gallery
            .pictures
            .iter()
            .map(|picture| picture.picture_id.clone())
            .collect();
        let kept_index = self
            .current()
            .and_then(|current| new_pictures.iter().position(|id| id == current));
        match kept_index {
            Some(index) => self.current_index = index,
            None => {
                self.current_index = 0;
                self.shown_since = now;
            }
        }
        self.pictures = new_pictures;
        self.interval_minutes = gallery.change_every_minutes;
    }
}

/// The pictures of the old gallery that the new one no longer has: the device
/// drops their cached files.
pub fn pictures_to_drop(old: &[PictureId], new: &[PictureId]) -> Vec<PictureId> {
    old.iter().filter(|id| !new.contains(id)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::GalleryId;
    use heem_protocol::wallpapers::DeviceWallpaperPicture;

    use super::*;
    use crate::fakes::FakeClock;
    use crate::ports::clock::Clock;

    fn id(text: &str) -> PictureId {
        PictureId(text.into())
    }

    fn gallery(ids: &[&str], minutes: u32) -> DeviceGallery {
        DeviceGallery {
            gallery_id: GalleryId("g".into()),
            change_every_minutes: minutes,
            pictures: ids
                .iter()
                .map(|text| DeviceWallpaperPicture {
                    picture_id: id(text),
                    picture_path: format!("/wallpapers/pictures/{text}"),
                })
                .collect(),
        }
    }

    #[test]
    fn changes_after_the_interval_in_order_and_wraps() {
        let clock = FakeClock::new(Timestamp(1_000));
        let mut rotation = WallpaperRotation::new(vec![id("a"), id("b"), id("c")], 5, clock.now());
        assert_eq!(rotation.current(), Some(&id("a")));

        clock.advance(4 * 60_000 + 59_000);
        assert!(!rotation.tick(clock.now()));
        assert_eq!(rotation.current(), Some(&id("a")));

        clock.advance(1_000);
        assert!(rotation.tick(clock.now()));
        assert_eq!(rotation.current(), Some(&id("b")));
        clock.advance(5 * 60_000);
        assert!(rotation.tick(clock.now()));
        assert_eq!(rotation.current(), Some(&id("c")));
        clock.advance(5 * 60_000);
        assert!(rotation.tick(clock.now()));
        assert_eq!(rotation.current(), Some(&id("a")));
    }

    #[test]
    fn a_long_gap_moves_one_picture_only() {
        let clock = FakeClock::new(Timestamp(0));
        let mut rotation = WallpaperRotation::new(vec![id("a"), id("b"), id("c")], 1, clock.now());
        clock.advance(10 * 60_000);
        assert!(rotation.tick(clock.now()));
        assert_eq!(rotation.current(), Some(&id("b")));
        assert!(!rotation.tick(clock.now()));
    }

    #[test]
    fn an_empty_or_single_gallery_never_changes() {
        let mut empty = WallpaperRotation::new(vec![], 1, Timestamp(0));
        assert!(!empty.tick(Timestamp(10 * 60_000)));
        assert_eq!(empty.current(), None);
        let mut single = WallpaperRotation::new(vec![id("a")], 1, Timestamp(0));
        assert!(!single.tick(Timestamp(10 * 60_000)));
        assert_eq!(single.current(), Some(&id("a")));
    }

    #[test]
    fn a_new_gallery_keeps_the_current_picture_when_it_is_still_there() {
        let mut rotation = WallpaperRotation::new(vec![id("a"), id("b")], 1, Timestamp(0));
        assert!(rotation.tick(Timestamp(60_000)));
        rotation.replace_gallery(&gallery(&["x", "b", "y"], 5), Timestamp(90_000));
        assert_eq!(rotation.current(), Some(&id("b")));
        assert_eq!(rotation.shown_since(), Timestamp(60_000));

        rotation.replace_gallery(&gallery(&["x", "y"], 5), Timestamp(100_000));
        assert_eq!(rotation.current(), Some(&id("x")));
        assert_eq!(rotation.shown_since(), Timestamp(100_000));
    }

    #[test]
    fn drops_the_pictures_the_new_gallery_lacks() {
        let dropped = pictures_to_drop(&[id("a"), id("b"), id("c")], &[id("b")]);
        assert_eq!(dropped, vec![id("a"), id("c")]);
    }
}
