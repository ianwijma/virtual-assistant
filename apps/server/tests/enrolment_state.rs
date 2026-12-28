//! What is recorded of a person's voice, told to their apps: the state when an app
//! connects, after a submit and after the wake words change. A later submit adds to
//! the kept recordings, and a refused one leaves the voice as it was.

mod common;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use common::client::TestClient;
use common::{SmtpSink, start_server};
use heem_core::fakes::{FakeSpeechToText, FakeTextToSpeech};
use heem_core::ports::PortError;
use heem_core::ports::speaker_match::{SpeakerMatch, SpeakerMatcher, Voiceprint};
use heem_protocol::admin::{
    AssistantChanged, AssistantCreated, AssistantDraft, AssistantOwner, ChangeAssistant,
    CreateAssistant, DeviceChoice, ModuleChoice, WakePhrase,
};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::enrolment::{
    Done, EnrolmentRecording, EnrolmentRefused, EnrolmentState, RecordingKind, Submit, VoicePart,
};
use heem_protocol::ids::PersonId;
use heem_server::bootstrap::VoiceEngines;
use heem_voice::stream::LoudnessGate;

/// A matcher whose voiceprint is the first sample of the first clip. It notes the first
/// sample of every clip each enrolment got.
struct CountingMatcher {
    samples_per_enrolment: Arc<Mutex<Vec<Vec<i16>>>>,
}

#[async_trait]
impl SpeakerMatcher for CountingMatcher {
    async fn enrol(
        &self,
        person: &PersonId,
        recordings: Vec<Vec<AudioFrame>>,
    ) -> Result<Voiceprint, PortError> {
        self.samples_per_enrolment
            .lock()
            .unwrap()
            .push(recordings.iter().map(|clip| clip[0].samples[0]).collect());
        Ok(Voiceprint {
            person: person.clone(),
            data: recordings[0][0].samples[0].to_le_bytes().to_vec(),
        })
    }

    async fn identify(
        &self,
        utterance: &[AudioFrame],
        enrolled: &[Voiceprint],
        _strictness: f32,
    ) -> Result<SpeakerMatch, PortError> {
        let sample = utterance[0].samples[0].to_le_bytes().to_vec();
        Ok(enrolled
            .iter()
            .find(|voiceprint| voiceprint.data == sample)
            .map_or(SpeakerMatch::Unrecognised, |voiceprint| {
                SpeakerMatch::Person(voiceprint.person.clone())
            }))
    }
}

fn draft(wake_phrases: &[&str]) -> AssistantDraft {
    AssistantDraft {
        name: "Jeff".to_string(),
        language: "en".to_string(),
        serves_guests: false,
        owner: AssistantOwner::Household,
        shared_with_household: false,
        personality: None,
        way_of_talking: None,
        provider_name: "ollama".to_string(),
        model_name: "llama3".to_string(),
        modules: ModuleChoice::Named {
            module_names: vec!["lists".to_string()],
        },
        wake_phrases: wake_phrases
            .iter()
            .map(|phrase| WakePhrase {
                spellings: vec![phrase.to_string()],
            })
            .collect(),
        voice_id: None,
        figure: None,
        devices: DeviceChoice::All,
        listen_after_wake_ms: None,
        strictness_percent: None,
        elevenlabs_voice: None,
    }
}

/// The first recording of the voice has this sample: the voiceprint of the test matcher.
const FIRST_SAMPLE: i16 = 1000;

fn sound(sample: i16) -> Vec<AudioFrame> {
    vec![AudioFrame {
        samples: vec![sample; FRAME_SAMPLES],
    }]
}

/// Makes recordings that each have a sample of their own.
struct Recorder {
    next_sample: i16,
}

impl Recorder {
    fn new() -> Self {
        Self {
            next_sample: FIRST_SAMPLE,
        }
    }

    fn recording(&mut self, kind: RecordingKind) -> EnrolmentRecording {
        let frames = sound(self.next_sample);
        self.next_sample += 1;
        EnrolmentRecording { kind, frames }
    }

    fn wake_words(&mut self, phrase: &str, count: usize) -> Vec<EnrolmentRecording> {
        (0..count)
            .map(|_| {
                self.recording(RecordingKind::WakeWord {
                    phrase: phrase.to_string(),
                })
            })
            .collect()
    }

    fn sentences(&mut self) -> Vec<EnrolmentRecording> {
        (0..5)
            .map(|index| self.recording(RecordingKind::Sentence { index }))
            .collect()
    }
}

/// The first sample of every recording, in order.
fn samples_of(recordings: &[EnrolmentRecording]) -> Vec<i16> {
    recordings
        .iter()
        .map(|recording| recording.frames[0].samples[0])
        .collect()
}

/// The phrases of the parts that are still to record.
fn phrases_to_record(state: &EnrolmentState) -> Vec<String> {
    state
        .parts
        .iter()
        .filter(|part| part.to_record)
        .filter_map(|part| match &part.part {
            VoicePart::WakeWord { phrase, .. } => Some(phrase.clone()),
            VoicePart::Sentence { .. } => None,
        })
        .collect()
}

