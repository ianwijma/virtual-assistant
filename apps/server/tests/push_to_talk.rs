//! Push-to-talk over the connection: the device sends pressed, streams sound without the
//! wake word, sends released, and gets the reply. The AI provider is scripted.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::client::{Received, TestClient};
use common::{SmtpSink, start_server};
use heem_core::fakes::{
    FakeSpeakerMatcher, FakeSpeechToText, FakeTextToSpeech, ScriptedAiProvider,
};
use heem_core::ports::ai::{AiEvent, StopReason};
use heem_core::ports::speaker_match::SpeakerMatch;
use heem_core::ports::speech_to_text::SpeechToText;
use heem_core::settings::{SettingOwner, SettingScope, definition};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::ids::DeviceId;
use heem_protocol::push_to_talk::{PushToTalk, PushToTalkChange};
use heem_protocol::voice::{DeviceState, Speaker, VoiceState, VoiceText};
use heem_server::RunningServer;
use heem_server::assistants::{AssistantWakePhrase, NewAssistant};
use heem_server::bootstrap::VoiceEngines;
use heem_server::settings::SqliteSettingStore;
use heem_server::voice::encode_speech;
use heem_voice::stream::{LoudnessGate, SpeechGate};

const REPLY: &str = "It is half past three.";

struct Setup {
    server: RunningServer,
    client: TestClient,
    device: DeviceId,
    _folder: tempfile::TempDir,
    _sink: SmtpSink,
}

/// A server with a signed-in device and an assistant with the wake phrase "Hey Jeff"
/// that answers with one scripted sentence, on these engines. The speech maker is a fake.
async fn setup(
    speech_to_text: Arc<dyn SpeechToText>,
    speech_gate: Arc<dyn Fn() -> Box<dyn SpeechGate> + Send + Sync>,
) -> Setup {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    let granted = client.sign_in_personal(&sink, "admin@example.org").await;
    server
        .state
        .assistants
        .create(NewAssistant {
            wake_phrases: vec![AssistantWakePhrase {
                phrase: "Hey Jeff".to_string(),
                other_spellings: Vec::new(),
            }],
            ..NewAssistant::default_household("Jeff", "scripted", "test-model")
        })
        .unwrap();
    let provider = Arc::new(ScriptedAiProvider::new(vec![vec![
        AiEvent::Text(REPLY.to_string()),
        AiEvent::Done {
            stop: StopReason::Finished,
        },
    ]]));
    server
        .state
        .conversations
        .providers()
        .insert("scripted", provider);
    server.state.voice.set_engines(VoiceEngines {
        speech_to_text,
        text_to_speech: Arc::new(FakeTextToSpeech::new()),
        speaker_matcher: Arc::new(FakeSpeakerMatcher::new(SpeakerMatch::Unrecognised)),
        speech_gate,
    });
    Setup {
        server,
        client,
        device: granted.device,
        _folder: folder,
        _sink: sink,
    }
}

async fn send_change(client: &mut TestClient, change: PushToTalkChange) {
    client.send(&PushToTalk { change }).await;
}

/// What the device was sent, so far.
#[derive(Default)]
struct Heard {
    states: Vec<DeviceState>,
    texts: Vec<VoiceText>,
    binaries: usize,
}

impl Heard {
    fn text_from(&self, from: Speaker) -> String {
        self.texts
            .iter()
            .filter(|text| text.from == from)
            .map(|text| text.append.as_str())
            .collect()
    }

    fn reply_finished(&self) -> bool {
        self.texts
            .iter()
            .any(|text| text.from == Speaker::Assistant && text.done)
    }
}

/// Read what the server sends until the reply is told and spoken, or `limit` has passed.
async fn collect_reply(client: &mut TestClient, limit: Duration) -> Heard {
    let mut heard = Heard::default();
    let until = Instant::now() + limit;
    while !(heard.reply_finished() && heard.binaries > 0) {
        let Some(left) = until.checked_duration_since(Instant::now()) else {
            break;
        };
        match client.next_frame(left).await {
            Received::Envelope(envelope) => {
                if let Some(Ok(state)) = envelope.decode::<VoiceState>() {
                    heard.states.push(state.state);
                } else if let Some(Ok(text)) = envelope.decode::<VoiceText>() {
                    heard.texts.push(text);
                }
            }
            Received::Binary(_) => heard.binaries += 1,
            Received::Quiet | Received::Closed => break,
        }
    }
    heard
}

fn loud_frame() -> Vec<u8> {
    encode_speech(&AudioFrame {
        samples: vec![5000; FRAME_SAMPLES],
    })
}

