//! A voice session with tags, on a device in memory.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::StreamExt;
use heem_core::character::{
    TagLogContext, TagOffer, VoiceExpression, figure_tags_from_manifest, fire_at_sample,
};
use heem_core::fakes::{FakeClock, FakeSpeechToText, FakeTextToSpeech};
use heem_core::ports::speech_to_text::SttSettings;
use heem_core::ports::text_to_speech::{
    Clause, ClauseTimings, ExpressionTime, PlacedExpression, SpeechChunk, TextToSpeech,
    TimingSource, Voice, WordTime,
};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES as MICROPHONE_SAMPLES};
use heem_protocol::audio::{SPEECH_FRAME_SAMPLES as FRAME_SAMPLES, SPEECH_SAMPLE_RATE};
use heem_protocol::character::{TagEvent, TagMoment};
use heem_protocol::ids::Timestamp;
use heem_protocol::voice::VoiceText;
use heem_voice::stream::{
    AnswerOutcome, AnswerStart, InterruptionSettings, LoudnessGate, SummonCheck, SummonVerdict,
    VoiceAssistant,
};
use heem_voice::tts::timings::{estimate_timings, tag_time_ms};
use tokio::sync::mpsc;

use super::attach;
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

/// Every heard turn is for the assistant.
struct AlwaysForAssistant;

#[async_trait::async_trait]
impl SummonCheck for AlwaysForAssistant {
    async fn check(&self, heard_text: &str, _utterance: &[AudioFrame]) -> SummonVerdict {
        SummonVerdict::ForAssistant {
            request_text: heard_text.to_owned(),
        }
    }
}

/// An answer of these pieces, in the voice "test", with the session's offer.
fn answer_start(pieces: Vec<String>) -> AnswerStart {
    answer_start_with_offer(pieces, None)
}

/// An answer of these pieces, in the voice "test", with its own offer.
fn answer_start_with_offer(pieces: Vec<String>, tag_offer: Option<TagOffer>) -> AnswerStart {
    AnswerStart {
        pieces: boxed(futures::stream::iter(pieces)),
        voice: Voice {
            id: "test".into(),
            language: "en".into(),
            ..Voice::default()
        },
        tag_offer: tag_offer.map(|offer| {
            let context = TagLogContext {
                assistant: "test".into(),
                figure: None,
                model: "test".into(),
            };
            (offer, context)
        }),
        request_id: None,
    }
}

/// Answers with fixed pieces.
struct ScriptedPieces(Vec<&'static str>);

#[async_trait::async_trait]
impl VoiceAssistant for ScriptedPieces {
    async fn answer(&self, _request_text: String) -> Result<AnswerStart, PortError> {
        Ok(answer_start(
            self.0.iter().map(|piece| (*piece).to_owned()).collect(),
        ))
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
                restarts: false,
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
    let offer = TagOffer::new(true, Some(figure_tags_from_manifest(BEE, &[]).unwrap()));
    let (sent_tx, mut sent) = mpsc::unbounded_channel();
    let parts = VoiceParts {
        stt: Arc::new(FakeSpeechToText::new("hello", 3)),
        tts,
        timelines: VoiceTimelines::new(
            crate::db::Database::open_in_memory().unwrap(),
            Arc::new(FakeClock::new(Timestamp(0))),
        ),
        stt_settings: SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 700,
        },
        assistant: Arc::new(ScriptedPieces(pieces)),
        summon_check: Arc::new(AlwaysForAssistant),
        gate: Box::new(LoudnessGate),
        clock: Arc::new(FakeClock::new(Timestamp(0))),
        interruption: InterruptionSettings {
            interrupt_speech_ms: 500,
            speech_gap_ms: 200,
            false_interruption_silence_ms: 1000,
        },
        request_writer: None,
    };
    let context = TagLogContext {
        assistant: "test".into(),
        figure: Some("bee".into()),
        model: "test".into(),
    };
    let (parts, sink) = attach(parts, Arc::new(CollectingSink(sent_tx)), offer, context);
    let session = VoiceSession::start(parts, sink);
    for _ in 0..5 {
        let samples = (0..MICROPHONE_SAMPLES)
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
                let Some(due) = fire_at_sample(&event.moment, SPEECH_SAMPLE_RATE) else {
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
        fire_at_sample(&moment, SPEECH_SAMPLE_RATE),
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
        &estimate_timings("That is funny,", &normalised, SPEECH_SAMPLE_RATE),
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
    async fn answer(&self, _request_text: String) -> Result<AnswerStart, PortError> {
        Ok(answer_start(vec![
            "[[wave]]Hi. Bye. [[dance-wildly]]".to_owned(),
        ]))
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        *self.0.lock().unwrap() = Some(outcome);
    }
}

/// Gives one answer with a tag and two clauses.
struct AnswersWithSilentClause(Arc<Mutex<Option<AnswerOutcome>>>);

#[async_trait::async_trait]
impl VoiceAssistant for AnswersWithSilentClause {
    async fn answer(&self, _request_text: String) -> Result<AnswerStart, PortError> {
        Ok(answer_start(vec!["[[wave]]Hi. Ready.".to_owned()]))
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
            Some(figure_tags_from_manifest(BEE, &[]).unwrap()),
        )),
        Arc::new(super::TagSink::new(Arc::new(CollectingSink(sent_tx)))),
        context,
    );
    let mut pieces = assistant.answer("hello".into()).await.unwrap().pieces;
    while pieces.next().await.is_some() {}
    {
        let mut ledger = ledger.lock().unwrap();
        ledger.note_clause(1, "Hi.");
        ledger.note_clause(2, "Ready.");
        ledger.finish_clause(1, false);
        ledger.finish_clause(2, true);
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
            Some(figure_tags_from_manifest(BEE, &[]).unwrap()),
        )),
        Arc::new(super::TagSink::new(Arc::new(CollectingSink(sent_tx)))),
        context,
    );
    let mut pieces = assistant.answer("hello".into()).await.unwrap().pieces;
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

