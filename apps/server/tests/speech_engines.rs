//! The server builds its speech engines from the household settings and the
//! models folder, and rebuilds them when a speech setting is saved.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::admin::{
    AdminRefused, AdminRefusedReason, SettingOwner, SettingValue, SettingsWritten,
    TestTranscription, TestVoice, TranscriptionTested, VoiceTested, WriteSettings,
};
use serde_json::json;

const VOICE: &str = "en_US-ljspeech-medium";

fn setting(key: &str, value: &str) -> SettingValue {
    SettingValue {
        setting_key: key.to_string(),
        value: json!(value),
    }
}

/// A server on `folder` with an admin signed in.
async fn admin_on(folder: &std::path::Path) -> (heem_server::RunningServer, SmtpSink, TestClient) {
    let server = start_server(folder).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    admin.sign_in_personal(&sink, "admin@example.org").await;
    (server, sink, admin)
}

#[tokio::test]
async fn the_speech_tests_refuse_without_models() {
    let folder = tempfile::tempdir().unwrap();
    let (_server, _sink, mut admin) = admin_on(folder.path()).await;

    let written: SettingsWritten = admin
        .ask(&WriteSettings {
            owner: SettingOwner::Household,
            values: vec![setting("speech_voice", VOICE)],
        })
        .await;
    assert!(written.denied.is_empty());

    admin
        .send(&TestVoice {
            voice_id: VOICE.to_string(),
            language: "en".to_string(),
            sentence: None,
        })
        .await;
    let (refused, _) = admin.expect::<AdminRefused>().await;
    assert_eq!(refused.reason, AdminRefusedReason::ServiceFailed);

    admin
        .send(&TestTranscription {
            provider_name: None,
            language: "en".to_string(),
        })
        .await;
    let (refused, _) = admin.expect::<AdminRefused>().await;
    assert_eq!(refused.reason, AdminRefusedReason::ServiceFailed);
}

#[tokio::test]
#[ignore = "needs the speech models in HEEM_VOICE_MODELS"]
async fn the_real_engines_speak_and_hear() {
    let models = std::env::var("HEEM_VOICE_MODELS")
        .expect("set HEEM_VOICE_MODELS to the folder with the speech models");
    let folder = tempfile::tempdir().unwrap();
    // The server refuses a folder that others can write to once it holds files.
    std::fs::set_permissions(
        folder.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    std::os::unix::fs::symlink(&models, folder.path().join("models")).unwrap();
    let (_server, _sink, mut admin) = admin_on(folder.path()).await;

    let written: SettingsWritten = admin
        .ask(&WriteSettings {
            owner: SettingOwner::Household,
            values: vec![
                setting("speech_to_text_provider", "local"),
                setting("text_to_speech_provider", "local"),
                setting("speech_language", "en"),
                setting("speech_voice", VOICE),
            ],
        })
        .await;
    assert!(written.denied.is_empty());

    let spoken: VoiceTested = admin
        .ask(&TestVoice {
            voice_id: VOICE.to_string(),
            language: "en".to_string(),
            sentence: Some("Hello there.".to_string()),
        })
        .await;
    assert!(!spoken.frames.is_empty());

    let heard: TranscriptionTested = admin
        .ask(&TestTranscription {
            provider_name: None,
            language: "en".to_string(),
        })
        .await;
    assert!(heard.works, "nothing was heard");
    assert!(
        heard.transcript.to_lowercase().contains("assistant"),
        "heard: {}",
        heard.transcript
    );
}
