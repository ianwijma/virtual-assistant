//! Wallpapers: galleries of pictures that household devices show in turn.
//!
//! The admin panel reads and changes the galleries. A picture goes up over HTTP
//! and comes down the same way. The galleries are records of the household log
//! (`gallery.*` events, written by the server only), so every household device can
//! follow them.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::{DeviceId, GalleryId, PersonId, PictureId};

/// The largest picture file the server accepts, in bytes.
pub const WALLPAPER_PICTURE_MAX_BYTES: usize = 20 * 1024 * 1024;

/// The change intervals a gallery can have, in minutes.
pub const WALLPAPER_CHANGE_STEPS_MINUTES: [u32; 8] = [1, 5, 15, 30, 60, 360, 720, 1440];

/// The change interval of a new gallery, in minutes.
pub const WALLPAPER_CHANGE_DEFAULT_MINUTES: u32 = 5;

/// The HTTP path a picture is uploaded to (POST) for a gallery.
pub fn wallpaper_upload_path(gallery_id: &GalleryId) -> String {
    format!("/wallpapers/galleries/{}/pictures", gallery_id.0)
}

/// The HTTP path a picture is downloaded from (GET).
pub fn wallpaper_picture_path(picture_id: &PictureId) -> String {
    format!("/wallpapers/pictures/{}", picture_id.0)
}

/// One picture of a gallery.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperPicture {
    /// The picture's id.
    pub picture_id: PictureId,
    /// The person who added it.
    pub added_by: PersonId,
    /// The HTTP path to download the picture from.
    pub picture_path: String,
}

/// One gallery, as the admin panel shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperGallery {
    /// The gallery's id.
    pub gallery_id: GalleryId,
    /// Its name.
    pub gallery_name: String,
    /// How often the picture changes, in minutes. One of the change steps.
    pub change_every_minutes: u32,
    /// Members may add pictures to it. Admins always may.
    pub members_may_add: bool,
    /// The pictures, in the order they are shown.
    pub pictures: Vec<WallpaperPicture>,
    /// The devices it is assigned to by a device setting.
    pub assigned_device_ids: Vec<DeviceId>,
    /// It is assigned to all household devices by the household setting.
    pub assigned_to_all_household_devices: bool,
}

/// A household device with its name, for choosing where a gallery goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HouseholdDeviceName {
    /// The device.
    pub device_id: DeviceId,
    /// Its name.
    pub device_name: String,
}

/// Admin or member to server: read every gallery.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct WallpaperGalleriesRead {}

impl Message for WallpaperGalleriesRead {
    const TYPE: &'static str = "wallpapers.galleries_read";
}

/// Server to admin or member: every gallery. Answers `wallpapers.galleries_read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperGalleries {
    /// The galleries.
    pub galleries: Vec<WallpaperGallery>,
    /// The household devices a gallery can be assigned to.
    pub household_devices: Vec<HouseholdDeviceName>,
}

impl Message for WallpaperGalleries {
    const TYPE: &'static str = "wallpapers.galleries";
}

/// Admin to server: make a gallery, or change one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperGallerySave {
    /// The gallery to change. Absent to make a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gallery_id: Option<GalleryId>,
    /// Its name.
    pub gallery_name: String,
    /// How often the picture changes, in minutes. One of the change steps.
    pub change_every_minutes: u32,
    /// Members may add pictures to it.
    pub members_may_add: bool,
}

impl Message for WallpaperGallerySave {
    const TYPE: &'static str = "wallpapers.gallery_save";
}

/// Server to admin: the gallery was saved. Answers `wallpapers.gallery_save`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperGallerySaved {
    /// The gallery that was made or changed.
    pub gallery_id: GalleryId,
}

impl Message for WallpaperGallerySaved {
    const TYPE: &'static str = "wallpapers.gallery_saved";
}

/// Admin to server: remove a gallery with its pictures.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperGalleryRemove {
    /// The gallery to remove.
    pub gallery_id: GalleryId,
}

impl Message for WallpaperGalleryRemove {
    const TYPE: &'static str = "wallpapers.gallery_remove";
}

/// Server to admin: the gallery was removed. Answers `wallpapers.gallery_remove`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperGalleryRemoved {
    /// The gallery that was removed.
    pub gallery_id: GalleryId,
}

impl Message for WallpaperGalleryRemoved {
    const TYPE: &'static str = "wallpapers.gallery_removed";
}

/// Admin, or the member who added it, to server: remove a picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperPictureRemove {
    /// The picture to remove.
    pub picture_id: PictureId,
}

impl Message for WallpaperPictureRemove {
    const TYPE: &'static str = "wallpapers.picture_remove";
}

/// Server to the sender: the picture was removed. Answers `wallpapers.picture_remove`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperPictureRemoved {
    /// The picture that was removed.
    pub picture_id: PictureId,
}

impl Message for WallpaperPictureRemoved {
    const TYPE: &'static str = "wallpapers.picture_removed";
}

/// Admin to server: put the pictures of a gallery in this order. Refused with
/// `gallery_changed` when these are not exactly the pictures the gallery has now.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperPicturesReorder {
    /// The gallery.
    pub gallery_id: GalleryId,
    /// Every picture it has, each once, in the order they are to be shown.
    pub picture_ids: Vec<PictureId>,
}

