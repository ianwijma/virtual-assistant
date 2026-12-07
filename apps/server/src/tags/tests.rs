//! A voice session with tags, on a device in memory.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::StreamExt;
use heem_core::character::{TagOffer, figure_tags_from_manifest, fire_at_sample};
use heem_core::fakes::{FakeClock, FakeSpeechToText, FakeTextToSpeech};
use heem_core::ports::speech_to_text::SttSettings;
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SAMPLE_RATE};
use heem_protocol::character::{TagEvent, TagMoment};
use heem_protocol::ids::Timestamp;
use heem_protocol::voice::VoiceText;
use heem_voice::stream::{AnswerOutcome, InterruptionSettings, LoudnessGate, VoiceAssistant};
use heem_voice::tts::timings::{estimate_timings, tag_time_ms};
use tokio::sync::mpsc;

use super::{TagLogContext, attach};
use crate::voice::{VoiceParts, VoiceSession, VoiceSink, VoiceTimelines, encode_speech};

const BEE: &str = include_str!("../../../../figures/bee/figure.toml");

/// What the server sent to the device.
enum Sent {
    Binary,
    Message(Envelope),
}

struct CollectingSink(mpsc::UnboundedSender<Sent>);

impl VoiceSink for CollectingSink {
    fn send_binary(&self, _bytes: Vec<u8>) {
        let _ = self.0.send(Sent::Binary);
    }

    fn send(&self, envelope: Envelope) {
        let _ = self.0.send(Sent::Message(envelope));
    }
}

/// Answers with fixed pieces.
struct ScriptedPieces(Vec<&'static str>);

#[async_trait::async_trait]
impl VoiceAssistant for ScriptedPieces {
    async fn answer(&self, _request_text: String) -> Result<Stream<'static, String>, PortError> {
        Ok(boxed(futures::stream::iter(
            self.0
                .iter()
                .map(|piece| (*piece).to_owned())
                .collect::<Vec<_>>(),
        )))
    }

    async fn finish(&self, _outcome: AnswerOutcome) {}
}

/// Passes the clauses to a voice and keeps their texts.
struct RecordingVoice {
    inner: Arc<dyn TextToSpeech>,
    clause_texts: Arc<Mutex<Vec<String>>>,
}

#[async_trait::async_trait]
impl TextToSpeech for RecordingVoice {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let texts = self.clause_texts.clone();
        let clauses = boxed(clauses.inspect(move |clause| {
            texts.lock().unwrap().push(clause.text.clone());
        }));
        self.inner.speak(voice, clauses).await
    }
}

/// A voice with loud sound, three frames to a clause, and no word times.
struct LoudVoiceWithoutTimings;

/// Samples in a clause of `LoudVoiceWithoutTimings`.
fn loud_clause_samples() -> Vec<i16> {
    vec![5000; 3 * FRAME_SAMPLES]
}

#[async_trait::async_trait]
impl TextToSpeech for LoudVoiceWithoutTimings {
    async fn speak(
        &self,
        _voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        Ok(boxed(clauses.map(|clause| {
            SpeechChunk {
                clause: clause.id,
                frames: loud_clause_samples()
                    .chunks(FRAME_SAMPLES)
                    .map(|samples| AudioFrame {
                        samples: samples.to_vec(),
                    })
                    .collect(),
                last: true,
                timings: None,
            }
        })))
    }
}

