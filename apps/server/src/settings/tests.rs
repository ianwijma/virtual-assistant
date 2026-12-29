//! Settings against the real database and a second fake device.

use std::sync::Arc;

use futures::executor::block_on;
use heem_core::fakes::{FakeClock, memory_sync_stores};
use heem_core::ports::permission::{Actor, Role};
use heem_core::settings::{
    ColumnType, HOUSEHOLD_ADDRESS, HOUSEHOLD_DEVICES_THAT_SAY_MORE, SETTING_CHANGED, SETTINGS,
    SettingDefinition, SettingOwner, SettingScope, SettingShape, definition,
};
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

/// A household device in the `devices` table, which the settings tables refer to.
fn add_device(db: &Database, id: &str) {
    db.with(|connection| {
        connection
            .execute(
                "INSERT INTO devices (device_id, device_kind, person_id, device_name, \
                 capabilities_json, credential_hash, registered_at) \
                 VALUES (?1, 'household', NULL, ?1, '{}', ?1, 0)",
                [id],
            )
            .map(|_| ())
    })
    .unwrap();
}

/// A member in the `people` table, which the settings tables refer to.
fn add_person(db: &Database, id: &str) {
    db.with(|connection| {
        connection
            .execute(
                "INSERT INTO people (person_id, email, role, invited_at) \
                 VALUES (?1, ?1 || '@example.org', 'member', 0)",
                [id],
            )
            .map(|_| ())
    })
    .unwrap();
}

/// An accent value with a built-in name.
fn accent(name: &str) -> Value {
    json!({ "accent_name": name })
}

/// A valid value for a column type.
fn sample(column_type: ColumnType) -> Value {
    match column_type {
        ColumnType::Switch => json!(true),
        ColumnType::Choice(names) => json!(names[0]),
        ColumnType::Text => json!("sample"),
        ColumnType::TimeOfDay => json!("12:30"),
        ColumnType::Colour => json!("#112233"),
        ColumnType::Integer { min, .. } => json!(min + 1),
        ColumnType::Real { min, max } => json!((min + max) / 2.0),
    }
}

