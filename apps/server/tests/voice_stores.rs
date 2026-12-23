//! The voice parts in the real server: the summoner writes its decisions, a
//! kept voiceprint survives a restart, and the wake sensitivity comes from settings.

mod common;

use std::time::Duration;

use common::start_server;
use heem_core::ports::speaker_match::Voiceprint;
use heem_core::ports::wake_word::WakeDetection;
use heem_core::settings::SettingOwner;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use heem_protocol::session::Capabilities;
use heem_protocol::signin::DeviceKind;
use heem_server::bootstrap::{WAKE_WORD_SENSITIVITY_SETTING, load_voice_settings};
use heem_server::enrolment::VoiceStore;
use heem_server::identity::NewDevice;
use heem_server::settings::SqliteSettingStore;
use heem_server::summoning::SummoningState;
use serde_json::json;

#[tokio::test]
async fn a_new_server_writes_summoning_decisions_and_counts_a_false_wake() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let state = &server.state;
    let device = DeviceId("kitchen".to_string());

    state.summoner.lock().unwrap().on_wake(
        &device,
        WakeDetection {
            assistant: AssistantId("heem".to_string()),
            phrase: "hey heem".to_string(),
            score: 0.9,
            at_sample: 0,
        },
    );
    let decisions = state.summoning_log.recent_for_device(&device, 10).unwrap();
    assert!(
        decisions
            .iter()
            .any(|decision| decision.reason_code == "wake_word_heard")
    );

    // The choosing window is 200 ms; the background tick moves the device on.
    // Poll for it, up to 5 s, so a busy runner does not fail the test.
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while state.summoner.lock().unwrap().state(&device) != SummoningState::Listening
        && tokio::time::Instant::now() < deadline
    {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        state.summoner.lock().unwrap().state(&device),
        SummoningState::Listening
    );

    state
        .summoner
        .lock()
        .unwrap()
        .on_request_end(&device, false);
    let count = state
        .summoning_log
        .false_wake_count_since(&device, Timestamp(0))
        .unwrap();
    assert_eq!(count, 1);

    server.shutdown().await;
}

#[tokio::test]
async fn an_enrolled_voice_is_known_after_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let person = PersonId("ada@example.org".to_string());
    let voiceprint = Voiceprint {
        person: person.clone(),
        data: vec![1, 2, 3, 4],
    };

    let server = start_server(folder.path()).await;
    let attempt = server.state.voice_store.begin_enrolment(&person).unwrap();
    let kept = server
        .state
        .voice_store
        .save_enrolment(
            &person,
            attempt,
            None,
            Vec::new(),
            voiceprint.clone(),
            Timestamp(1),
            false,
        )
        .unwrap();
    assert!(kept);
    server.shutdown().await;

    let server = start_server(folder.path()).await;
    let found = server.state.voice_store.voiceprint(&person).unwrap();
    assert_eq!(found, Some(voiceprint));
    server.shutdown().await;
}

#[tokio::test]
async fn wake_sensitivity_comes_from_settings() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let state = &server.state;
    let kitchen = DeviceId("kitchen".to_string());
    let hall = DeviceId("hall".to_string());
    state
        .identity
        .register_device(NewDevice {
            id: kitchen.clone(),
            kind: DeviceKind::Household,
            person: None,
            name: "Kitchen".to_string(),
            room: None,
            capabilities: Capabilities::default(),
        })
        .unwrap();

    let settings = SqliteSettingStore::new(state.database.clone());
    settings
        .put_value(
            &SettingOwner::Household,
            WAKE_WORD_SENSITIVITY_SETTING,
            &json!(0.6),
        )
        .unwrap();
    settings
        .put_value(
            &SettingOwner::Device(kitchen.clone()),
            WAKE_WORD_SENSITIVITY_SETTING,
            &json!(0.9),
        )
        .unwrap();
    load_voice_settings(state);

    {
        let sensitivity = state.wake_sensitivity.read().unwrap();
        assert_eq!(sensitivity.for_device(&kitchen), 0.9);
        assert_eq!(sensitivity.for_device(&hall), 0.6);
    }

    server.shutdown().await;
}
