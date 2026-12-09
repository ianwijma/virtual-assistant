//! Settings against the real database and a second fake device.

use std::sync::Arc;

use futures::executor::block_on;
use heem_core::fakes::{FakeClock, MemoryStorage};
use heem_core::ports::permission::{Actor, Role};
use heem_core::settings::{SETTING_CHANGED, SettingOwner};
use heem_core::sync::{SyncClient, SyncSession};
use heem_protocol::ids::{ChangeId, DeviceId, LogId, PersonId, Seq, Timestamp, Version};
use heem_protocol::sync::{Events, Follow, LogPosition};
use serde_json::{Value, json};

use super::{DeviceAccessOwners, SettingWrite, SettingsService, UndoError};
use crate::audit::AuditFilter;
use crate::db::Database;
use crate::db::devices::{DeviceAccess, MemoryDevices};
use crate::db::event_log::SqliteEventLog;

fn write(change: &str, key: &str, value: Value, based_on: Option<u64>) -> SettingWrite {
    SettingWrite {
        change: ChangeId(change.to_string()),
        owner: SettingOwner::Household,
        setting_key: key.to_string(),
        value,
        based_on: based_on.map(Version),
    }
}

/// Store what the server sent, like a device does.
async fn receive(client: &SyncClient, session: &mut SyncSession, pages: Vec<Events>) {
    for events in pages {
        if let Some(read_to) = client.on_events(events).await.unwrap() {
            session.on_read_to(read_to).await.unwrap();
        }
    }
}

/// The values of the `setting.changed` events device B holds, for one key.
async fn received_values(client: &SyncClient, key: &str) -> Vec<Value> {
    client
        .events(&LogId::Household, Seq(0))
        .await
        .unwrap()
        .into_iter()
        .filter(|event| event.kind == SETTING_CHANGED && event.data["setting_key"] == key)
        .map(|event| event.data["value"].clone())
        .collect()
}

