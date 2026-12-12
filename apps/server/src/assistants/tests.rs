use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use heem_core::fakes::FakeClock;
use heem_modules::AssistantModules;
use heem_protocol::ids::{DeviceId, PersonId, Timestamp};

use super::*;

fn store() -> AssistantStore {
    AssistantStore::new(
        Database::open_in_memory().unwrap(),
        Arc::new(FakeClock::new(Timestamp(1))),
    )
}

#[test]
fn default_household_assistant_is_on_every_device() {
    let store = store();
    let made = store
        .create(NewAssistant::default_household(
            "Heem",
            "openrouter",
            "model",
        ))
        .unwrap();
    assert!(made.serves_guests && made.owner.is_none());
    assert_eq!(store.get(&made.id).unwrap(), Some(made.clone()));
    assert_eq!(
        store.for_device(&DeviceId("any".into())).unwrap(),
        vec![made]
    );
}

#[test]
fn for_device_keeps_the_assigned_ones() {
    let store = store();
    let everywhere = store
        .create(NewAssistant::default_household("A", "openrouter", "m"))
        .unwrap();
    let mut kitchen_only = NewAssistant::default_household("B", "openrouter", "m");
    kitchen_only.devices = AssistantDevices::Named(BTreeSet::from([DeviceId("kitchen".into())]));
    kitchen_only.modules = AssistantModules::Named(BTreeSet::from(["lists".to_string()]));
    let kitchen_only = store.create(kitchen_only).unwrap();

    let kitchen = store.for_device(&DeviceId("kitchen".into())).unwrap();
    assert_eq!(kitchen, vec![everywhere.clone(), kitchen_only.clone()]);
    let hall = store.for_device(&DeviceId("hall".into())).unwrap();
    assert_eq!(hall, vec![everywhere]);
    assert_eq!(store.get(&kitchen_only.id).unwrap(), Some(kitchen_only));
}

fn wake_phrase(phrase: &str, other_spellings: &[&str]) -> AssistantWakePhrase {
    AssistantWakePhrase {
        phrase: phrase.to_string(),
        other_spellings: other_spellings.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn voice_character_and_wake_phrases_survive_a_reopen() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("test.db");
    let clock = || Arc::new(FakeClock::new(Timestamp(1)));
    let database = Database::open(&path).unwrap();
    let store = AssistantStore::new(database.clone(), clock());
    let made = store
        .create(NewAssistant {
            wake_phrases: vec![
                wake_phrase("hey jeff", &["hay jeff"]),
                wake_phrase("ok jeff", &[]),
            ],
            voice_id: Some("voice-1".to_string()),
            figure: Some(AssistantFigure {
                figure_id: "axolotl".to_string(),
                choices: BTreeMap::from([("colour".to_string(), "gold".to_string())]),
            }),
            ..NewAssistant::default_household("Jeff", "openrouter", "m")
        })
        .unwrap();
    drop(store);
    drop(database);

    let reopened = AssistantStore::new(Database::open(&path).unwrap(), clock());
    assert_eq!(reopened.get(&made.id).unwrap(), Some(made));
}

#[test]
fn update_replaces_every_field_and_part() {
    let store = store();
    let made = store
        .create(NewAssistant {
            wake_phrases: vec![AssistantWakePhrase {
                phrase: "hey a".into(),
                other_spellings: vec!["hay a".into()],
            }],
            ..NewAssistant::default_household("A", "openrouter", "m")
        })
        .unwrap();
    let new = NewAssistant {
        name: "B".into(),
        owner: Some(PersonId("ann".into())),
        shared_with_household: true,
        devices: AssistantDevices::Named(BTreeSet::from([DeviceId("d1".into())])),
        modules: AssistantModules::Named(BTreeSet::from(["lists".to_string()])),
        wake_phrases: vec![AssistantWakePhrase {
            phrase: "hey b".into(),
            other_spellings: vec![],
        }],
        voice_id: Some("voice".into()),
        figure: Some(AssistantFigure {
            figure_id: "axolotl".into(),
            choices: BTreeMap::from([("colour".to_string(), "pink".to_string())]),
        }),
        ..NewAssistant::default_household("B", "openrouter", "m")
    };
    let updated = store.update(&made.id, new).unwrap().unwrap();
    assert_eq!(store.get(&made.id).unwrap(), Some(updated));
    assert!(
        store
            .update(&AssistantId("none".into()), NewAssistant::from(made))
            .unwrap()
            .is_none()
    );
}

#[test]
fn the_last_assistant_cannot_be_removed() {
    let store = store();
    let first = store
        .create(NewAssistant::default_household("A", "openrouter", "m"))
        .unwrap();
    assert!(store.remove(&first.id).is_err());
    let second = store
        .create(NewAssistant::default_household("B", "openrouter", "m"))
        .unwrap();
    assert!(store.remove(&first.id).unwrap());
    assert!(store.remove(&second.id).is_err());
    assert_eq!(store.list().unwrap(), vec![second]);
}

#[test]
fn a_write_that_requires_an_owner_is_refused_inside_the_transaction() {
    let store = store();
    let bob = PersonId("bob".into());
    let cat = PersonId("cat".into());
    let mut new = NewAssistant::default_household("A", "openrouter", "m");
    new.owner = Some(cat.clone());
    let made = store.create(new).unwrap();
    store
        .create(NewAssistant::default_household("B", "openrouter", "m"))
        .unwrap();
    // Bob is not the owner now: neither a change nor a removal lands.
    let mut changed = NewAssistant::from(made.clone());
    changed.name = "Bob's".into();
    assert_eq!(
        store
            .update_with(&made.id, changed, Some(&bob), |_, _| Ok(()))
            .unwrap(),
        Guarded::NotOwned
    );
    assert_eq!(
        store.remove_checked(&made.id, Some(&bob)).unwrap(),
        Guarded::NotOwned
    );
    assert_eq!(store.get(&made.id).unwrap(), Some(made.clone()));
    // The owner's write lands.
    assert_eq!(
        store.remove_checked(&made.id, Some(&cat)).unwrap(),
        Guarded::Done(())
    );
}

#[test]
fn a_merging_update_computes_from_the_row_read_in_the_transaction() {
    let store = store();
    let made = store
        .create(NewAssistant::default_household("A", "openrouter", "m"))
        .unwrap();
    // The stored provider changes after the caller's snapshot was read.
    let mut moved = NewAssistant::from(made.clone());
    moved.provider_name = "ollama".into();
    store.update(&made.id, moved).unwrap().unwrap();
    // The merge keeps the provider of the row it is given, not the snapshot's.
    let stale = NewAssistant::from(made.clone());
    let done = store
        .update_merging(
            &made.id,
            None,
            |current| {
                let mut new = stale;
                new.provider_name = current.provider_name.clone();
                new
            },
            |_, _| Ok(()),
        )
        .unwrap();
    assert!(matches!(done, Guarded::Done(ref a) if a.provider_name == "ollama"));
    assert_eq!(
        store.get(&made.id).unwrap().unwrap().provider_name,
        "ollama"
    );
}