/// Gives one scripted reply and keeps the outcome the model's history is told.
struct AnswersWith(&'static str, Arc<Mutex<Option<AnswerOutcome>>>);

#[async_trait::async_trait]
impl VoiceAssistant for AnswersWith {
    async fn answer(&self, _request_text: String) -> Result<AnswerStart, PortError> {
        Ok(answer_start(vec![self.0.to_owned()]))
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        *self.1.lock().unwrap() = Some(outcome);
    }
}

/// Gives a reply with a wave tag twice: the first answer offers no figure tags, the second
/// offers the bee's.
struct AnswersWithOwnOffers(Mutex<u32>);

#[async_trait::async_trait]
impl VoiceAssistant for AnswersWithOwnOffers {
    async fn answer(&self, _request_text: String) -> Result<AnswerStart, PortError> {
        let mut answers = self.0.lock().unwrap();
        *answers += 1;
        let figure_tags = (*answers == 2).then(|| figure_tags_from_manifest(BEE, &[]).unwrap());
        Ok(answer_start_with_offer(
            vec!["[[wave]]Hi.".to_owned()],
            Some(TagOffer::new(true, figure_tags)),
        ))
    }

    async fn finish(&self, _outcome: AnswerOutcome) {}
}

#[tokio::test]
async fn each_answer_checks_its_tags_against_its_own_offer() {
    let ledger = Arc::new(Mutex::new(super::AnswerTags::default()));
    let (sent_tx, _sent) = mpsc::unbounded_channel();
    let context = TagLogContext {
        assistant: "test".into(),
        figure: Some("bee".into()),
        model: "test".into(),
    };
    // The session's offer would keep the wave in both answers.
    let assistant = super::TaggedAssistant::new(
        Arc::new(AnswersWithOwnOffers(Mutex::new(0))),
        ledger.clone(),
        Arc::new(TagOffer::new(
            true,
            Some(figure_tags_from_manifest(BEE, &[]).unwrap()),
        )),
        Arc::new(super::TagSink::new(Arc::new(CollectingSink(sent_tx)))),
        context,
    );
    let mut kept_counts = Vec::new();
    for _ in 0..2 {
        let mut start = assistant.answer("hello".into()).await.unwrap();
        while start.pieces.next().await.is_some() {}
        kept_counts.push(ledger.lock().unwrap().kept().len());
    }
    assert_eq!(kept_counts, [0, 1]);
}

/// Give `reply`, note its `clauses` for the voice (a clause named in `silent` gets no
/// sound) and finish with `outcome`. Gives what the model's history was told.
async fn history_after(
    reply: &'static str,
    clauses: &[&str],
    silent: &[u32],
    outcome: AnswerOutcome,
) -> AnswerOutcome {
    let told = Arc::new(Mutex::new(None));
    let ledger = Arc::new(Mutex::new(super::AnswerTags::default()));
    let (sent_tx, _sent) = mpsc::unbounded_channel();
    let context = TagLogContext {
        assistant: "test".into(),
        figure: Some("bee".into()),
        model: "test".into(),
    };
    let assistant = super::TaggedAssistant::new(
        Arc::new(AnswersWith(reply, told.clone())),
        ledger.clone(),
        Arc::new(TagOffer::new(
            true,
            Some(figure_tags_from_manifest(BEE, &[]).unwrap()),
        )),
        Arc::new(super::TagSink::new(Arc::new(CollectingSink(sent_tx)))),
        context,
    );
    let mut pieces = assistant.answer("hello".into()).await.unwrap().pieces;
    while pieces.next().await.is_some() {}
    {
        let mut ledger = ledger.lock().unwrap();
        for (index, clause) in clauses.iter().enumerate() {
            ledger.note_clause(index as u32 + 1, clause);
        }
        // What the voice did: each clause got its last chunk, with or without sound.
        for index in 0..clauses.len() {
            let id = index as u32 + 1;
            ledger.finish_clause(id, silent.contains(&id));
        }
    }
    assistant.finish(outcome).await;
    let told = told.lock().unwrap().clone();
    told.expect("the history was told")
}

#[tokio::test]
async fn the_history_leaves_out_clauses_without_sound() {
    let told = history_after(
        "[[wave]]Hi. Ready. Bye.",
        &["Hi.", "Ready.", "Bye."],
        &[2],
        AnswerOutcome::Completed {
            answer_text: "Hi. Bye.".into(),
        },
    )
    .await;
    assert_eq!(
        told,
        AnswerOutcome::Completed {
            answer_text: "[[wave]]Hi. Bye.".into()
        }
    );
}

#[tokio::test]
async fn the_history_leaves_out_tags_over_the_limit() {
    let told = history_after(
        "[[smile]]Hi [[wink]]there [[nod]]friend.",
        &["Hi there friend."],
        &[],
        AnswerOutcome::Completed {
            answer_text: "Hi there friend.".into(),
        },
    )
    .await;
    let AnswerOutcome::Completed { answer_text } = told else {
        panic!("completed");
    };
    assert!(answer_text.contains("[[smile]]") && answer_text.contains("[[wink]]"));
    assert!(!answer_text.contains("nod"), "{answer_text}");
}

#[tokio::test]
async fn a_reply_of_only_tags_or_an_interruption_in_the_first_clause_keeps_no_text() {
    let told = history_after(
        "[[wave]]",
        &[],
        &[],
        AnswerOutcome::Completed {
            answer_text: String::new(),
        },
    )
    .await;
    assert_eq!(
        told,
        AnswerOutcome::Completed {
            answer_text: "[[wave]]".into()
        }
    );
    let told = history_after(
        "Hi. [[wave]]Bye.",
        &["Hi.", "Bye."],
        &[],
        AnswerOutcome::Interrupted {
            heard_text: String::new(),
        },
    )
    .await;
    assert_eq!(
        told,
        AnswerOutcome::Interrupted {
            heard_text: String::new()
        }
    );
}

#[tokio::test]
async fn without_word_times_a_tag_in_a_long_word_fires_partway_through_it() {
    let seen = run(
        vec!["Supercalifragilistic[[smile]]expialidocious."],
        Arc::new(LoudVoiceWithoutTimings),
        1,
        3,
    )
    .await;
    let events = tag_events(&seen);
    assert_eq!(events.len(), 1);
    let clause_ms = 3.0 * FRAME_SAMPLES as f64 * 1000.0 / f64::from(SPEECH_SAMPLE_RATE);
    let expected = (clause_ms * 20.0 / 35.0) as u32;
    let TagMoment::InClause { at_ms, .. } = events[0].moment else {
        panic!("in a clause");
    };
    assert_eq!(at_ms, expected);
    assert!(at_ms > 0);
}

#[tokio::test]
async fn an_early_listen_is_not_kept_when_the_answer_is_interrupted() {
    let told = history_after(
        "[[listen]] Ready? Then go.",
        &["Ready?", "Then go."],
        &[],
        AnswerOutcome::Interrupted {
            heard_text: "Ready?".into(),
        },
    )
    .await;
    assert_eq!(
        told,
        AnswerOutcome::Interrupted {
            heard_text: "Ready?".into()
        }
    );
}

#[tokio::test]
async fn the_tag_of_a_clause_without_sound_is_not_kept_before_its_space() {
    let told = history_after(
        "[[wave]] Hello. Bye.",
        &["Hello.", "Bye."],
        &[1],
        AnswerOutcome::Completed {
            answer_text: "Bye.".into(),
        },
    )
    .await;
    assert_eq!(
        told,
        AnswerOutcome::Completed {
            answer_text: "Bye.".into()
        }
    );
}

/// A loud voice, three frames to a clause, that gives these word times for every clause.
struct LoudVoiceWithTimings(ClauseTimings);

#[async_trait::async_trait]
impl TextToSpeech for LoudVoiceWithTimings {
    async fn speak(
        &self,
        _voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let timings = self.0.clone();
        Ok(boxed(clauses.map(move |clause| {
            SpeechChunk {
                clause: clause.id,
                frames: loud_clause_samples()
                    .chunks(FRAME_SAMPLES)
                    .map(|samples| AudioFrame {
                        samples: samples.to_vec(),
                    })
                    .collect(),
                last: true,
                restarts: false,
                timings: Some(timings.clone()),
            }
        })))
    }
}

#[tokio::test]
async fn estimated_or_unaligned_word_times_fall_back_to_the_tags_own_place() {
    let word = |text_start, text_end, start_ms| WordTime {
        text_start,
        text_end,
        start_ms,
    };
    let clause_ms = 3.0 * FRAME_SAMPLES as f64 * 1000.0 / f64::from(SPEECH_SAMPLE_RATE);
    // "Good" is 4 of the 12 characters of "Good morning".
    let expected = (clause_ms * (4.0 / 12.0)) as u32;
    let unaligned = ClauseTimings {
        words: vec![word(0, 4, 0)],
        expressions: Vec::new(),
        source: TimingSource::Voice,
    };
    let estimated = ClauseTimings {
        words: vec![word(0, 4, 0), word(5, 12, 55)],
        expressions: Vec::new(),
        source: TimingSource::Estimate,
    };
    for timings in [unaligned, estimated] {
        let seen = run(
            vec!["Good[[smile]] morning"],
            Arc::new(LoudVoiceWithTimings(timings)),
            1,
            3,
        )
        .await;
        let events = tag_events(&seen);
        let TagMoment::InClause { at_ms, .. } = events[0].moment else {
            panic!("in a clause");
        };
        assert_eq!(at_ms, expected);
    }
}

#[tokio::test]
async fn the_figure_laughs_when_the_voice_does_and_not_at_the_next_word() {
    let timings = ClauseTimings {
        words: vec![WordTime {
            text_start: 5,
            text_end: 12,
            start_ms: 55,
        }],
        expressions: vec![ExpressionTime {
            placed: PlacedExpression {
                place: 5,
                expression: VoiceExpression::Laugh,
            },
            start_ms: 15,
        }],
        source: TimingSource::Voice,
    };
    let seen = run(
        vec!["Good [[laugh]] [[wink]] morning"],
        Arc::new(LoudVoiceWithTimings(timings)),
        2,
        3,
    )
    .await;
    let times: Vec<(String, u32)> = tag_events(&seen)
        .into_iter()
        .map(|event| match event.moment {
            TagMoment::InClause { at_ms, .. } => (event.tag, at_ms),
            _ => panic!("in a clause"),
        })
        .collect();
    assert_eq!(times, [("laugh".to_owned(), 15), ("wink".to_owned(), 55)]);
}

#[tokio::test]
async fn a_pause_is_silence_in_the_sound_and_moves_the_tags_after_it() {
    let ledger = Arc::new(Mutex::new(super::AnswerTags::default()));
    let (sent_tx, mut sent) = mpsc::unbounded_channel();
    let sink = Arc::new(super::TagSink::new(Arc::new(CollectingSink(sent_tx))));
    let assistant = super::TaggedAssistant::new(
        Arc::new(AnswersWith(
            "[[pause:100]][[smile]]One. Two [[pause:200]] [[wink]] three. [[pause:300]]",
            Arc::default(),
        )),
        ledger.clone(),
        Arc::new(TagOffer::new(
            true,
            Some(figure_tags_from_manifest(BEE, &[]).unwrap()),
        )),
        sink.clone(),
        TagLogContext {
            assistant: "test".into(),
            figure: Some("bee".into()),
            model: "test".into(),
        },
    );
    let mut pieces = assistant.answer("hello".into()).await.unwrap().pieces;
    while pieces.next().await.is_some() {}

    let clause = |id, text: &str| Clause {
        id,
        text: text.to_owned(),
        ..Clause::default()
    };
    let speech = super::TaggedSpeech::new(Arc::new(LoudVoiceWithoutTimings), ledger, sink);
    let voice = Voice {
        id: "test".into(),
        language: "en".into(),
        ..Voice::default()
    };
    let clauses = boxed(futures::stream::iter([
        clause(0, "One."),
        clause(1, "Two three."),
    ]));
    let chunks: Vec<SpeechChunk> = speech.speak(voice, clauses).await.unwrap().collect().await;

    // Each clause has three loud frames: 100 ms (5 frames) and 200 ms (10) come with them,
    // and the pause after the last word adds nothing.
    let frame_counts: Vec<usize> = chunks.iter().map(|chunk| chunk.frames.len()).collect();
    assert_eq!(frame_counts, [8, 13]);
    let is_silent = |frame: &AudioFrame| frame.samples.iter().all(|sample| *sample == 0);
    assert!(chunks[0].frames[..5].iter().all(is_silent));
    assert!(!is_silent(&chunks[0].frames[5]));
    assert!(!is_silent(&chunks[1].frames[0]));

    let mut seen = Vec::new();
    while let Ok(next) = sent.try_recv() {
        seen.push(next);
    }
    let events = tag_events(&seen);
    // The device hears of the smile and the wink only. "three." starts at 4 of the 10
    // characters of 60 ms, and the wink comes after the 200 ms of silence.
    let moments: Vec<(&str, TagMoment)> = events
        .iter()
        .map(|event| (event.tag.as_str(), event.moment))
        .collect();
    assert_eq!(
        moments,
        [
            (
                "smile",
                TagMoment::InClause {
                    clause: 0,
                    clause_start_sample: 0,
                    at_ms: 100,
                }
            ),
            (
                "wink",
                TagMoment::InClause {
                    clause: 1,
                    clause_start_sample: 8 * FRAME_SAMPLES as u64,
                    at_ms: 24 + 200,
                }
            ),
        ]
    );
}

/// What a voice does in a clause: the clause's number, the place and the expression.
type HeardExpressions = Arc<Mutex<Vec<(u32, usize, VoiceExpression)>>>;

#[tokio::test]
async fn a_whisper_goes_on_until_the_sentence_ends_and_only_the_figure_hears_of_a_laugh() {
    /// Keeps the expressions of the clauses it is given.
    struct ExpressiveVoice(HeardExpressions);

    #[async_trait::async_trait]
    impl TextToSpeech for ExpressiveVoice {
        async fn speak(
            &self,
            voice: Voice,
            clauses: Stream<'static, Clause>,
        ) -> Result<Stream<'static, SpeechChunk>, PortError> {
            let heard = self.0.clone();
            let clauses = boxed(clauses.inspect(move |clause| {
                heard.lock().unwrap().extend(
                    clause
                        .expressions
                        .iter()
                        .map(|one| (clause.id, one.place, one.expression)),
                );
            }));
            LoudVoiceWithoutTimings.speak(voice, clauses).await
        }
    }

    let ledger = Arc::new(Mutex::new(super::AnswerTags::default()));
    let (sent_tx, mut sent) = mpsc::unbounded_channel();
    let sink = Arc::new(super::TagSink::new(Arc::new(CollectingSink(sent_tx))));
    let bee = figure_tags_from_manifest(BEE, &[]).unwrap();
    let assistant = super::TaggedAssistant::new(
        Arc::new(AnswersWith(
            "[[whisper]]Between us, it is late. Well, [[laugh]]good night. [[sigh]]",
            Arc::default(),
        )),
        ledger.clone(),
        Arc::new(TagOffer::new(true, Some(bee)).with_voice_expressions()),
        sink.clone(),
        TagLogContext {
            assistant: "test".into(),
            figure: Some("bee".into()),
            model: "test".into(),
        },
    );
    let mut pieces = assistant.answer("hello".into()).await.unwrap().pieces;
    while pieces.next().await.is_some() {}

    let texts = ["Between us,", "it is late.", "Well,", "good night."];
    let clauses: Vec<Clause> = (0..)
        .zip(texts)
        .map(|(id, text)| Clause {
            id,
            text: text.to_owned(),
            ..Clause::default()
        })
        .collect();
    let heard = HeardExpressions::default();
    let speech = super::TaggedSpeech::new(Arc::new(ExpressiveVoice(heard.clone())), ledger, sink);
    let chunks = speech
        .speak(Voice::default(), boxed(futures::stream::iter(clauses)))
        .await
        .unwrap();
    assert_eq!(chunks.count().await, 4);

    assert_eq!(
        *heard.lock().unwrap(),
        [
            (0, 0, VoiceExpression::Whisper),
            (1, 0, VoiceExpression::Whisper),
            (3, 0, VoiceExpression::Laugh),
        ]
    );
    let mut seen = Vec::new();
    while let Ok(next) = sent.try_recv() {
        seen.push(next);
    }
    let told: Vec<String> = tag_events(&seen)
        .into_iter()
        .map(|event| event.tag)
        .collect();
    assert_eq!(told, ["laugh"]);
}