#[test]
fn a_saved_setting_reaches_a_second_device_a_stale_write_is_refused_and_undone() {
    block_on(async {
        let db = Database::open_in_memory().unwrap();
        let devices = Arc::new(MemoryDevices::new());
        let (a, b) = (DeviceId("a".to_string()), DeviceId("b".to_string()));
        devices.set(a.clone(), Some(DeviceAccess::Household));
        devices.set(b.clone(), Some(DeviceAccess::Household));
        let clock = Arc::new(FakeClock::new(Timestamp(1000)));
        let log = Arc::new(SqliteEventLog::new(
            db.clone(),
            devices.clone(),
            clock.clone(),
        ));
        let service = SettingsService::new(
            db,
            log.clone(),
            clock,
            Arc::new(DeviceAccessOwners::new(devices)),
        );
        let admin = PersonId("admin".to_string());
        let actor = Actor {
            device: a,
            person: Some(admin),
            role: Some(Role::Admin),
        };

        // 1. A batch of two household settings is applied.
        let first = service
            .save(
                &actor,
                vec![
                    write("c1", "accent", json!("tide"), None),
                    write("c2", "chat_text_size", json!("medium"), None),
                ],
            )
            .await
            .unwrap();
        assert_eq!(first.applied.len(), 2);
        assert!(first.refused.is_empty() && first.denied.is_empty());

        // 2. Device B catches up and gets the change.
        let client = SyncClient::new(Arc::new(MemoryStorage::new()));
        let mut session = SyncSession::new(log.clone(), log.clone(), b, None);
        let follow = Follow {
            from: vec![LogPosition {
                log: LogId::Household,
                after: Seq(0),
            }],
        };
        let backlog = session.on_follow(follow).await.unwrap();
        receive(&client, &mut session, backlog).await;
        assert_eq!(
            received_values(&client, "accent").await,
            vec![json!("tide")]
        );

        // 3. A change based on the current version is applied; a stale one is
        // refused with the current value, and the rest of its batch goes through.
        let tide_version = first.applied[0].1.0;
        let second = service
            .save(
                &actor,
                vec![write("c3", "accent", json!("ember"), Some(tide_version))],
            )
            .await
            .unwrap();
        assert_eq!(second.applied.len(), 1);
        let third = service
            .save(
                &actor,
                vec![
                    write("c4", "accent", json!("moss"), Some(tide_version)),
                    write("c5", "density", json!("roomy"), None),
                ],
            )
            .await
            .unwrap();
        assert_eq!(third.refused.len(), 1);
        assert_eq!(third.refused[0].change, ChangeId("c4".to_string()));
        assert_eq!(
            third.refused[0].current.as_ref().unwrap()["value"],
            json!("ember")
        );
        assert_eq!(third.applied.len(), 1);
        let ember = service
            .values()
            .value(&SettingOwner::Household, "accent")
            .unwrap()
            .unwrap();
        assert_eq!(ember.0, json!("ember"));

        // A write from a client that saw no value is refused when one exists.
        let blind = service
            .save(&actor, vec![write("c6", "accent", json!("moss"), None)])
            .await
            .unwrap();
        assert_eq!(blind.refused.len(), 1);

        // 4. Undo the tide -> ember entry from the audit log.
        let entries = service
            .audit()
            .list(&AuditFilter {
                setting_key: Some("accent".to_string()),
                ..AuditFilter::default()
            })
            .unwrap();
        let ember_entry = entries
            .iter()
            .find(|entry| entry.new_value == json!("ember"))
            .unwrap();
        assert_eq!(ember_entry.old_value, Some(json!("tide")));
        let undone = service
            .undo(&actor, ember_entry.setting_change_id)
            .await
            .unwrap();
        let now = service
            .values()
            .value(&SettingOwner::Household, "accent")
            .unwrap()
            .unwrap();
        assert_eq!(now.0, json!("tide"));
        let undo_entry = service
            .audit()
            .entry(undone.setting_change_id)
            .unwrap()
            .unwrap();
        assert_eq!(undo_entry.undoes, Some(ember_entry.setting_change_id));
        // A first save has no earlier value: not undoable, with the reason.
        let first_entry = entries
            .iter()
            .find(|entry| entry.new_value == json!("tide"))
            .unwrap();
        assert!(!first_entry.undoable);
        assert!(first_entry.not_undoable_reason.is_some());
        assert!(matches!(
            service.undo(&actor, first_entry.setting_change_id).await,
            Err(UndoError::NotUndoable(_))
        ));
        // The same entry cannot be undone twice.
        assert!(matches!(
            service.undo(&actor, ember_entry.setting_change_id).await,
            Err(UndoError::NotUndoable(_))
        ));

        let new = session.new_events().await.unwrap();
        receive(&client, &mut session, new).await;
        assert_eq!(
            received_values(&client, "accent").await,
            vec![json!("tide"), json!("ember"), json!("tide")]
        );

        // 5. An undo is itself a change, and can be undone.
        service
            .undo(&actor, undone.setting_change_id)
            .await
            .unwrap();
        let back = service
            .values()
            .value(&SettingOwner::Household, "accent")
            .unwrap()
            .unwrap();
        assert_eq!(back.0, json!("ember"));
    });
}