#[tokio::test]
async fn the_voice_state_follows_what_is_recorded() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    let sink = SmtpSink::start().await;
    let mut admin = TestClient::connect(&server).await;
    admin.hello(None).await;
    admin.set_mail_account(&sink).await;
    let granted = admin.sign_in_personal(&sink, "admin@example.org").await;
    let person = granted.person.clone().expect("a personal device");

    let samples_per_enrolment = Arc::new(Mutex::new(Vec::new()));
    server.state.voice.set_engines(VoiceEngines {
        speech_to_text: Arc::new(FakeSpeechToText::new("", 1)),
        text_to_speech: Arc::new(FakeTextToSpeech::new()),
        speaker_matcher: Arc::new(CountingMatcher {
            samples_per_enrolment: samples_per_enrolment.clone(),
        }),
        speech_gate: Arc::new(|| Box::new(LoudnessGate)),
    });

    // An assistant with one wake phrase, on every device.
    let created: AssistantCreated = admin
        .ask(&CreateAssistant {
            draft: draft(&["Hey Jeff"]),
        })
        .await;
    let assistant = created.assistant.assistant.clone();

    // A new app is told nothing is recorded yet: five sentences and the wake phrase.
    let mut app = TestClient::connect(&server).await;
    app.hello(Some(&granted.credential)).await;
    let (state, _) = app.expect::<EnrolmentState>().await;
    assert_eq!(state.recorded_since, None);
    assert_eq!(state.parts.len(), 6);
    for (position, part) in state.parts[..5].iter().enumerate() {
        assert!(matches!(
            &part.part,
            VoicePart::Sentence { index, .. } if *index as usize == position
        ));
        assert_eq!(
            (part.recordings_kept, part.recordings_needed, part.to_record),
            (0, 1, true)
        );
    }
    let wake_word = &state.parts[5];
    assert_eq!(
        wake_word.part,
        VoicePart::WakeWord {
            phrase: "Hey Jeff".to_string(),
            assistant: assistant.clone(),
            assistant_name: "Jeff".to_string(),
        }
    );
    assert_eq!(
        (
            wake_word.recordings_kept,
            wake_word.recordings_needed,
            wake_word.to_record
        ),
        (0, 5, true)
    );

    // Submitting everything records the voice.
    let mut recorder = Recorder::new();
    let mut recordings = recorder.wake_words("Hey Jeff", 5);
    recordings.extend(recorder.sentences());
    let first_samples = samples_of(&recordings);
    app.send(&Submit { recordings }).await;
    app.expect::<Done>().await;
    let (state, _) = app.expect::<EnrolmentState>().await;
    let recorded_since = state.recorded_since.expect("the voice is recorded");
    assert!(phrases_to_record(&state).is_empty());
    assert!(state.parts.iter().all(|part| !part.to_record));

    // A new wake phrase is the only thing still to record.
    let _: AssistantChanged = admin
        .ask(&ChangeAssistant {
            assistant,
            draft: draft(&["Hey Jeff", "Hello Jeff"]),
        })
        .await;
    let (state, _) = app.expect::<EnrolmentState>().await;
    assert_eq!(phrases_to_record(&state), vec!["Hello Jeff".to_string()]);
    assert_eq!(state.parts.iter().filter(|part| part.to_record).count(), 1);
    assert_eq!(state.recorded_since, Some(recorded_since));

    // Too few recordings of it are refused, and the old voice is still recognised.
    app.send(&Submit {
        recordings: recorder.wake_words("Hello Jeff", 3),
    })
    .await;
    let (refused, _) = app.expect::<EnrolmentRefused>().await;
    assert_eq!(refused.reason, "too few recordings");
    let (state, _) = app.expect::<EnrolmentState>().await;
    assert_eq!(phrases_to_record(&state), vec!["Hello Jeff".to_string()]);
    let enrolment = server.state.voice.enrolment().unwrap();
    assert_eq!(
        enrolment.identify(&sound(FIRST_SAMPLE), 0.6).await,
        SpeakerMatch::Person(person)
    );

    // The new phrase alone is enough: the rest is kept, and the voiceprint is made from all.
    let hello_jeff = recorder.wake_words("Hello Jeff", 5);
    let hello_jeff_samples = samples_of(&hello_jeff);
    app.send(&Submit {
        recordings: hello_jeff,
    })
    .await;
    app.expect::<Done>().await;
    let (state, _) = app.expect::<EnrolmentState>().await;
    assert!(phrases_to_record(&state).is_empty());
    assert_eq!(state.recorded_since, Some(recorded_since));
    let mut expected: Vec<i16> = first_samples
        .iter()
        .chain(&hello_jeff_samples)
        .copied()
        .collect();
    expected.sort_unstable();
    let mut made_from = samples_per_enrolment
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .clone();
    made_from.sort_unstable();
    assert_eq!(made_from, expected);

    // Recording everything again sets the date to that moment.
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let mut again = recorder.wake_words("Hey Jeff", 5);
    again.extend(recorder.wake_words("Hello Jeff", 5));
    again.extend(recorder.sentences());
    app.send(&Submit { recordings: again }).await;
    app.expect::<Done>().await;
    let (state, _) = app.expect::<EnrolmentState>().await;
    assert!(state.recorded_since.expect("still recorded") > recorded_since);

    // A submit without recordings is refused.
    app.send(&Submit {
        recordings: Vec::new(),
    })
    .await;
    let (refused, _) = app.expect::<EnrolmentRefused>().await;
    assert_eq!(refused.reason, "no recordings");

    drop(app);
    drop(admin);
    server.shutdown().await;
}