#[tokio::test]
async fn a_held_piece_is_dropped_when_another_voice_starts_the_clause_again() {
    /// Gives two frames of each clause, then the whole clause with another voice.
    struct ChangesVoice;

    #[async_trait::async_trait]
    impl TextToSpeech for ChangesVoice {
        async fn speak(
            &self,
            _voice: Voice,
            clauses: Stream<'static, Clause>,
        ) -> Result<Stream<'static, SpeechChunk>, PortError> {
            Ok(boxed(clauses.flat_map(|clause| {
                let chunk = |sample, frame_count, last| SpeechChunk {
                    clause: clause.id,
                    frames: vec![
                        AudioFrame {
                            samples: vec![sample; FRAME_SAMPLES],
                        };
                        frame_count
                    ],
                    last,
                    restarts: last,
                    timings: last.then(|| ClauseTimings {
                        // "three" starts 20 ms into the new voice, after 40 ms of the old.
                        words: vec![WordTime {
                            text_start: 4,
                            text_end: 9,
                            start_ms: 60,
                        }],
                        expressions: Vec::new(),
                        source: TimingSource::Voice,
                    }),
                };
                futures::stream::iter([chunk(9000, 2, false), chunk(5000, 3, true)])
            })))
        }
    }

    let ledger = Arc::new(Mutex::new(super::AnswerTags::default()));
    let tag = |name: &str, value: Option<&str>| heem_core::character::PlacedTag {
        offset: 4,
        tag: heem_core::character::ReplyTag {
            name: name.into(),
            value: value.map(Into::into),
        },
    };
    {
        use heem_core::character::{OfferedTag, SystemTag};
        let mut ledger = ledger.lock().unwrap();
        ledger.keep(
            tag("pause", Some("100")),
            OfferedTag::System(SystemTag::Pause { ms: 100 }),
        );
        ledger.push_text("Two three.");
    }
    let (sent_tx, _sent) = mpsc::unbounded_channel();
    let sink = Arc::new(super::TagSink::new(Arc::new(CollectingSink(sent_tx))));
    let speech = super::TaggedSpeech::new(Arc::new(ChangesVoice), ledger, sink);
    let voice = Voice {
        id: "test".into(),
        language: "en".into(),
        ..Voice::default()
    };
    let clauses = boxed(futures::stream::iter([Clause {
        id: 0,
        text: "Two three.".into(),
        ..Clause::default()
    }]));
    let chunks: Vec<SpeechChunk> = speech.speak(voice, clauses).await.unwrap().collect().await;
    assert!(chunks[0].frames.is_empty());
    // Three frames of the new voice and five of silence; nothing of the old voice.
    let last = &chunks[1];
    assert_eq!(last.frames.len(), 8);
    let samples = || last.frames.iter().flat_map(|frame| &frame.samples);
    assert!(samples().all(|sample| [0, 5000].contains(sample)));
    assert_eq!(last.timings.as_ref().unwrap().words[0].start_ms, 120);
}

#[tokio::test]
async fn an_interrupted_answer_never_keeps_the_end_tags_in_the_history() {
    let told = history_after(
        "Hi. Ready. [[listen]]",
        &["Hi.", "Ready."],
        &[2],
        AnswerOutcome::Interrupted {
            heard_text: "Hi.".into(),
        },
    )
    .await;
    assert_eq!(
        told,
        AnswerOutcome::Interrupted {
            heard_text: "Hi.".into()
        }
    );
}