/// The recogniser gives its text only when its audio ends, so the reply comes only when
/// the release ends the request: no silence follows the sound.
#[tokio::test]
async fn held_speech_without_the_wake_word_gets_the_reply() {
    let mut setup = setup(
        Arc::new(FakeSpeechToText::new("what time is it", usize::MAX)),
        Arc::new(|| Box::new(LoudnessGate)),
    )
    .await;

    send_change(&mut setup.client, PushToTalkChange::Pressed).await;
    for _ in 0..6 {
        setup.client.send_binary(loud_frame()).await;
    }
    send_change(&mut setup.client, PushToTalkChange::Released).await;

    let heard = collect_reply(&mut setup.client, Duration::from_secs(10)).await;
    assert_eq!(heard.text_from(Speaker::Heard), "what time is it");
    assert!(
        heard.states.contains(&DeviceState::Thinking),
        "{:?}",
        heard.states
    );
    assert!(
        heard.text_from(Speaker::Assistant).contains(REPLY),
        "{}",
        heard.text_from(Speaker::Assistant)
    );
    assert!(heard.binaries > 0, "speech frames arrive");
    setup.server.shutdown().await;
}

/// The key talks to the assistant last picked on the device. A named one that is not on the
/// device is passed over.
#[tokio::test]
async fn a_held_key_talks_to_the_last_picked_assistant() {
    const PICKED_REPLY: &str = "Juno says half past three.";
    let mut setup = setup(
        Arc::new(FakeSpeechToText::new("what time is it", usize::MAX)),
        Arc::new(|| Box::new(LoudnessGate)),
    )
    .await;
    let state = &setup.server.state;
    let picked = state
        .assistants
        .create(NewAssistant::default_household(
            "Juno",
            "scripted_juno",
            "test-model",
        ))
        .unwrap();
    state.conversations.providers().insert(
        "scripted_juno",
        Arc::new(ScriptedAiProvider::new(vec![vec![
            AiEvent::Text(PICKED_REPLY.to_string()),
            AiEvent::Done {
                stop: StopReason::Finished,
            },
        ]])),
    );
    let owner = SettingOwner::Device(setup.device.clone());
    let settings = SqliteSettingStore::new(state.database.clone());
    for (setting_key, assistant) in [
        ("push_to_talk_assistant_id", "not-on-the-device"),
        ("last_picked_assistant_id", picked.id.0.as_str()),
    ] {
        let cells = definition(setting_key)
            .unwrap()
            .cells(SettingScope::Device, &assistant.into())
            .unwrap();
        settings.put(&owner, setting_key, &cells).unwrap();
    }

    send_change(&mut setup.client, PushToTalkChange::Pressed).await;
    for _ in 0..6 {
        setup.client.send_binary(loud_frame()).await;
    }
    send_change(&mut setup.client, PushToTalkChange::Released).await;

    let heard = collect_reply(&mut setup.client, Duration::from_secs(10)).await;
    assert!(
        heard.text_from(Speaker::Assistant).contains(PICKED_REPLY),
        "{}",
        heard.text_from(Speaker::Assistant)
    );
    // The words of the person and of the assistant both name it.
    for line in &heard.texts {
        assert_eq!(line.assistant.as_ref(), Some(&picked.id), "{line:?}");
    }
    setup.server.shutdown().await;
}

/// The recording of the speech-to-text model, held without its wake word ("Hey Jeff" is
/// not in it). Moonshine and Silero are real; the speech maker is a fake.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs models: see crates/voice/README.md"]
async fn real_models_held_speech_without_the_wake_word_gets_the_reply() {
    use heem_protocol::audio::SAMPLE_RATE;
    use heem_voice::audio::{f32_to_i16, i16_to_f32, read_wav, resample, to_frames};
    use heem_voice::stt::LocalSpeechToText;
    use heem_voice::vad::SpeechDetector;

    let models = std::path::PathBuf::from(
        std::env::var_os("HEEM_VOICE_MODELS")
            .expect("set HEEM_VOICE_MODELS (see crates/voice/README.md)"),
    );
    let moonshine = models.join("sherpa-onnx-moonshine-tiny-en-int8");
    let silero = models.join("silero_vad.onnx");
    let wav = read_wav(&moonshine.join("test_wavs/0.wav")).unwrap();
    let samples = resample(&i16_to_f32(&wav.samples), wav.sample_rate, SAMPLE_RATE);
    let frames = to_frames(&f32_to_i16(&samples));

    let gate_model = silero.clone();
    let mut setup = setup(
        Arc::new(LocalSpeechToText::new(&moonshine, &silero).unwrap()),
        Arc::new(move || {
            Box::new(SpeechDetector::new(&gate_model).expect("the speech gate loads"))
        }),
    )
    .await;

    send_change(&mut setup.client, PushToTalkChange::Pressed).await;
    for frame in &frames {
        setup.client.send_binary(encode_speech(frame)).await;
        // The queue of the loop holds 500 frames: a short pace keeps it from filling.
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    send_change(&mut setup.client, PushToTalkChange::Released).await;

    let heard = collect_reply(&mut setup.client, Duration::from_secs(60)).await;
    let said = heard.text_from(Speaker::Heard).to_lowercase();
    assert!(said.contains("nightfall"), "heard: {said}");
    assert!(
        heard.text_from(Speaker::Assistant).contains(REPLY),
        "{}",
        heard.text_from(Speaker::Assistant)
    );
    assert!(heard.binaries > 0, "speech frames arrive");
    setup.server.shutdown().await;
}
