use std::sync::Arc;

use heem_core::fakes::FakeClock;
use heem_modules::AssistantModules;
use heem_protocol::ids::Timestamp;

use super::*;
use crate::assistants::AssistantDevices;
use crate::db::Database;
use crate::figures::FigureCatalog;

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
    let phrases: Vec<_> = made
        .wake_phrases
        .iter()
        .map(|one| one.spellings())
        .collect();
    assert_eq!(phrases, [["Hey Heem"]]);
    let figure_id = &made.figure.as_ref().unwrap().figure_id;
    assert_eq!(figure_id, "butterfly");
    // The server can hand that figure to a device.
    assert!(
        FigureCatalog::shipped()
            .unwrap()
            .by_figure_id(figure_id)
            .is_some()
    );
    assert_eq!(store.list().unwrap(), vec![made]);
}

#[test]
fn a_second_save_changes_only_the_provider_and_the_model() {
    let store = store();
    let first = make_default_assistant(&store, choice("en")).unwrap();
    let mut renamed = NewAssistant::from(first.clone());
    renamed.name = "Jeff".into();
    // An admin's own phrase, or none at all, is left alone too.
    renamed.wake_phrases[0].phrase = "Good morning Jeff".into();
    let renamed = store.update(&first.id, renamed).unwrap().unwrap();
    let second = make_default_assistant(
        &store,
        DefaultAssistantChoice {
            provider_name: "ollama".into(),
            model_name: "qwen3:8b".into(),
            ..choice("nl")
        },
    )
    .unwrap();
    let expected = Assistant {
        provider_name: "ollama".into(),
        model_name: "qwen3:8b".into(),
        ..renamed
    };
    assert_eq!(second, expected);
    assert_eq!(store.list().unwrap(), vec![expected]);
}
