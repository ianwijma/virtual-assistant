//! Wallpapers through the real database: scaling, who may add and remove, and which
//! gallery a device shows.

use std::sync::Arc;

use futures::executor::block_on;
use heem_core::fakes::FakeClock;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::MessageId;
use heem_protocol::ids::{DeviceId, GalleryId, PictureId, Timestamp};
use heem_protocol::people::Role;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::DeviceKind;
use heem_protocol::wallpapers::{WallpaperAssign, WallpaperGallerySave, WallpaperPictureRemove};
use image::{ImageFormat, RgbImage};

use super::service::AddError;
use super::{ScaleError, WallpaperService, scale_picture};
use crate::access_log::AccessLog;
use crate::connection::Registry;
use crate::db::Database;
use crate::identity::{Identity, NewDevice};
use crate::settings::{DeviceAccessOwners, SettingsService};

struct World {
    service: WallpaperService,
    identity: Identity,
    admin: Actor,
    member: Actor,
    other_member: Actor,
    guest: Actor,
    _folder: tempfile::TempDir,
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    RgbImage::new(width, height)
        .write_to(&mut bytes, ImageFormat::Png)
        .unwrap();
    bytes.into_inner()
}

fn world() -> World {
    let db = Database::open_in_memory().unwrap();
    let clock = Arc::new(FakeClock::new(Timestamp(1000)));
    let identity = Identity::new(db.clone(), clock.clone());
    let event_log = Arc::new(crate::db::event_log::SqliteEventLog::new(
        db.clone(),
        Arc::new(identity.clone()),
        clock.clone(),
    ));
    let settings = Arc::new(SettingsService::new(
        db.clone(),
        event_log,
        clock.clone(),
        Arc::new(DeviceAccessOwners::new(Arc::new(identity.clone()))),
    ));
    let folder = tempfile::tempdir().unwrap();
    let service = WallpaperService::new(
        db.clone(),
        identity.clone(),
        settings,
        Arc::new(Registry::new()),
        AccessLog::new(db, clock.clone()),
        clock,
        folder.path().to_path_buf(),
    );
    let admin = identity
        .create_first_admin("admin@example.org")
        .unwrap()
        .unwrap();
    let member = identity
        .invite_person("member@example.org", Role::Member)
        .unwrap();
    let other = identity
        .invite_person("other@example.org", Role::Member)
        .unwrap();
    let actor = |person: &heem_protocol::ids::PersonId, device: &str| {
        identity
            .actor(&DeviceId(device.to_string()), Some(person))
            .unwrap()
    };
    World {
        admin: actor(&admin.id, "admin-phone"),
        member: actor(&member.id, "member-phone"),
        other_member: actor(&other.id, "other-phone"),
        guest: Actor {
            device: DeviceId("guest".to_string()),
            person: None,
            role: None,
        },
        service,
        identity,
        _folder: folder,
    }
}