/// A valid value for a whole setting.
fn sample_setting(setting: &SettingDefinition) -> Value {
    let schedule = json!({"windows": [
        {"weekdays": ["monday", "tuesday"], "start_minute": 1320, "end_minute": 420}
    ]});
    match setting.shape {
        SettingShape::Columns(_) if setting.key == "household_time_zone" => {
            json!("Europe/Amsterdam")
        }
        SettingShape::Columns([only]) => sample(only.column_type),
        SettingShape::Columns(_) if setting.key == "accent" => {
            json!({
                "accent_name": "own",
                "accent_own_first_light_colour": "#112233",
                "accent_own_first_dark_colour": "#223344",
                "accent_own_second_light_colour": "#445566",
                "accent_own_second_dark_colour": "#556677"
            })
        }
        SettingShape::Columns(_) => Value::Object(
            setting
                .columns()
                .iter()
                .map(|column| (column.name.to_string(), sample(column.column_type)))
                .collect(),
        ),
        SettingShape::List { value_type, .. } => json!([sample(value_type)]),
        SettingShape::PinnedAreas => {
            json!([{"pin_position": 1, "pinned_kind": "list", "pinned_key": "l1"}])
        }
        SettingShape::RoutingRules => json!([{
            "rule_id": "r1", "owner": {"type": "household"}, "what": {"source": {"source_name": "mail"}},
            "when": {"schedule": schedule}, "targets": [{"device": "a"}], "arrival": "sound"
        }]),
        SettingShape::QuietHours => schedule,
        SettingShape::DevicesThatSayMore => json!(["a"]),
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
        add_device(&db, "a");
        add_device(&db, "b");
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
                    write("c1", "accent", accent("tide"), None),
                    write("c2", "interface_language", json!("en"), None),
                ],
            )
            .await
            .unwrap();
        assert_eq!(first.applied.len(), 2);
        assert!(first.refused.is_empty() && first.denied.is_empty());

        // 2. Device B catches up and gets the change.
        let client = SyncClient::new(memory_sync_stores());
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
            vec![accent("tide")]
        );

        // 3. A change based on the current version is applied; a stale one is
        // refused with the current value, and the rest of its batch goes through.
        let tide_version = first.applied[0].1.0;
        let second = service
            .save(
                &actor,
                vec![write("c3", "accent", accent("ember"), Some(tide_version))],
            )
            .await
            .unwrap();
        assert_eq!(second.applied.len(), 1);
        let third = service
            .save(
                &actor,
                vec![
                    write("c4", "accent", accent("moss"), Some(tide_version)),
                    write("c5", "card_large_seconds", json!(10), None),
                ],
            )
            .await
            .unwrap();
        assert_eq!(third.refused.len(), 1);
        assert_eq!(third.refused[0].change, ChangeId("c4".to_string()));
        assert_eq!(
            third.refused[0].current.as_ref().unwrap()["value"],
            accent("ember")
        );
        assert_eq!(third.applied.len(), 1);
        let ember = service
            .values()
            .value(&SettingOwner::Household, "accent")
            .unwrap()
            .unwrap();
        assert_eq!(ember, accent("ember"));

        // A write from a client that saw no value is refused when one exists.
        let blind = service
            .save(&actor, vec![write("c6", "accent", accent("moss"), None)])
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
            .find(|entry| entry.new_value == accent("ember"))
            .unwrap();
        assert_eq!(ember_entry.old_value, Some(accent("tide")));
        let undone = service
            .undo(&actor, ember_entry.setting_change_id)
            .await
            .unwrap();
        let now = service
            .values()
            .value(&SettingOwner::Household, "accent")
            .unwrap()
            .unwrap();
        assert_eq!(now, accent("tide"));
        let undo_entry = service
            .audit()
            .entry(undone.setting_change_id)
            .unwrap()
            .unwrap();
        assert_eq!(undo_entry.undoes, Some(ember_entry.setting_change_id));
        // A first save has no earlier value: not undoable, with the reason.
        let first_entry = entries
            .iter()
            .find(|entry| entry.new_value == accent("tide"))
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
            vec![accent("tide"), accent("ember"), accent("tide")]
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
        assert_eq!(back, accent("ember"));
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
        add_device(&db, "tablet");
        add_device(&db, "other");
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
            ..write(id, key, sample_setting(definition(key).unwrap()), None)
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
        // Anyone at the tablet picks its assistant.
        let picked = service
            .save(
                &guest_at_tablet,
                vec![on_tablet("last_picked_assistant_id", "p1")],
            )
            .await
            .unwrap();
        assert_eq!(picked.applied.len(), 1);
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

        // Its own accent needs an admin's confirmation.
        let unconfirmed = service
            .save(&guest_at_tablet, vec![on_tablet("accent", "c6")])
            .await
            .unwrap();
        assert_eq!(unconfirmed.denied.len(), 1);
        let confirmed = service
            .save_at_device(&guest_at_tablet, vec![on_tablet("accent", "c7")], true)
            .await
            .unwrap();
        assert_eq!(confirmed.applied.len(), 1);
        // The confirmation opens nothing else: not another device's accent, the
        // household's, or another key.
        let others = vec![
            SettingWrite {
                owner: SettingOwner::Device(DeviceId("other".to_string())),
                ..on_tablet("accent", "c8")
            },
            SettingWrite {
                owner: SettingOwner::Household,
                ..on_tablet("accent", "c9")
            },
            on_tablet("pinned_glance_bar", "c10"),
        ];
        let denied = service
            .save_at_device(&guest_at_tablet, others, true)
            .await
            .unwrap();
        assert_eq!(denied.denied.len(), 3);
    });
}

#[test]
fn only_its_owner_makes_a_personal_device_listen_on() {
    block_on(async {
        let db = Database::open_in_memory().unwrap();
        let devices = Arc::new(MemoryDevices::new());
        let phone = DeviceId("phone".to_string());
        let member = PersonId("member".to_string());
        devices.set(phone.clone(), Some(DeviceAccess::Personal(member.clone())));
        add_device(&db, "phone");
        add_person(&db, "member");
        let clock = Arc::new(FakeClock::new(Timestamp(1000)));
        let log = Arc::new(SqliteEventLog::new(
            db.clone(),
            devices.clone(),
            clock.clone(),
        ));
        let service =
            SettingsService::new(db, log, clock, Arc::new(DeviceAccessOwners::new(devices)));
        let actor = |id: &str, role: Role| Actor {
            device: phone.clone(),
            person: Some(PersonId(id.to_string())),
            role: Some(role),
        };
        let listen_on = |id: &str| SettingWrite {
            owner: SettingOwner::Device(phone.clone()),
            ..write(id, "conversation_mode", json!("continuous"), None)
        };
        let by_admin = service
            .save(&actor("admin", Role::Admin), vec![listen_on("c1")])
            .await
            .unwrap();
        assert_eq!(by_admin.denied.len(), 1);
        let by_owner = service
            .save(&actor("member", Role::Member), vec![listen_on("c2")])
            .await
            .unwrap();
        assert_eq!(by_owner.applied.len(), 1);
    });
}

