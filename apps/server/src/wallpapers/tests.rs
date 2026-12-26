//! Wallpapers through the real database: scaling, who may add and remove, and which
//! gallery a device shows.

use std::sync::Arc;

use futures::executor::block_on;
use heem_core::fakes::FakeClock;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::MessageId;
use heem_protocol::ids::LogId;
use heem_protocol::ids::{DeviceId, GalleryId, PictureId, Timestamp};
use heem_protocol::people::Role;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::DeviceKind;
use heem_protocol::wallpapers::{
    WallpaperAssign, WallpaperGalleryRemove, WallpaperGallerySave, WallpaperPictureRemove,
    WallpaperPicturesReorder,
};
use tokio::sync::mpsc::unbounded_channel;

use super::WallpaperService;
use heem_core::settings::SettingOwner;

use super::service::{AddError, may_add};
use super::store::GalleryRow;
use crate::access_log::AccessLog;
use crate::connection::{Command, Registry};
use crate::db::Database;
use crate::identity::{Identity, NewDevice};
use crate::settings::{DeviceAccessOwners, SettingsService};

struct World {
    service: WallpaperService,
    identity: Identity,
    registry: Arc<Registry>,
    admin: Actor,
    member: Actor,
    other_member: Actor,
    guest: Actor,
    db: Database,
    settings: Arc<SettingsService>,
    event_log: Arc<crate::db::event_log::SqliteEventLog>,
    _folder: tempfile::TempDir,
}