impl World {
    fn household_device(&self, id: &str) -> DeviceId {
        let device = DeviceId(id.to_string());
        self.identity
            .register_device(NewDevice {
                id: device.clone(),
                kind: DeviceKind::Household,
                person: None,
                name: id.to_string(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap();
        device
    }

    async fn send<M: heem_protocol::Message>(&self, actor: &Actor, message: &M) {
        let envelope = Envelope::new(MessageId(1), message).unwrap();
        assert!(self.service.handle(actor, &envelope).await.unwrap());
    }

    async fn gallery(&self, name: &str, members_may_add: bool) -> GalleryId {
        self.send(
            &self.admin,
            &WallpaperGallerySave {
                gallery_id: None,
                gallery_name: name.to_string(),
                change_every_minutes: 5,
                members_may_add,
            },
        )
        .await;
        self.service
            .galleries()
            .unwrap()
            .galleries
            .into_iter()
            .find(|gallery| gallery.gallery_name == name)
            .unwrap()
            .gallery_id
    }
}

#[test]
fn a_large_png_is_scaled_to_fit_and_kept_as_jpeg() {
    let scaled = scale_picture(&png(4000, 3000)).unwrap();
    assert_eq!((scaled.width_px, scaled.height_px), (2560, 1920));
    assert_eq!(
        image::guess_format(&scaled.jpeg_bytes).unwrap(),
        ImageFormat::Jpeg
    );
    let small = scale_picture(&png(100, 50)).unwrap();
    assert_eq!((small.width_px, small.height_px), (100, 50));
    assert_eq!(
        scale_picture(b"not a picture").unwrap_err(),
        ScaleError::Unsupported
    );
}

#[test]
fn members_add_only_where_the_gallery_allows_and_guests_never() {
    block_on(async {
        let w = world();
        let closed = w.gallery("Closed", false).await;
        let open = w.gallery("Open", true).await;
        let file = png(64, 64);
        assert!(matches!(
            w.service.add_picture(&w.member, &closed, &file),
            Err(AddError::Forbidden)
        ));
        assert!(w.service.add_picture(&w.member, &open, &file).is_ok());
        assert!(w.service.add_picture(&w.admin, &closed, &file).is_ok());
        assert!(matches!(
            w.service.add_picture(&w.guest, &open, &file),
            Err(AddError::Forbidden)
        ));
    });
}

#[test]
fn a_member_removes_only_their_own_picture() {
    block_on(async {
        let w = world();
        let open = w.gallery("Open", true).await;
        let file = png(64, 64);
        let mine = w.service.add_picture(&w.member, &open, &file).unwrap();
        let theirs = w
            .service
            .add_picture(&w.other_member, &open, &file)
            .unwrap();
        let pictures = |w: &World| {
            w.service.galleries().unwrap().galleries[0]
                .pictures
                .iter()
                .map(|picture| picture.picture_id.clone())
                .collect::<Vec<PictureId>>()
        };
        w.send(
            &w.member,
            &WallpaperPictureRemove {
                picture_id: theirs.picture_id.clone(),
            },
        )
        .await;
        assert_eq!(pictures(&w).len(), 2);
        w.send(
            &w.member,
            &WallpaperPictureRemove {
                picture_id: mine.picture_id.clone(),
            },
        )
        .await;
        assert_eq!(pictures(&w), vec![theirs.picture_id.clone()]);
        w.send(
            &w.admin,
            &WallpaperPictureRemove {
                picture_id: theirs.picture_id,
            },
        )
        .await;
        assert!(pictures(&w).is_empty());
    });
}

#[test]
fn the_devices_own_gallery_beats_the_household_one() {
    block_on(async {
        let w = world();
        let for_all = w.gallery("All", false).await;
        let for_kitchen = w.gallery("Kitchen", false).await;
        let kitchen = w.household_device("kitchen");
        let hall = w.household_device("hall");
        w.send(
            &w.admin,
            &WallpaperAssign {
                gallery_id: Some(for_all.clone()),
                device_id: None,
            },
        )
        .await;
        w.send(
            &w.admin,
            &WallpaperAssign {
                gallery_id: Some(for_kitchen.clone()),
                device_id: Some(kitchen.clone()),
            },
        )
        .await;
        let shown = |device: &DeviceId| {
            w.service
                .gallery_for_device(device)
                .unwrap()
                .map(|gallery| gallery.gallery_id)
        };
        assert_eq!(shown(&kitchen), Some(for_kitchen.clone()));
        assert_eq!(shown(&hall), Some(for_all));
        // A member may not assign.
        w.send(
            &w.member,
            &WallpaperAssign {
                gallery_id: None,
                device_id: None,
            },
        )
        .await;
        assert!(shown(&hall).is_some());
        // Clearing the device's own assignment returns it to the household's.
        w.send(
            &w.admin,
            &WallpaperAssign {
                gallery_id: None,
                device_id: Some(kitchen.clone()),
            },
        )
        .await;
        assert_ne!(shown(&kitchen), Some(for_kitchen));
        assert!(shown(&kitchen).is_some());
    });
}