#[test]
fn an_admin_may_change_and_undo_a_members_personal_setting_another_member_may_not() {
    block_on(async {
        let db = Database::open_in_memory().unwrap();
        let devices = Arc::new(MemoryDevices::new());
        let device = DeviceId("tablet".to_string());
        devices.set(device.clone(), Some(DeviceAccess::Household));
        add_device(&db, "tablet");
        add_person(&db, "member");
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
        let personal = |id: &str, name: &str, based_on: Option<u64>| SettingWrite {
            owner: SettingOwner::Person(member.clone()),
            ..write(id, "accent", accent(name), based_on)
        };

        let first = service
            .save(&owner, vec![personal("c1", "tide", None)])
            .await
            .unwrap();
        let version = first.applied[0].1.0;
        // Another member is denied; an admin is allowed.
        let denied = service
            .save(&stranger, vec![personal("c2", "ember", Some(version))])
            .await
            .unwrap();
        assert_eq!(denied.denied.len(), 1);
        let allowed = service
            .save(&admin, vec![personal("c3", "moss", Some(version))])
            .await
            .unwrap();
        assert_eq!(allowed.applied.len(), 1);
        // The admin undoes the admin's change; another member may not.
        let entries = service.audit().list(&AuditFilter::default()).unwrap();
        let admin_entry = entries
            .iter()
            .find(|entry| entry.new_value == accent("moss"))
            .unwrap();
        assert!(matches!(
            service.undo(&stranger, admin_entry.setting_change_id).await,
            Err(UndoError::Denied)
        ));
        // The member's first save has no earlier value; the admin's change is
        // undone by the admin, back to the member's value.
        let member_entry = entries
            .iter()
            .find(|entry| entry.new_value == accent("tide"))
            .unwrap();
        assert!(!member_entry.undoable);
        service
            .undo(&admin, admin_entry.setting_change_id)
            .await
            .unwrap();
    });
}

/// A service over a database with household device `a`, person `p` and an admin at `a`.
fn admin_service() -> (SettingsService, Database, Actor) {
    let db = Database::open_in_memory().unwrap();
    let devices = Arc::new(MemoryDevices::new());
    let a = DeviceId("a".to_string());
    devices.set(a.clone(), Some(DeviceAccess::Household));
    add_device(&db, "a");
    add_person(&db, "p");
    let clock = Arc::new(FakeClock::new(Timestamp(1000)));
    let log = Arc::new(SqliteEventLog::new(
        db.clone(),
        devices.clone(),
        clock.clone(),
    ));
    let service = SettingsService::new(
        db.clone(),
        log,
        clock,
        Arc::new(DeviceAccessOwners::new(devices)),
    );
    let actor = Actor {
        device: a,
        person: Some(PersonId("admin".to_string())),
        role: Some(Role::Admin),
    };
    (service, db, actor)
}

fn event_count(db: &Database) -> i64 {
    db.with(|c| c.query_row("SELECT count(*) FROM events", [], |row| row.get(0)))
        .unwrap()
}

#[test]
fn an_unknown_setting_or_a_wrong_value_is_invalid_and_stores_nothing() {
    block_on(async {
        let (service, db, actor) = admin_service();
        let outcome = service
            .save(
                &actor,
                vec![
                    write("c1", "no_such_setting", json!(1), None),
                    SettingWrite {
                        owner: SettingOwner::Device(DeviceId("a".to_string())),
                        ..write("c2", "volume", json!("loud"), None)
                    },
                ],
            )
            .await
            .unwrap();
        assert!(outcome.applied.is_empty() && outcome.refused.is_empty());
        assert_eq!(outcome.invalid.len(), 2);
        assert_eq!(outcome.invalid[0].reason, "unknown setting no_such_setting");
        assert_eq!(
            outcome.invalid[1].reason,
            "volume must be a whole number from 0 to 100"
        );
        assert_eq!(event_count(&db), 0);
        let device = SettingOwner::Device(DeviceId("a".to_string()));
        assert_eq!(service.values().value(&device, "volume").unwrap(), None);
    });
}