/// Run one turn with the tags attached, and give everything the device was sent once
/// `tag_events` tag events and `binaries` frames have arrived.
async fn run(
    pieces: Vec<&'static str>,
    tts: Arc<dyn TextToSpeech>,
    tag_events: usize,
    binaries: usize,
) -> Vec<Sent> {
    let offer = TagOffer::new(true, Some(figure_tags_from_manifest(BEE).unwrap()));
    let (sent_tx, mut sent) = mpsc::unbounded_channel();
    let parts = VoiceParts {
        stt: Arc::new(FakeSpeechToText::new("hello", 3)),
        tts,
        timelines: VoiceTimelines::new(),
        voice: Voice {
            id: "test".into(),
            language: "en".into(),
        },
        stt_settings: SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 700,
        },
        assistant: Arc::new(ScriptedPieces(pieces)),
        gate: Box::new(LoudnessGate),
        clock: Arc::new(FakeClock::new(Timestamp(0))),
        interruption: InterruptionSettings {
            interrupt_speech_ms: 500,
            speech_gap_ms: 200,
            false_interruption_silence_ms: 1000,
        },
    };
    let context = TagLogContext {
        assistant: "test".into(),
        figure: Some("bee".into()),
        model: "test".into(),
    };
    let (parts, sink) = attach(parts, Arc::new(CollectingSink(sent_tx)), offer, context);
    let session = VoiceSession::start(parts, sink);
    for _ in 0..5 {
        let samples = (0..FRAME_SAMPLES)
            .map(|n| (8000.0 * (std::f32::consts::TAU * 400.0 * n as f32 / 16_000.0).sin()) as i16)
            .collect();
        session.on_binary(&encode_speech(&AudioFrame { samples }));
    }
    let mut seen = Vec::new();
    while count_tags(&seen) < tag_events
        || seen
            .iter()
            .filter(|sent| matches!(sent, Sent::Binary))
            .count()
            < binaries
    {
        let next = tokio::time::timeout(Duration::from_secs(10), sent.recv())
            .await
            .expect("the server sent what was expected")
            .expect("the sink stays open");
        seen.push(next);
    }
    // Anything sent right after must not add a tag.
    tokio::task::yield_now().await;
    while let Ok(next) = sent.try_recv() {
        seen.push(next);
    }
    seen
}

fn tag_events(seen: &[Sent]) -> Vec<TagEvent> {
    seen.iter()
        .filter_map(|sent| match sent {
            Sent::Message(envelope) => envelope.decode::<TagEvent>()?.ok(),
            Sent::Binary => None,
        })
        .collect()
}

fn count_tags(seen: &[Sent]) -> usize {
    tag_events(seen).len()
}

/// A tag the fake device fired.
#[derive(Debug, PartialEq, Eq)]
struct Fired {
    /// The tag's name.
    tag: String,
    /// Samples played when the event arrived.
    arrived_at: u64,
    /// Samples played when the tag fired.
    fired_at: u64,
}

/// How long after its moment a late tag still fires on the fake device: "just ended" is
/// within the first frames of the next clause. The real rule belongs to the figure thread.
const JUST_ENDED_SAMPLES: u64 = 2 * FRAME_SAMPLES as u64;

/// A device that plays the sound by a fake clock, one sample at a time, and fires each tag
/// when playback reaches its moment. A tag that arrives late, while its clause is still
/// playing or has only just ended, fires at once. A tag for after the answer fires when the
/// last sound has been played.
fn play_on_fake_device(seen: &[Sent]) -> Vec<Fired> {
    let mut played = 0_u64;
    let mut waiting: Vec<(String, u64, u64)> = Vec::new();
    let mut after_answer: Vec<(String, u64)> = Vec::new();
    let mut fired = Vec::new();
    for sent in seen {
        match sent {
            Sent::Binary => {
                for _ in 0..FRAME_SAMPLES {
                    played += 1;
                    waiting.retain(|(tag, arrived_at, due)| {
                        if *due <= played {
                            fired.push(Fired {
                                tag: tag.clone(),
                                arrived_at: *arrived_at,
                                fired_at: played,
                            });
                            false
                        } else {
                            true
                        }
                    });
                }
            }
            Sent::Message(envelope) => {
                let Some(Ok(event)) = envelope.decode::<TagEvent>() else {
                    continue;
                };
                let Some(due) = fire_at_sample(&event.moment, SAMPLE_RATE) else {
                    after_answer.push((event.tag, played));
                    continue;
                };
                if due <= played {
                    // Too late: the moment passed long ago, so the tag is dropped.
                    if played - due <= JUST_ENDED_SAMPLES {
                        fired.push(Fired {
                            tag: event.tag,
                            arrived_at: played,
                            fired_at: played,
                        });
                    }
                } else {
                    waiting.push((event.tag, played, due));
                }
            }
        }
    }
    for (tag, arrived_at) in after_answer {
        fired.push(Fired {
            tag,
            arrived_at,
            fired_at: played,
        });
    }
    fired
}