impl Message for WallpaperPicturesReorder {
    const TYPE: &'static str = "wallpapers.pictures_reorder";
}

/// Server to admin: the gallery has this order. Answers `wallpapers.pictures_reorder`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperPicturesReordered {
    /// The gallery.
    pub gallery_id: GalleryId,
    /// Every picture it has, in the order they are shown.
    pub picture_ids: Vec<PictureId>,
}

impl Message for WallpaperPicturesReordered {
    const TYPE: &'static str = "wallpapers.pictures_reordered";
}

/// Admin to server: assign a gallery to a device, or to all household devices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperAssign {
    /// The gallery to assign. Absent to clear the assignment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gallery_id: Option<GalleryId>,
    /// The device to assign it to. Absent for all household devices.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device_id: Option<DeviceId>,
}

impl Message for WallpaperAssign {
    const TYPE: &'static str = "wallpapers.assign";
}

/// Server to admin: the assignment was saved. Answers `wallpapers.assign`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct WallpaperAssigned {}

impl Message for WallpaperAssigned {
    const TYPE: &'static str = "wallpapers.assigned";
}

/// The body of the reply to an upload over HTTP. Not a message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WallpaperPictureAdded {
    /// The picture that was added.
    pub picture: WallpaperPicture,
}

/// One picture of the gallery a device shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceWallpaperPicture {
    /// The picture's id.
    pub picture_id: PictureId,
    /// The HTTP path to download the picture from.
    pub picture_path: String,
}

/// The gallery a device shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceGallery {
    /// The gallery's id.
    pub gallery_id: GalleryId,
    /// How often the picture changes, in minutes.
    pub change_every_minutes: u32,
    /// The pictures, in the order they are shown.
    pub pictures: Vec<DeviceWallpaperPicture>,
}

/// A gallery was made or changed.
pub const GALLERY_SAVED: &str = "gallery.saved";
/// A gallery was removed, with its pictures.
pub const GALLERY_REMOVED: &str = "gallery.removed";
/// A picture was added to a gallery.
pub const GALLERY_PICTURE_ADDED: &str = "gallery.picture_added";
/// A picture was removed from a gallery.
pub const GALLERY_PICTURE_REMOVED: &str = "gallery.picture_removed";
/// The pictures of a gallery were put in another order.
pub const GALLERY_PICTURES_REORDERED: &str = "gallery.pictures_reordered";

/// The prefix of every gallery event kind. Only the server writes these.
pub const GALLERY_EVENT_PREFIX: &str = "gallery.";

/// The record key of a gallery.
pub fn gallery_key(gallery_id: &GalleryId) -> String {
    format!("gallery:{}", gallery_id.0)
}

/// The record key of a picture of a gallery. It starts with the word of the event kind, and
/// cannot equal a gallery's key, as ids have no colon.
pub fn gallery_picture_key(picture_id: &PictureId) -> String {
    format!("gallery:picture:{}", picture_id.0)
}

/// The record key of the order of a gallery's pictures. It is not the gallery's own key, so a
/// new order does not count as a newer version of its name and interval.
pub fn gallery_order_key(gallery_id: &GalleryId) -> String {
    format!("gallery:order:{}", gallery_id.0)
}

/// Whether a record key belongs to gallery events.
pub fn is_gallery_key(record_key: &str) -> bool {
    record_key.starts_with("gallery:")
}

/// Payload of `gallery.saved`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GallerySavedEvent {
    /// The gallery.
    pub gallery_id: GalleryId,
    /// Its name.
    pub gallery_name: String,
    /// How often the picture changes, in minutes.
    pub change_every_minutes: u32,
    /// Members may add pictures to it.
    pub members_may_add: bool,
}

/// Payload of `gallery.removed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GalleryRemovedEvent {
    /// The gallery that was removed.
    pub gallery_id: GalleryId,
}

/// Payload of `gallery.picture_added`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GalleryPictureAddedEvent {
    /// The picture.
    pub picture_id: PictureId,
    /// The gallery it was added to.
    pub gallery_id: GalleryId,
    /// The HTTP path to download the picture from.
    pub picture_path: String,
    /// The person who added it.
    pub added_by: PersonId,
}

/// Payload of `gallery.picture_removed`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GalleryPictureRemovedEvent {
    /// The picture that was removed.
    pub picture_id: PictureId,
    /// The gallery it was in.
    pub gallery_id: GalleryId,
}

/// Payload of `gallery.pictures_reordered`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GalleryPicturesReorderedEvent {
    /// The gallery.
    pub gallery_id: GalleryId,
    /// Every picture it had then, in the order they are shown.
    pub picture_ids: Vec<PictureId>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_carry_the_ids() {
        assert_eq!(
            wallpaper_upload_path(&GalleryId("g1".into())),
            "/wallpapers/galleries/g1/pictures"
        );
        assert_eq!(
            wallpaper_picture_path(&PictureId("p1".into())),
            "/wallpapers/pictures/p1"
        );
    }

    #[test]
    fn record_keys_are_recognised() {
        assert!(is_gallery_key(&gallery_key(&GalleryId("g1".into()))));
        assert!(is_gallery_key(&gallery_picture_key(&PictureId(
            "p1".into()
        ))));
        assert!(is_gallery_key(&gallery_order_key(&GalleryId("g1".into()))));
        assert!(!is_gallery_key("list:g1"));
    }
}
