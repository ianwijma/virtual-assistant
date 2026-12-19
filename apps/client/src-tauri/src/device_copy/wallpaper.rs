//! The wallpaper gallery of this device, folded from its settings and the
//! `gallery.*` events of the household log.

use heem_core::ports::PortError;
use heem_core::sync::SyncClient;
use heem_core::wallpapers::book::WallpaperBook;
use heem_protocol::admin::SettingOwner;
use heem_protocol::device_copy::{
    DeviceSettingValue, DeviceWallpaper, DeviceWallpaperGallery, DeviceWallpaperPictureRef,
};
use heem_protocol::ids::{DeviceId, GalleryId, LogId, Seq};
use heem_protocol::sync::LogEvent;
use heem_protocol::wallpapers::GALLERY_EVENT_PREFIX;

/// The setting that names the gallery a device or the household shows.
pub const WALLPAPER_SETTING_KEY: &str = "wallpaper_gallery_id";

/// True for a gallery event.
pub fn is_gallery_event(event: &LogEvent) -> bool {
    event.kind.starts_with(GALLERY_EVENT_PREFIX)
}

/// The gallery this device shows: the one its own setting names, else the
/// household's. None when neither names a gallery that exists.
pub fn assigned_gallery(
    settings: &[DeviceSettingValue],
    own_device: Option<&DeviceId>,
    household_events: Vec<LogEvent>,
) -> DeviceWallpaper {
    let named = |owner_is: &dyn Fn(&SettingOwner) -> bool| -> Option<GalleryId> {
        settings
            .iter()
            .find(|setting| {
                setting.setting_key == WALLPAPER_SETTING_KEY && owner_is(&setting.owner)
            })
            .and_then(|setting| setting.value.as_str())
            .filter(|id| !id.is_empty())
            .map(|id| GalleryId(id.to_string()))
    };
    let device_value = own_device.and_then(|own| {
        named(&|owner| matches!(owner, SettingOwner::Device { device } if device == own))
    });
    let household_value = named(&|owner| matches!(owner, SettingOwner::Household));
    let book = WallpaperBook::from_events(household_events);
    let gallery = book
        .gallery_for(device_value.as_ref(), household_value.as_ref())
        .map(|gallery| DeviceWallpaperGallery {
            gallery_id: gallery.gallery_id,
            change_every_minutes: gallery.change_every_minutes,
            pictures: gallery
                .pictures
                .into_iter()
                .map(|picture| DeviceWallpaperPictureRef {
                    picture_id: picture.picture_id,
                })
                .collect(),
        });
    DeviceWallpaper { gallery }
}

/// Read the household log's saved events and fold the assignment.
pub async fn read(
    sync: &SyncClient,
    settings: &[DeviceSettingValue],
    own_device: Option<&DeviceId>,
) -> Result<DeviceWallpaper, PortError> {
    let events = sync.events(&LogId::Household, Seq(0)).await?;
    Ok(assigned_gallery(settings, own_device, events))
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::{Timestamp, Version};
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

    fn events() -> Vec<LogEvent> {
        vec![
            event(
                1,
                "gallery.saved",
                json!({ "gallery_id": "g-house", "gallery_name": "House",
                        "change_every_minutes": 15, "members_may_add": false }),
            ),
            event(
                2,
                "gallery.saved",
                json!({ "gallery_id": "g-tablet", "gallery_name": "Tablet",
                        "change_every_minutes": 5, "members_may_add": false }),
            ),
            event(
                3,
                "gallery.picture_added",
                json!({ "gallery_id": "g-tablet", "picture_id": "pic1",
                        "picture_path": "/wallpapers/pictures/pic1", "added_by": "p1" }),
            ),
        ]
    }

    fn setting(owner: SettingOwner, gallery: &str) -> DeviceSettingValue {
        DeviceSettingValue {
            owner,
            setting_key: WALLPAPER_SETTING_KEY.to_string(),
            value: json!(gallery),
            version: Version(1),
        }
    }

    #[test]
    fn the_gallery_is_the_devices_own_else_the_households_else_none() {
        let me = DeviceId("d1".into());
        let own = setting(SettingOwner::Device { device: me.clone() }, "g-tablet");
        let other = setting(
            SettingOwner::Device {
                device: DeviceId("d2".into()),
            },
            "g-tablet",
        );
        let house = setting(SettingOwner::Household, "g-house");

        let assigned = assigned_gallery(&[house.clone(), own], Some(&me), events());
        let gallery = assigned.gallery.expect("assigned to the device");
        assert_eq!(gallery.gallery_id, GalleryId("g-tablet".into()));
        assert_eq!(gallery.pictures.len(), 1);

        // Another device's assignment does not count: the household default.
        let fallback = assigned_gallery(&[house, other.clone()], Some(&me), events());
        assert_eq!(
            fallback.gallery.expect("household default").gallery_id,
            GalleryId("g-house".into())
        );

        // Nothing assigned to this device or the household.
        assert_eq!(
            assigned_gallery(&[other], Some(&me), events()).gallery,
            None
        );
    }
}
