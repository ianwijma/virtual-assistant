use std::sync::Arc;

use heem_core::fakes::FakeClock;
use heem_modules::AssistantModules;
use heem_protocol::ids::Timestamp;

use super::*;
use crate::assistants::AssistantDevices;
use crate::db::Database;

fn store() -> AssistantStore {
    AssistantStore::new(
        Database::open_in_memory().unwrap(),
        Arc::new(FakeClock::new(Timestamp(1))),
    )
}

fn choice(language: &str) -> DefaultAssistantChoice {
    DefaultAssistantChoice {
        assistant_name: "Heem".into(),
        language: language.into(),
        provider_name: "openrouter".into(),
        model_name: "model".into(),
    }
}

#[test]
fn the_default_assistant_has_everything_and_the_chosen_language() {
    let store = store();
    let made = make_default_assistant(&store, choice("nl")).unwrap();
    assert_eq!(made.language, "nl");
    assert_eq!(made.provider_name, "openrouter");
    assert_eq!(made.model_name, "model");
    assert!(made.serves_guests && made.owner.is_none());
    assert_eq!(made.modules, AssistantModules::All);
    assert_eq!(made.devices, AssistantDevices::Every);
    assert_eq!(store.list().unwrap(), vec![made]);
}

#[test]
fn a_second_call_makes_no_second_assistant() {
    let store = store();
    let first = make_default_assistant(&store, choice("en")).unwrap();
    let second = make_default_assistant(&store, choice("nl")).unwrap();
    assert_eq!(second, first);
    assert_eq!(store.list().unwrap().len(), 1);
}
