use std::collections::BTreeSet;
use std::sync::Arc;

use heem_core::fakes::FakeClock;
use heem_modules::AssistantModules;
use heem_protocol::ids::{DeviceId, Timestamp};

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