#[tokio::test]
async fn a_tag_is_stripped_from_speech_and_reaches_the_device_at_its_moment() {
    let clause_texts = Arc::new(Mutex::new(Vec::new()));
    let tts = Arc::new(RecordingVoice {
        inner: Arc::new(FakeTextToSpeech::new()),
        clause_texts: clause_texts.clone(),
    });
    let seen = run(
        vec!["Hello there. That is [[smi", "le]] funny, really."],
        tts,
        1,
        6,
    )
    .await;

    // (a) The tag is in neither the speech nor the text.
    let spoken = clause_texts.lock().unwrap().clone();
    assert_eq!(spoken, ["Hello there.", "That is funny,", "really."]);
    let shown: Vec<VoiceText> = seen
        .iter()
        .filter_map(|sent| match sent {
            Sent::Message(envelope) => envelope.decode::<VoiceText>()?.ok(),
            Sent::Binary => None,
        })
        .collect();
    assert!(
        shown
            .iter()
            .all(|text| !text.append.contains("[[") && !text.append.contains("smile"))
    );

    // (b) One tag, in clause 1, on the word "funny": the third word's time is 40 ms, and
    // clause 0 (two words) came before it.
    let events = tag_events(&seen);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].tag, "smile");
    assert_eq!(events[0].value, None);
    let moment = TagMoment::InClause {
        clause: 1,
        clause_start_sample: 2 * FRAME_SAMPLES as u64,
        at_ms: 40,
    };
    assert_eq!(events[0].moment, moment);

    // (c) The device fires it where "funny" starts: clause 0, then "That is".
    assert_eq!(
        fire_at_sample(&moment, SAMPLE_RATE),
        Some(2 * FRAME_SAMPLES as u64 + 2 * FRAME_SAMPLES as u64)
    );

    // The fake device fires it at that sample of the sound, and not before.
    let fired = play_on_fake_device(&seen);
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].tag, "smile");
    assert_eq!(fired[0].fired_at, 4 * FRAME_SAMPLES as u64);
    assert!(fired[0].arrived_at <= fired[0].fired_at);
}

#[tokio::test]
async fn without_word_times_the_moment_is_estimated_from_the_audio() {
    let seen = run(
        vec!["Hello there. That is [[smi", "le]] funny, really."],
        Arc::new(LoudVoiceWithoutTimings),
        1,
        9,
    )
    .await;
    let events = tag_events(&seen);
    assert_eq!(events.len(), 1);
    let normalised: Vec<f32> = loud_clause_samples()
        .iter()
        .map(|sample| f32::from(*sample) / 32768.0)
        .collect();
    let expected = tag_time_ms(
        &estimate_timings("That is funny,", &normalised, SAMPLE_RATE),
        "That is ".len(),
    );
    assert!(expected > 0);
    assert_eq!(
        events[0].moment,
        TagMoment::InClause {
            clause: 1,
            clause_start_sample: 3 * FRAME_SAMPLES as u64,
            at_ms: expected,
        }
    );
}

#[tokio::test]
async fn tags_at_the_end_come_after_the_answer_and_unknown_tags_never_arrive() {
    let clause_texts = Arc::new(Mutex::new(Vec::new()));
    let tts = Arc::new(RecordingVoice {
        inner: Arc::new(FakeTextToSpeech::new()),
        clause_texts: clause_texts.clone(),
    });
    let seen = run(
        vec!["Bye now. [[wave]][[dance-wild", "ly]]", "[[listen]]"],
        tts,
        2,
        2,
    )
    .await;
    let mut names: Vec<(String, TagMoment)> = tag_events(&seen)
        .into_iter()
        .map(|event| (event.tag, event.moment))
        .collect();
    names.sort_by(|left, right| left.0.cmp(&right.0));
    assert_eq!(
        names,
        [
            ("listen".to_owned(), TagMoment::AfterAnswer),
            ("wave".to_owned(), TagMoment::AfterAnswer),
        ]
    );
    assert_eq!(*clause_texts.lock().unwrap(), ["Bye now."]);
}

