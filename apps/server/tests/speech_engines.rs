//! The server builds its speech engines from the household settings and the
//! models folder, and rebuilds them when a speech setting is saved.

mod common;

use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_protocol::admin::{
    AdminRefused, AdminRefusedReason, SettingOwner, SettingValue, SettingsWritten,
    TestTranscription, TestVoice, VoiceTested, WriteSettings,
};
use heem_protocol::audio::{AudioFrame, SAMPLE_RATE};
use heem_voice::audio::{f32_to_i16, i16_to_f32, read_wav, resample, to_frames};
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

/// Both speech tests are refused with `service_failed`.
async fn both_tests_are_refused(admin: &mut TestClient) {
    admin
        .send(&TestVoice {
            voice_id: VOICE.to_string(),
            language: "en".to_string(),
            sentence: None,
            elevenlabs_voice: None,
        })
        .await;
    let (refused, _) = admin.expect::<AdminRefused>().await;
    assert_eq!(refused.reason, AdminRefusedReason::ServiceFailed);

    admin
        .send(&TestTranscription {
            language: "en".to_string(),
            frames: vec![AudioFrame::silence(); 3],
        })
        .await;
    let (refused, _) = admin.expect::<AdminRefused>().await;
    assert_eq!(refused.reason, AdminRefusedReason::ServiceFailed);
}

#[tokio::test]
async fn the_speech_tests_refuse_without_providers_and_without_models() {
    let folder = tempfile::tempdir().unwrap();
    let (_server, _sink, mut admin) = admin_on(folder.path()).await;

    // A voice alone builds no engine.
    let written: SettingsWritten = admin
        .ask(&WriteSettings {
            owner: SettingOwner::Household,
            values: vec![setting("speech_voice", VOICE)],
        })
        .await;
    assert!(written.denied.is_empty());
    both_tests_are_refused(&mut admin).await;

    // With the providers set, the models are still missing.
    let written: SettingsWritten = admin
        .ask(&WriteSettings {
            owner: SettingOwner::Household,
            values: vec![
                setting("speech_to_text_provider", "local"),
                setting("text_to_speech_provider", "local"),
            ],
        })
        .await;
    assert!(written.denied.is_empty());
    both_tests_are_refused(&mut admin).await;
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

    // The recording that comes with the speech model.
    let clip =
        std::path::Path::new(&models).join("sherpa-onnx-moonshine-tiny-en-int8/test_wavs/0.wav");
    let clip = read_wav(&clip).unwrap();
    let samples = resample(&i16_to_f32(&clip.samples), clip.sample_rate, SAMPLE_RATE);
    let frames = to_frames(&f32_to_i16(&samples));

    // The engines load in the background: the transcription test is refused
    // until they are there. (The voice test would load the voice itself
    // meanwhile, which slows both down.)
    let mut heard = None;
    for _ in 0..300 {
        admin
            .send(&TestTranscription {
                language: "en".to_string(),
                frames: frames.clone(),
            })
            .await;
        let envelope = admin.next_envelope().await.expect("the connection closed");
        if envelope.kind == "speech.transcription_tested" {
            heard = Some(envelope.body);
            break;
        }
        assert_eq!(envelope.kind, "admin.refused", "{envelope:?}");
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    let heard = heard.expect("the engines never loaded");
    let transcript = heard["transcript"].as_str().unwrap();
    assert!(
        transcript.split_whitespace().count() > 3,
        "heard: {transcript}"
    );

    let spoken: VoiceTested = admin
        .ask(&TestVoice {
            voice_id: VOICE.to_string(),
            language: "en".to_string(),
            sentence: Some("Hello there.".to_string()),
            elevenlabs_voice: None,
        })
        .await;
    assert!(!spoken.frames.is_empty());

    // A voice that is not saved is loaded for the preview.
    let preview: VoiceTested = admin
        .ask(&TestVoice {
            voice_id: "kokoro:af_bella".to_string(),
            language: "en".to_string(),
            sentence: Some("Hello there.".to_string()),
            elevenlabs_voice: None,
        })
        .await;
    assert!(!preview.frames.is_empty());
}