#[test]
fn household_device_settings_follow_the_comfort_and_glance_bar_rules() {
    block_on(async {
        let db = Database::open_in_memory().unwrap();
        let devices = Arc::new(MemoryDevices::new());
        let (tablet, other) = (
            DeviceId("tablet".to_string()),
            DeviceId("other".to_string()),
        );
        devices.set(tablet.clone(), Some(DeviceAccess::Household));
        devices.set(other.clone(), Some(DeviceAccess::Household));
        let clock = Arc::new(FakeClock::new(Timestamp(1000)));
        let log = Arc::new(SqliteEventLog::new(
            db.clone(),
            devices.clone(),
            clock.clone(),
        ));
        let service =
            SettingsService::new(db, log, clock, Arc::new(DeviceAccessOwners::new(devices)));
        let on_tablet = |key: &str, id: &str| SettingWrite {
            owner: SettingOwner::Device(tablet.clone()),
            ..write(id, key, json!(5), None)
        };
        let guest_at_tablet = Actor {
            device: tablet.clone(),
            person: None,
            role: None,
        };
        let guest_elsewhere = Actor {
            device: other.clone(),
            ..guest_at_tablet.clone()
        };
        let member_elsewhere = Actor {
            device: other,
            person: Some(PersonId("member".to_string())),
            role: Some(Role::Member),
        };

        // The tablet saves its own comfort key without an admin.
        let own = service
            .save(&guest_at_tablet, vec![on_tablet("volume", "c1")])
            .await
            .unwrap();
        assert_eq!(own.applied.len(), 1);
        // Another non-admin device may not.
        let foreign = service
            .save(&guest_elsewhere, vec![on_tablet("volume", "c2")])
            .await
            .unwrap();
        assert_eq!(foreign.denied.len(), 1);
        // A member saves the glance bar lists.
        let lists = service
            .save(&member_elsewhere, vec![on_tablet("glance_bar_lists", "c3")])
            .await
            .unwrap();
        assert_eq!(lists.applied.len(), 1);
        // A member may not save another key of a household device.
        let other_key = service
            .save(
                &member_elsewhere,
                vec![on_tablet("pinned_glance_bar", "c4")],
            )
            .await
            .unwrap();
        assert_eq!(other_key.denied.len(), 1);
        // A guest may not save the glance bar lists.
        let guest_lists = service
            .save(&guest_at_tablet, vec![on_tablet("glance_bar_lists", "c5")])
            .await
            .unwrap();
        assert_eq!(guest_lists.denied.len(), 1);
    });
}

#[test]
fn an_admin_may_change_and_undo_a_members_personal_setting_another_member_may_not() {
    block_on(async {
        let db = Database::open_in_memory().unwrap();
        let devices = Arc::new(MemoryDevices::new());
        let device = DeviceId("tablet".to_string());
        devices.set(device.clone(), Some(DeviceAccess::Household));
        let clock = Arc::new(FakeClock::new(Timestamp(1000)));
        let log = Arc::new(SqliteEventLog::new(
            db.clone(),
            devices.clone(),
            clock.clone(),
        ));
        let service =
            SettingsService::new(db, log, clock, Arc::new(DeviceAccessOwners::new(devices)));
        let member = PersonId("member".to_string());
        let as_person = |id: &str, role: Role| Actor {
            device: device.clone(),
            person: Some(PersonId(id.to_string())),
            role: Some(role),
        };
        let (admin, owner, stranger) = (
            as_person("admin", Role::Admin),
            as_person("member", Role::Member),
            as_person("other", Role::Member),
        );
        let personal = |id: &str, value: i64, based_on: Option<u64>| SettingWrite {
            owner: SettingOwner::Person(member.clone()),
            ..write(id, "accent", json!(value), based_on)
        };

        let first = service
            .save(&owner, vec![personal("c1", 1, None)])
            .await
            .unwrap();
        let version = first.applied[0].1.0;
        // Another member is denied; an admin is allowed.
        let denied = service
            .save(&stranger, vec![personal("c2", 2, Some(version))])
            .await
            .unwrap();
        assert_eq!(denied.denied.len(), 1);
        let allowed = service
            .save(&admin, vec![personal("c3", 3, Some(version))])
            .await
            .unwrap();
        assert_eq!(allowed.applied.len(), 1);
        // The admin undoes the admin's change; another member may not.
        let entries = service.audit().list(&AuditFilter::default()).unwrap();
        let admin_entry = entries
            .iter()
            .find(|entry| entry.new_value == json!(3))
            .unwrap();
        assert!(matches!(
            service.undo(&stranger, admin_entry.setting_change_id).await,
            Err(UndoError::Denied)
        ));
        // The member's first save has no earlier value; the admin's change is
        // undone by the admin, back to the member's value.
        let member_entry = entries
            .iter()
            .find(|entry| entry.new_value == json!(1))
            .unwrap();
        assert!(!member_entry.undoable);
        service
            .undo(&admin, admin_entry.setting_change_id)
            .await
            .unwrap();
    });
}