/// Keeps the outcome the model's history is told.
struct KeepsOutcome(Arc<Mutex<Option<AnswerOutcome>>>);

#[async_trait::async_trait]
impl VoiceAssistant for KeepsOutcome {
    async fn answer(&self, _request_text: String) -> Result<Stream<'static, String>, PortError> {
        Ok(boxed(futures::stream::iter(vec![
            "[[wave]]Hi. Bye. [[dance-wildly]]".to_owned(),
        ])))
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        *self.0.lock().unwrap() = Some(outcome);
    }
}

/// Gives one answer with a tag and two clauses.
struct AnswersWithSilentClause(Arc<Mutex<Option<AnswerOutcome>>>);

#[async_trait::async_trait]
impl VoiceAssistant for AnswersWithSilentClause {
    async fn answer(&self, _request_text: String) -> Result<Stream<'static, String>, PortError> {
        Ok(boxed(futures::stream::iter(vec![
            "[[wave]]Hi. Ready.".to_owned(),
        ])))
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        *self.0.lock().unwrap() = Some(outcome);
    }
}

#[tokio::test]
async fn a_completed_answer_with_a_silent_clause_keeps_the_tags_of_heard_clauses() {
    let told = Arc::new(Mutex::new(None));
    let ledger = Arc::new(Mutex::new(super::AnswerTags::default()));
    let (sent_tx, _sent) = mpsc::unbounded_channel();
    let context = TagLogContext {
        assistant: "test".into(),
        figure: Some("bee".into()),
        model: "test".into(),
    };
    let assistant = super::TaggedAssistant::new(
        Arc::new(AnswersWithSilentClause(told.clone())),
        ledger.clone(),
        Arc::new(TagOffer::new(
            true,
            Some(figure_tags_from_manifest(BEE).unwrap()),
        )),
        Arc::new(super::TagSink::new(Arc::new(CollectingSink(sent_tx)))),
        context,
    );
    let mut pieces = assistant.answer("hello".into()).await.unwrap();
    while pieces.next().await.is_some() {}
    {
        let mut ledger = ledger.lock().unwrap();
        ledger.note_clause(1, "Hi.");
        ledger.note_clause(2, "Ready.");
        ledger.mark_silent(2);
    }
    assistant
        .finish(AnswerOutcome::Completed {
            answer_text: "Hi.".into(),
        })
        .await;
    assert_eq!(
        *told.lock().unwrap(),
        Some(AnswerOutcome::Completed {
            answer_text: "[[wave]]Hi.".into()
        })
    );
}

#[tokio::test]
async fn after_an_interruption_the_history_keeps_the_tags_of_heard_clauses_only() {
    let told = Arc::new(Mutex::new(None));
    let (sent_tx, _sent) = mpsc::unbounded_channel();
    let context = TagLogContext {
        assistant: "test".into(),
        figure: Some("bee".into()),
        model: "test".into(),
    };
    let assistant = super::TaggedAssistant::new(
        Arc::new(KeepsOutcome(told.clone())),
        Arc::new(Mutex::new(super::AnswerTags::default())),
        Arc::new(TagOffer::new(
            true,
            Some(figure_tags_from_manifest(BEE).unwrap()),
        )),
        Arc::new(super::TagSink::new(Arc::new(CollectingSink(sent_tx)))),
        context,
    );
    let mut pieces = assistant.answer("hello".into()).await.unwrap();
    while pieces.next().await.is_some() {}
    assistant
        .finish(AnswerOutcome::Interrupted {
            heard_text: "Hi.".into(),
        })
        .await;
    assert_eq!(
        *told.lock().unwrap(),
        Some(AnswerOutcome::Interrupted {
            heard_text: "[[wave]]Hi.".into()
        })
    );
}