/// The start of a PNG file. The server keeps the bytes as they are and never decodes them.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x40\0\0\0\x40\x08\x02\0\0\0";
const PNG_TYPE: Option<&str> = Some("image/png");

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
        event_log.clone(),
        clock.clone(),
        Arc::new(DeviceAccessOwners::new(Arc::new(identity.clone()))),
    ));
    let folder = tempfile::tempdir().unwrap();
    let db_handle = db.clone();
    let registry = Arc::new(Registry::new());
    let service = WallpaperService::new(
        db.clone(),
        identity.clone(),
        settings.clone(),
        registry.clone(),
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
            .register_device(NewDevice {
                id: DeviceId(device.to_string()),
                kind: DeviceKind::Personal,
                person: Some(person.clone()),
                name: device.to_string(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap();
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
        registry,
        db: db_handle,
        settings,
        event_log,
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

    /// Send a message and give the answer.
    async fn ask<M: heem_protocol::Message>(&self, actor: &Actor, message: &M) -> Envelope {
        let (commands, mut replies) = unbounded_channel();
        let connection = self.registry.register(commands);
        self.registry.set_device(connection, actor.device.clone());
        self.send(actor, message).await;
        self.registry.remove(connection, |_| {});
        loop {
            // A change also wakes the connection, before its answer.
            if let Command::Send(reply) = replies.try_recv().unwrap() {
                return reply;
            }
        }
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
fn a_picture_is_kept_as_uploaded_and_only_three_types_are_accepted() {
    block_on(async {
        let w = world();
        let open = w.gallery("Open", true).await;
        let added = w
            .service
            .add_picture(&w.admin, &open, Some("image/png; charset=binary"), PNG)
            .unwrap();
        let id = PictureId(added.picture_id.0);
        let (media_type, bytes) = w.service.picture_file(&id).unwrap().unwrap();
        assert_eq!(media_type, "image/png");
        assert_eq!(bytes, PNG);
        for refused in [None, Some("image/gif"), Some("text/plain")] {
            assert!(matches!(
                w.service.add_picture(&w.admin, &open, refused, PNG),
                Err(AddError::Unsupported)
            ));
        }
    });
}

#[test]
fn an_empty_upload_is_refused() {
    block_on(async {
        let w = world();
        let open = w.gallery("Open", true).await;
        assert!(matches!(
            w.service.add_picture(&w.admin, &open, PNG_TYPE, b""),
            Err(AddError::Empty)
        ));
        assert!(
            w.service.galleries().unwrap().galleries[0]
                .pictures
                .is_empty()
        );
    });
}

#[test]
fn the_permission_to_add_is_judged_on_the_gallery_as_it_is_at_the_insert() {
    let gallery = |members_may_add| GalleryRow {
        gallery_id: GalleryId("g".to_string()),
        gallery_name: "g".to_string(),
        change_every_minutes: 5,
        members_may_add,
    };
    use heem_core::ports::permission::Role as CheckRole;
    assert!(may_add(Some(CheckRole::Member), Some(&gallery(true))));
    // Closed to members since the first check.
    assert!(!may_add(Some(CheckRole::Member), Some(&gallery(false))));
    // Removed since the first check.
    assert!(!may_add(Some(CheckRole::Admin), None));
    assert!(may_add(Some(CheckRole::Admin), Some(&gallery(false))));
    assert!(!may_add(None, Some(&gallery(true))));
}

#[test]
fn removing_a_gallery_clears_what_points_at_it_and_a_missing_gallery_counts_as_none() {
    block_on(async {
        let w = world();
        let for_all = w.gallery("All", false).await;
        let for_kitchen = w.gallery("Kitchen", false).await;
        let kitchen = w.household_device("kitchen");
        for (gallery, device) in [(&for_all, None), (&for_kitchen, Some(kitchen.clone()))] {
            w.send(
                &w.admin,
                &WallpaperAssign {
                    gallery_id: Some(gallery.clone()),
                    device_id: device,
                },
            )
            .await;
        }
        let device_owner = SettingOwner::Device(kitchen.clone());
        let value = |owner: &SettingOwner| {
            w.settings
                .values()
                .value(owner, "wallpaper_gallery_id")
                .unwrap()
        };
        w.send(
            &w.admin,
            &WallpaperGalleryRemove {
                gallery_id: for_kitchen.clone(),
            },
        )
        .await;
        assert_eq!(value(&device_owner), None);
        assert!(value(&SettingOwner::Household).is_some());
        // The clear is in the audit log, and it cannot be undone: the gallery is gone.
        let cleared = w
            .settings
            .audit()
            .list(&crate::audit::AuditFilter {
                setting_key: Some("wallpaper_gallery_id".to_string()),
                ..crate::audit::AuditFilter::default()
            })
            .unwrap()
            .into_iter()
            .find(|entry| entry.owner == device_owner && entry.new_value.is_null())
            .unwrap();
        assert!(!cleared.undoable);
        assert!(cleared.not_undoable_reason.is_some());
        assert!(matches!(
            w.settings.undo(&w.admin, cleared.setting_change_id).await,
            Err(crate::settings::UndoError::NotUndoable(_))
        ));
        assert!(
            household_events(&w)
                .iter()
                .any(|kind| kind == "setting.changed")
        );
        // An undo, or any other path, may put a gallery that is gone back on the device.
        w.settings
            .values()
            .put_value(
                &device_owner,
                "wallpaper_gallery_id",
                &serde_json::json!(for_kitchen.0),
            )
            .unwrap();
        let listed = w.service.galleries().unwrap();
        assert_eq!(listed.galleries.len(), 1);
        assert!(listed.galleries[0].assigned_device_ids.is_empty());
        assert!(listed.galleries[0].assigned_to_all_household_devices);
    });
}

#[test]
fn removing_a_gallery_leaves_a_device_that_was_moved_to_another_gallery() {
    block_on(async {
        let w = world();
        let old = w.gallery("Old", false).await;
        let new = w.gallery("New", false).await;
        let kitchen = w.household_device("kitchen");
        let owner = SettingOwner::Device(kitchen.clone());
        w.send(
            &w.admin,
            &WallpaperAssign {
                gallery_id: Some(old.clone()),
                device_id: Some(kitchen.clone()),
            },
        )
        .await;
        w.send(
            &w.admin,
            &WallpaperAssign {
                gallery_id: Some(new.clone()),
                device_id: Some(kitchen),
            },
        )
        .await;
        w.send(&w.admin, &WallpaperGalleryRemove { gallery_id: old })
            .await;
        let value = w
            .settings
            .values()
            .value(&owner, "wallpaper_gallery_id")
            .unwrap();
        assert_eq!(value, Some(serde_json::json!(new.0)));
    });
}

#[test]
fn a_revoked_device_cannot_add_a_picture() {
    block_on(async {
        let w = world();
        let open = w.gallery("Open", true).await;
        assert!(w.identity.revoke_device(&w.member.device).unwrap());
        assert!(matches!(
            w.service.add_picture(&w.member, &open, PNG_TYPE, PNG),
            Err(AddError::Forbidden)
        ));
        assert!(
            w.service.galleries().unwrap().galleries[0]
                .pictures
                .is_empty()
        );
    });
}

#[test]
fn pictures_are_listed_in_the_order_they_were_added() {
    block_on(async {
        let w = world();
        let open = w.gallery("Open", true).await;
        let added: Vec<PictureId> = (0..5)
            .map(|_| {
                w.service
                    .add_picture(&w.admin, &open, PNG_TYPE, PNG)
                    .unwrap()
                    .picture_id
            })
            .collect();
        let listed: Vec<PictureId> = w.service.galleries().unwrap().galleries[0]
            .pictures
            .iter()
            .map(|picture| picture.picture_id.clone())
            .collect();
        assert_eq!(listed, added);
    });
}

#[test]
fn an_admin_puts_exactly_the_pictures_of_a_gallery_in_order() {
    block_on(async {
        let w = world();
        let open = w.gallery("Open", true).await;
        let other = w.gallery("Other", true).await;
        let add = |gallery: &GalleryId| {
            w.service
                .add_picture(&w.admin, gallery, PNG_TYPE, PNG)
                .unwrap()
                .picture_id
        };
        let (a, b, c) = (add(&open), add(&open), add(&open));
        let elsewhere = add(&other);
        let order = |ids: &[&PictureId]| WallpaperPicturesReorder {
            gallery_id: open.clone(),
            picture_ids: ids.iter().map(|id| (*id).clone()).collect(),
        };
        let listed = || -> Vec<PictureId> {
            w.service.galleries().unwrap().galleries[0]
                .pictures
                .iter()
                .map(|picture| picture.picture_id.clone())
                .collect()
        };
        let reorders = || {
            household_events(&w)
                .iter()
                .filter(|kind| *kind == "gallery.pictures_reordered")
                .count()
        };

        let reply = w.ask(&w.admin, &order(&[&c, &a, &b])).await;
        assert_eq!(reply.kind, "wallpapers.pictures_reordered");
        assert_eq!(listed(), [c.clone(), a.clone(), b.clone()]);
        assert_eq!(reorders(), 1);
        // The same order again is answered, and not logged.
        let reply = w.ask(&w.admin, &order(&[&c, &a, &b])).await;
        assert_eq!(reply.kind, "wallpapers.pictures_reordered");
        assert_eq!(reorders(), 1);

        // One missing, one twice, one twice in place of another, one of another gallery.
        for wrong in [
            order(&[&a, &b]),
            order(&[&a, &b, &c, &c]),
            order(&[&a, &b, &b]),
            order(&[&a, &b, &elsewhere]),
        ] {
            let reply = w.ask(&w.admin, &wrong).await;
            assert_eq!(reply.kind, "admin.refused");
            assert_eq!(reply.body["reason"], "gallery_changed");
        }
        let gone = WallpaperPicturesReorder {
            gallery_id: GalleryId("gone".to_string()),
            picture_ids: vec![],
        };
        let reply = w.ask(&w.admin, &gone).await;
        assert_eq!(reply.body["reason"], "not_found");
        let reply = w.ask(&w.member, &order(&[&a, &b, &c])).await;
        assert_eq!(reply.kind, "permission.denied");
        assert_eq!(listed(), [c.clone(), a.clone(), b.clone()]);
        assert_eq!(reorders(), 1);

        // A picture added later goes after the others.
        let d = add(&open);
        assert_eq!(listed(), [c, a, b, d]);
    });
}

#[test]
fn pictures_stored_before_the_order_migration_keep_their_order() {
    let mut c = rusqlite::Connection::open_in_memory().unwrap();
    crate::db::MIGRATIONS.to_version(&mut c, 59).unwrap();
    c.execute_batch(
        "INSERT INTO wallpaper_galleries (gallery_id, gallery_name, created_at)
             VALUES ('g1', 'One', 1), ('g2', 'Two', 1);
         INSERT INTO wallpaper_pictures
             (picture_id, gallery_id, file_name, media_type, added_by_person_id, added_at)
             VALUES ('z', 'g1', 'z.png', 'image/png', 'ann', 1),
                    ('other', 'g2', 'other.png', 'image/png', 'ann', 1),
                    ('m', 'g1', 'm.png', 'image/png', 'ann', 1),
                    ('a', 'g1', 'a.png', 'image/png', 'ann', 1);",
    )
    .unwrap();
    crate::db::MIGRATIONS.to_latest(&mut c).unwrap();
    let kept: Vec<String> = c
        .prepare(
            "SELECT picture_id FROM wallpaper_pictures
             WHERE gallery_id = 'g1' ORDER BY picture_position",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(kept, ["z", "m", "a"]);
}

#[test]
fn members_add_only_where_the_gallery_allows_and_guests_never() {
    block_on(async {
        let w = world();
        let closed = w.gallery("Closed", false).await;
        let open = w.gallery("Open", true).await;
        let file = PNG;
        assert!(matches!(
            w.service.add_picture(&w.member, &closed, PNG_TYPE, file),
            Err(AddError::Forbidden)
        ));
        assert!(
            w.service
                .add_picture(&w.member, &open, PNG_TYPE, file)
                .is_ok()
        );
        assert!(
            w.service
                .add_picture(&w.admin, &closed, PNG_TYPE, file)
                .is_ok()
        );
        assert!(matches!(
            w.service.add_picture(&w.guest, &open, PNG_TYPE, file),
            Err(AddError::Forbidden)
        ));
    });
}

#[test]
fn a_member_removes_only_their_own_picture() {
    block_on(async {
        let w = world();
        let open = w.gallery("Open", true).await;
        let mine = w
            .service
            .add_picture(&w.member, &open, PNG_TYPE, PNG)
            .unwrap();
        let theirs = w
            .service
            .add_picture(&w.other_member, &open, PNG_TYPE, PNG)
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
fn assignment_is_per_device_or_for_all_household_devices_and_only_by_an_admin() {
    block_on(async {
        let w = world();
        let for_all = w.gallery("All", false).await;
        let for_kitchen = w.gallery("Kitchen", false).await;
        let kitchen = w.household_device("kitchen");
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
        let listed = |w: &World, id: &GalleryId| {
            w.service
                .galleries()
                .unwrap()
                .galleries
                .into_iter()
                .find(|gallery| &gallery.gallery_id == id)
                .unwrap()
        };
        assert!(listed(&w, &for_all).assigned_to_all_household_devices);
        assert_eq!(listed(&w, &for_kitchen).assigned_device_ids, vec![kitchen]);
        // A member may not assign.
        w.send(
            &w.member,
            &WallpaperAssign {
                gallery_id: None,
                device_id: None,
            },
        )
        .await;
        assert!(listed(&w, &for_all).assigned_to_all_household_devices);
    });
}

#[test]
fn a_member_cannot_assign_a_gallery_to_their_own_device_through_a_setting_write() {
    block_on(async {
        let w = world();
        let gallery = w.gallery("Mine", false).await;
        let write = |gallery: &GalleryId| crate::settings::SettingWrite {
            change: heem_protocol::ids::ChangeId("c1".to_string()),
            owner: SettingOwner::Device(w.member.device.clone()),
            setting_key: "wallpaper_gallery_id".to_string(),
            value: serde_json::json!(gallery.0),
            based_on: None,
        };
        let outcome = w
            .settings
            .save(&w.member, vec![write(&gallery)])
            .await
            .unwrap();
        assert_eq!(outcome.denied.len(), 1);
        assert!(outcome.applied.is_empty());
        // Not even an admin, for a personal device.
        let outcome = w
            .settings
            .save(&w.admin, vec![write(&gallery)])
            .await
            .unwrap();
        assert_eq!(outcome.denied.len(), 1);
    });
}

#[test]
fn undoing_a_move_is_refused_when_the_earlier_gallery_was_removed() {
    block_on(async {
        let w = world();
        let first = w.gallery("First", false).await;
        let second = w.gallery("Second", false).await;
        let kitchen = w.household_device("kitchen");
        for gallery in [&first, &second] {
            w.send(
                &w.admin,
                &WallpaperAssign {
                    gallery_id: Some(gallery.clone()),
                    device_id: Some(kitchen.clone()),
                },
            )
            .await;
        }
        let moved = w
            .settings
            .audit()
            .list(&crate::audit::AuditFilter::default())
            .unwrap()
            .into_iter()
            .find(|entry| entry.old_value == Some(serde_json::json!(first.0)))
            .unwrap();
        w.send(&w.admin, &WallpaperGalleryRemove { gallery_id: first })
            .await;
        assert!(matches!(
            w.settings.undo(&w.admin, moved.setting_change_id).await,
            Err(crate::settings::UndoError::NotUndoable(_))
        ));
    });
}

fn household_events(w: &World) -> Vec<String> {
    w.db.with(|c| {
        c.prepare("SELECT kind FROM events WHERE log = 'household' ORDER BY seq")?
            .query_map([], |row| row.get(0))?
            .collect()
    })
    .unwrap()
}

#[test]
fn every_change_is_also_an_event_in_the_household_log() {
    block_on(async {
        let w = world();
        let open = w.gallery("Open", true).await;
        let picture = w
            .service
            .add_picture(&w.member, &open, PNG_TYPE, PNG)
            .unwrap();
        w.send(
            &w.admin,
            &WallpaperPictureRemove {
                picture_id: picture.picture_id,
            },
        )
        .await;
        w.send(&w.admin, &WallpaperGalleryRemove { gallery_id: open })
            .await;
        assert_eq!(
            household_events(&w),
            [
                "gallery.saved",
                "gallery.picture_added",
                "gallery.picture_removed",
                "gallery.removed"
            ]
        );
    });
}

#[test]
fn a_gallery_event_pushed_by_a_device_is_refused() {
    block_on(async {
        let w = world();
        let log = super::WallpapersEventLog::new(w.event_log.clone());
        let pushed = |kind: &str, key: Option<&str>| NewEvent {
            change: None,
            kind: kind.to_string(),
            record_key: key.map(str::to_string),
            based_on: None,
            creates_record: false,
            by: None,
            data: serde_json::json!({}),
        };
        let device = DeviceId("admin-phone".to_string());
        for event in [
            pushed("gallery.saved", Some("gallery:g1")),
            pushed("other.kind", Some("gallery:picture:p1")),
        ] {
            let result = log
                .append_from(&device, &LogId::Household, event)
                .await
                .unwrap();
            assert!(matches!(result, Appended::Refused { .. }));
        }
        let fine = log
            .append_from(&device, &LogId::Household, pushed("other.kind", None))
            .await
            .unwrap();
        assert!(matches!(fine, Appended::Stored(_)));
        assert_eq!(household_events(&w), ["other.kind"]);
    });
}