#[test]
fn every_catalogue_setting_saves_and_reads_back_at_each_of_its_scopes() {
    block_on(async {
        let (service, db, actor) = admin_service();
        // The wallpaper setting names a gallery, which has to exist.
        db.with(|connection| {
            connection
                .execute(
                    "INSERT INTO wallpaper_galleries (gallery_id, gallery_name, created_at) \
                     VALUES ('sample', 'Sample', 0)",
                    [],
                )
                .map(|_| ())
        })
        .unwrap();
        for setting in SETTINGS {
            for scope in setting.scopes {
                let owner = match scope {
                    SettingScope::Household => SettingOwner::Household,
                    SettingScope::Person => SettingOwner::Person(PersonId("p".to_string())),
                    SettingScope::Device => SettingOwner::Device(DeviceId("a".to_string())),
                };
                let value = sample_setting(setting);
                let change = format!("{}-{scope:?}", setting.key);
                let writes = || {
                    vec![SettingWrite {
                        owner: owner.clone(),
                        ..write(&change, setting.key, value.clone(), None)
                    }]
                };
                let mut saver = actor.clone();
                if setting.key == HOUSEHOLD_ADDRESS {
                    // Only the set-up writes it: an admin's write is refused.
                    let refused = service.save(&actor, writes()).await.unwrap();
                    assert_eq!(refused.denied.len(), 1, "{change}: {refused:?}");
                    service
                        .save_in_setup(None, None, setting.key, value.clone())
                        .await
                        .unwrap();
                    assert_eq!(
                        service.values().value(&owner, setting.key).unwrap(),
                        Some(value),
                        "{change}"
                    );
                    continue;
                }
                if setting.key == HOUSEHOLD_DEVICES_THAT_SAY_MORE {
                    // Only the person themselves allows it, not an admin.
                    let refused = service.save(&actor, writes()).await.unwrap();
                    assert_eq!(refused.denied.len(), 1, "{change}: {refused:?}");
                    saver.person = Some(PersonId("p".to_string()));
                }
                let outcome = service.save(&saver, writes()).await.unwrap();
                assert_eq!(outcome.applied.len(), 1, "{change}: {outcome:?}");
                assert_eq!(
                    service.values().value(&owner, setting.key).unwrap(),
                    Some(value),
                    "{change}"
                );
            }
        }
    });
}

#[test]
fn what_household_devices_may_say_is_told_after_each_write_that_was_stored() {
    block_on(async {
        let (service, _db, admin) = admin_service();
        let told = Arc::new(std::sync::Mutex::new(Vec::new()));
        let heard = told.clone();
        service.on_say_more_written(move |person| heard.lock().unwrap().push(person.clone()));
        let person = PersonId("p".to_string());
        let writes = |change: &str, key: &str, value: Value, based_on| {
            vec![SettingWrite {
                owner: SettingOwner::Person(person.clone()),
                ..write(change, key, value, based_on)
            }]
        };
        let key = HOUSEHOLD_DEVICES_THAT_SAY_MORE;
        let mut themselves = admin.clone();
        themselves.person = Some(person.clone());

        // Refused, and another setting: nobody is told.
        let refused = writes("1", key, json!(["a"]), None);
        service.save(&admin, refused).await.unwrap();
        let other = writes("2", "chat_history_advanced_mode", json!(true), None);
        service.save(&themselves, other).await.unwrap();
        assert!(told.lock().unwrap().is_empty());

        let on = writes("3", key, json!(["a"]), None);
        let on = service.save(&themselves, on).await.unwrap();
        let version = on.applied[0].1.0;
        // Every device switched off again.
        let off = writes("4", key, json!([]), Some(version));
        let off = service.save(&themselves, off).await.unwrap();
        assert_eq!(off.applied.len(), 1, "{off:?}");
        let owner = SettingOwner::Person(person.clone());
        assert_eq!(service.values().value(&owner, key).unwrap(), None);
        assert_eq!(*told.lock().unwrap(), [person.clone(), person]);
    });
}

#[test]
fn an_own_accent_is_kept_at_every_scope_until_a_built_in_one_replaces_it() {
    block_on(async {
        let (service, _db, actor) = admin_service();
        let own = json!({
            "accent_name": "own",
            "accent_own_first_light_colour": "#112233",
            "accent_own_first_dark_colour": "#223344",
            "accent_own_second_light_colour": "#445566",
            "accent_own_second_dark_colour": "#556677"
        });
        let not_hex = json!({
            "accent_name": "own",
            "accent_own_first_light_colour": "#112233",
            "accent_own_first_dark_colour": "teal",
            "accent_own_second_light_colour": "#445566",
            "accent_own_second_dark_colour": "#556677"
        });
        for (change, owner) in [
            ("h", SettingOwner::Household),
            ("p", SettingOwner::Person(PersonId("p".to_string()))),
            ("d", SettingOwner::Device(DeviceId("a".to_string()))),
        ] {
            let save = |id: String, value: Value, based_on: Option<u64>| {
                let write = SettingWrite {
                    owner: owner.clone(),
                    ..write(&id, "accent", value, based_on)
                };
                service.save(&actor, vec![write])
            };
            let refused = save(format!("{change}0"), not_hex.clone(), None)
                .await
                .unwrap();
            assert!(refused.applied.is_empty() && refused.invalid.len() == 1);
            let saved = save(format!("{change}1"), own.clone(), None).await.unwrap();
            assert_eq!(saved.applied.len(), 1, "{change}: {saved:?}");
            assert_eq!(
                service.values().value(&owner, "accent").unwrap(),
                Some(own.clone())
            );
            let version = saved.applied[0].1.0;
            let replaced = save(format!("{change}2"), accent("moss"), Some(version))
                .await
                .unwrap();
            assert_eq!(replaced.applied.len(), 1, "{change}: {replaced:?}");
            // Only the name is left: the four colours are cleared.
            assert_eq!(
                service.values().value(&owner, "accent").unwrap(),
                Some(accent("moss"))
            );
        }
    });
}

#[test]
fn a_reference_to_a_missing_device_or_person_is_invalid_and_stores_nothing() {
    block_on(async {
        let (service, db, actor) = admin_service();
        let rule = json!([{
            "rule_id": "r1", "owner": {"type": "household"}, "what": "everything",
            "when": "always", "targets": [{"device": "gone"}], "arrival": "sound"
        }]);
        let outcome = service
            .save(
                &actor,
                vec![
                    write("c1", "notification_routing_rules", rule, None),
                    SettingWrite {
                        owner: SettingOwner::Person(PersonId("gone".to_string())),
                        ..write("c2", "accent", accent("tide"), None)
                    },
                ],
            )
            .await
            .unwrap();
        assert!(outcome.applied.is_empty());
        assert_eq!(outcome.invalid.len(), 2);
        assert_eq!(
            outcome.invalid[0].reason,
            "notification_routing_rules: there is no device gone"
        );
        assert_eq!(outcome.invalid[1].reason, "accent: there is no person gone");
        assert_eq!(event_count(&db), 0);
        assert_eq!(
            service
                .values()
                .value(&SettingOwner::Household, "notification_routing_rules")
                .unwrap(),
            None
        );
    });
}

#[test]
fn glance_bar_lists_round_trip_and_are_replaced() {
    block_on(async {
        let (service, _db, actor) = admin_service();
        let owner = SettingOwner::Device(DeviceId("a".to_string()));
        let on_device = |change: &str, value: Value, based_on: Option<u64>| SettingWrite {
            owner: owner.clone(),
            ..write(change, "glance_bar_lists", value, based_on)
        };
        let first = service
            .save(&actor, vec![on_device("l1", json!(["a", "b"]), None)])
            .await
            .unwrap();
        assert_eq!(
            service.values().value(&owner, "glance_bar_lists").unwrap(),
            Some(json!(["a", "b"]))
        );
        service
            .save(
                &actor,
                vec![on_device("l2", json!(["c"]), Some(first.applied[0].1.0))],
            )
            .await
            .unwrap();
        assert_eq!(
            service.values().value(&owner, "glance_bar_lists").unwrap(),
            Some(json!(["c"]))
        );
    });
}

#[test]
fn a_committed_household_write_is_noticed_and_an_invalid_one_is_not() {
    block_on(async {
        let (service, _db, actor) = admin_service();
        let written = service.household_settings_written();
        assert!(!written.has_changed().unwrap());

        let invalid = service
            .save(&actor, vec![write("w1", "no_such_setting", json!(1), None)])
            .await
            .unwrap();
        assert_eq!(invalid.invalid.len(), 1);
        assert!(!written.has_changed().unwrap());

        let first = service
            .save(
                &actor,
                vec![write("w2", "speech_language", json!("nl"), None)],
            )
            .await
            .unwrap();
        assert!(written.has_changed().unwrap());

        // An undo is a household write too.
        let second = service
            .save(
                &actor,
                vec![write(
                    "w3",
                    "speech_language",
                    json!("en"),
                    Some(first.applied[0].1.0),
                )],
            )
            .await
            .unwrap();
        assert_eq!(second.applied.len(), 1);
        let entries = service
            .audit()
            .list(&AuditFilter {
                setting_key: Some("speech_language".to_string()),
                ..AuditFilter::default()
            })
            .unwrap();
        let second_entry = entries
            .iter()
            .find(|entry| entry.new_value == json!("en"))
            .unwrap();
        let mut written = written;
        written.borrow_and_update();
        assert!(!written.has_changed().unwrap());
        service
            .undo(&actor, second_entry.setting_change_id)
            .await
            .unwrap();
        assert!(written.has_changed().unwrap());
    });
}
