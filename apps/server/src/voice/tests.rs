//! A device connection in memory: the sink collects what the server sends.
//! Nothing here waits for a clock. The tests wait for what the server sends,
//! and the timeout is only a guard against a hang.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::StreamExt;
use heem_core::fakes::{FakeClock, FakeSpeechToText, FakeTextToSpeech};
use heem_core::ports::sound::PlaybackPosition;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::{
    Clause, ClauseTimings, SpeechChunk, TextToSpeech, TimingSource, Voice, WordTime,
};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::Envelope;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SPEECH_FRAME_SAMPLES};
use heem_protocol::ids::Timestamp;
use heem_protocol::push_to_talk::PushToTalkChange;
use heem_protocol::voice::{DeviceState, Speaker, VoiceState, VoiceText};
use heem_voice::stream::{
    AnswerOutcome, AnswerStart, InterruptionSettings, LoudnessGate, RequestTimeline, SummonCheck,
    SummonVerdict, TimelineStep, VoiceAssistant,
};
use tokio::sync::mpsc;

use super::session::WAITING_FRAMES;
use super::*;
use crate::db::Database;

/// What the server sent to the device.
#[derive(Debug)]
enum Sent {
    Binary(Vec<u8>),
    Message(Envelope),
}

struct CollectingSink(mpsc::UnboundedSender<Sent>);

impl VoiceSink for CollectingSink {
    fn send_binary(&self, bytes: Vec<u8>) {
        let _ = self.0.send(Sent::Binary(bytes));
    }

    fn send(&self, envelope: Envelope) {
        let _ = self.0.send(Sent::Message(envelope));
    }
}

/// Every heard turn is for the assistant.
struct AlwaysForAssistant;

#[async_trait::async_trait]
impl SummonCheck for AlwaysForAssistant {
    async fn check(
        &self,
        heard_text: &str,
        _utterance: &[heem_protocol::audio::AudioFrame],
    ) -> SummonVerdict {
        SummonVerdict::ForAssistant {
            request_text: heard_text.to_owned(),
        }
    }
}

/// Every heard turn is for the assistant, and what the key's hold said is noted.
#[derive(Default)]
struct NotesTheHold(Mutex<Vec<String>>);

#[async_trait::async_trait]
impl SummonCheck for NotesTheHold {
    async fn check(
        &self,
        heard_text: &str,
        _utterance: &[heem_protocol::audio::AudioFrame],
    ) -> SummonVerdict {
        self.0.lock().unwrap().push(format!("check:{heard_text}"));
        SummonVerdict::ForAssistant {
            request_text: heard_text.to_owned(),
        }
    }

    async fn on_push_to_talk_ended(&self, _cancelled: bool) {
        self.0.lock().unwrap().push("ended".into());
    }
}

/// Answers with fixed pieces and reports how each answer ended.
struct ScriptedAssistant(mpsc::UnboundedSender<AnswerOutcome>);

#[async_trait::async_trait]
impl VoiceAssistant for ScriptedAssistant {
    async fn answer(&self, _request_text: String) -> Result<AnswerStart, PortError> {
        Ok(AnswerStart {
            pieces: boxed(futures::stream::iter(vec![
                "One two. ".to_owned(),
                "Three four.".to_owned(),
            ])),
            voice: Voice {
                id: "test".into(),
                language: "en".into(),
                ..Voice::default()
            },
            tag_offer: None,
            request_id: None,
        })
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        let _ = self.0.send(outcome);
    }
}

/// Hears the request after `after_frames` frames, and keeps every frame it
/// receives, stream by stream.
struct RecordingStt {
    after_frames: usize,
    received: Arc<Mutex<Vec<Vec<AudioFrame>>>>,
}

#[async_trait::async_trait]
impl SpeechToText for RecordingStt {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let stream_index = {
            let mut received = self.received.lock().unwrap();
            received.push(Vec::new());
            received.len() - 1
        };
        let received = self.received.clone();
        let audio = boxed(audio.inspect(move |frame| {
            received.lock().unwrap()[stream_index].push(frame.clone());
        }));
        let after_frames = self.after_frames;
        let waiting: VecDeque<SttEvent> = VecDeque::from([
            SttEvent::SpeechStarted,
            SttEvent::EndOfTurn {
                text: "hello".into(),
            },
        ]);
        // The stream goes on reading the audio, so every frame is recorded.
        Ok(boxed(futures::stream::unfold(
            (audio, 0usize, waiting),
            move |(mut audio, mut seen, mut waiting)| async move {
                loop {
                    if seen >= after_frames
                        && let Some(event) = waiting.pop_front()
                    {
                        return Some((event, (audio, seen, waiting)));
                    }
                    audio.next().await?;
                    seen += 1;
                }
            },
        )))
    }
}

/// A voice whose every word is a frame of its own level:
/// 1000 + 100 * clause + word.
struct MarkedVoice;

#[async_trait::async_trait]
impl TextToSpeech for MarkedVoice {
    async fn speak(
        &self,
        _voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        Ok(boxed(clauses.map(|clause| {
            let mut frames = Vec::new();
            let mut words = Vec::new();
            for (word_index, word) in clause.text.split_whitespace().enumerate() {
                let text_start = word.as_ptr() as usize - clause.text.as_ptr() as usize;
                words.push(WordTime {
                    text_start,
                    text_end: text_start + word.len(),
                    start_ms: word_index as u32 * 20,
                });
                frames.push(marked_frame(clause.id, word_index));
            }
            SpeechChunk {
                clause: clause.id,
                frames,
                last: true,
                restarts: false,
                timings: Some(ClauseTimings {
                    words,
                    expressions: Vec::new(),
                    source: TimingSource::Voice,
                }),
            }
        })))
    }
}

fn marked_frame(clause: u32, word_index: usize) -> AudioFrame {
    AudioFrame {
        samples: vec![1000 + 100 * clause as i16 + word_index as i16; SPEECH_FRAME_SAMPLES],
    }
}

struct Device {
    session: VoiceSession,
    sent: mpsc::UnboundedReceiver<Sent>,
    outcomes: mpsc::UnboundedReceiver<AnswerOutcome>,
    seen: Vec<Sent>,
    timelines: VoiceTimelines,
    /// How many frames of the request were said so far.
    frames_said: usize,
}

fn device() -> Device {
    device_with(
        Arc::new(FakeSpeechToText::new("hello", 3)),
        Arc::new(FakeTextToSpeech::new()),
        timelines(),
    )
}

/// A store over a fresh in-memory database.
fn timelines() -> VoiceTimelines {
    VoiceTimelines::new(
        Database::open_in_memory().unwrap(),
        Arc::new(FakeClock::new(Timestamp(0))),
    )
}

fn device_with(
    stt: Arc<dyn SpeechToText>,
    tts: Arc<dyn TextToSpeech>,
    timelines: VoiceTimelines,
) -> Device {
    device_with_check(stt, tts, timelines, Arc::new(AlwaysForAssistant))
}

fn device_with_check(
    stt: Arc<dyn SpeechToText>,
    tts: Arc<dyn TextToSpeech>,
    timelines: VoiceTimelines,
    summon_check: Arc<dyn SummonCheck>,
) -> Device {
    let (sent_tx, sent) = mpsc::unbounded_channel();
    let (outcome_tx, outcomes) = mpsc::unbounded_channel();
    let session = VoiceSession::start(
        VoiceParts {
            stt,
            tts,
            timelines: timelines.clone(),
            stt_settings: SttSettings {
                language: "en".into(),
                early_end_ms: 300,
                end_ms: 700,
            },
            assistant: Arc::new(ScriptedAssistant(outcome_tx)),
            summon_check,
            gate: Box::new(LoudnessGate),
            clock: Arc::new(FakeClock::new(Timestamp(0))),
            // Small numbers, so the test stays short.
            interruption: InterruptionSettings {
                interrupt_speech_ms: 500,
                speech_gap_ms: 200,
                false_interruption_silence_ms: 1000,
            },
            request_writer: None,
        },
        Arc::new(CollectingSink(sent_tx)),
    );
    Device {
        session,
        sent,
        outcomes,
        seen: Vec::new(),
        timelines,
        frames_said: 0,
    }
}

impl Device {
    /// Send 20 ms frames of a 400 Hz tone as binary messages. Each frame has
    /// a level of its own, so a frame can be told from another. Gives the
    /// frames that were sent.
    fn say(&mut self, frames: usize) -> Vec<AudioFrame> {
        let mut said = Vec::new();
        for _ in 0..frames {
            let amplitude = 8000.0 + 10.0 * self.frames_said as f32;
            self.frames_said += 1;
            let samples = (0..FRAME_SAMPLES)
                .map(|n| {
                    let seconds = n as f32 / 16_000.0;
                    (amplitude * (std::f32::consts::TAU * 400.0 * seconds).sin()) as i16
                })
                .collect();
            let frame = AudioFrame { samples };
            self.session.on_binary(&encode_speech(&frame));
            said.push(frame);
        }
        said
    }

    /// Wait until the store holds this many timelines.
    async fn wait_for_timelines(&self, count: usize) {
        tokio::time::timeout(Duration::from_secs(10), async {
            while self.timelines.latest(usize::MAX).unwrap().len() < count {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the timelines were kept");
    }

    fn play(&self, samples_played: u64) {
        self.session.on_played(
            PlaybackPosition {
                samples_played,
                output_delay_ms: 0,
            },
            false,
        );
    }

    /// The device's one report after it has stopped.
    fn report_stopped(&self, samples_played: u64) {
        self.session.on_played(
            PlaybackPosition {
                samples_played,
                output_delay_ms: 0,
            },
            true,
        );
    }

    /// Collect what is sent until `done` says the collection is enough.
    async fn wait_until(&mut self, done: impl Fn(&[Sent]) -> bool) {
        while !done(&self.seen) {
            let next = tokio::time::timeout(Duration::from_secs(10), self.sent.recv())
                .await
                .expect("the server sent what was expected")
                .expect("the sink stays open");
            self.seen.push(next);
        }
    }

    async fn outcome(&mut self) -> AnswerOutcome {
        tokio::time::timeout(Duration::from_secs(10), self.outcomes.recv())
            .await
            .expect("the answer ended")
            .expect("the assistant stays open")
    }

    fn texts(&self) -> Vec<VoiceText> {
        self.seen
            .iter()
            .filter_map(|sent| match sent {
                Sent::Message(envelope) => envelope.decode::<VoiceText>()?.ok(),
                Sent::Binary(_) => None,
            })
            .collect()
    }
}

fn binaries(seen: &[Sent]) -> usize {
    seen.iter()
        .filter(|sent| matches!(sent, Sent::Binary(_)))
        .count()
}

fn states(seen: &[Sent]) -> Vec<DeviceState> {
    seen.iter()
        .filter_map(|sent| match sent {
            Sent::Message(envelope) => envelope.decode::<VoiceState>()?.ok().map(|s| s.state),
            Sent::Binary(_) => None,
        })
        .collect()
}

/// The device was told it is speaking, and then that it is listening again.
fn listening_after_speaking(seen: &[Sent]) -> bool {
    let states = states(seen);
    states.contains(&DeviceState::Speaking) && states.last() == Some(&DeviceState::Listening)
}

#[test]
fn a_microphone_frame_is_640_bytes_and_survives_the_round_trip() {
    let frame = AudioFrame {
        samples: (0..FRAME_SAMPLES as i16).map(|n| n * 90 - 12_000).collect(),
    };
    let bytes = encode_speech(&frame);
    assert_eq!(bytes.len(), MICROPHONE_FRAME_BYTES);
    assert_eq!(decode_microphone(&bytes), Ok(frame));
    assert_eq!(
        decode_microphone(&bytes[..639]),
        Err(FrameError { length: 639 })
    );
    assert!(decode_microphone(&[]).is_err());
}

#[tokio::test]
async fn a_spoken_request_is_answered_in_text_and_sound() {
    let mut device = device();
    device.say(5);
    // The fake voice gives one frame per word: four words.
    device.wait_until(|seen| binaries(seen) == 4).await;
    device.play(4 * SPEECH_FRAME_SAMPLES as u64);
    device.wait_until(listening_after_speaking).await;

    assert_eq!(
        device.outcome().await,
        AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }
    );
    let texts = device.texts();
    assert_eq!(texts[0].from, Speaker::Heard);
    assert_eq!((texts[0].line, texts[0].append.as_str()), (1, "hello"));
    assert!(texts[0].done);
    let answer: Vec<&VoiceText> = texts
        .iter()
        .filter(|t| t.from == Speaker::Assistant)
        .collect();
    assert!(answer.iter().all(|piece| piece.line == 2));
    assert!(answer.last().unwrap().done);
    let answer_text: String = answer.iter().map(|piece| piece.append.as_str()).collect();
    assert_eq!(answer_text, "One two. Three four.");
    assert!(device.seen.iter().all(|sent| match sent {
        Sent::Binary(bytes) => bytes.len() == SPEECH_FRAME_SAMPLES * 2,
        Sent::Message(_) => true,
    }));

    // The timeline is handed out once the request is finished.
    device.wait_for_timelines(1).await;
}

#[tokio::test]
async fn a_key_let_go_arrives_after_the_frames_even_when_the_queue_is_full() {
    let received = Arc::new(Mutex::new(Vec::new()));
    let stt = RecordingStt {
        after_frames: 3,
        received: received.clone(),
    };
    let check = Arc::new(NotesTheHold::default());
    let mut device = device_with_check(
        Arc::new(stt),
        Arc::new(FakeTextToSpeech::new()),
        timelines(),
        check.clone(),
    );
    // The loop has not run yet: the queue fills, and the frames past it are dropped.
    device.session.on_push_to_talk(PushToTalkChange::Pressed);
    device.say(WAITING_FRAMES + 100);
    device.session.on_push_to_talk(PushToTalkChange::Released);
    // The held request is checked once the release has closed the recogniser's audio.
    device
        .wait_until(|seen| {
            seen.iter().any(|sent| {
                matches!(sent, Sent::Message(envelope) if envelope.decode::<VoiceText>().is_some())
            })
        })
        .await;

    assert_eq!(*check.0.lock().unwrap(), ["check:hello", "ended"]);
    // The stream the press opened heard every frame the queue held, before the release.
    assert_eq!(received.lock().unwrap()[1].len(), WAITING_FRAMES);
}

#[tokio::test]
async fn sound_while_muted_reaches_no_turn_and_sound_after_unmuting_does() {
    let muted = Arc::new(AtomicBool::new(true));
    let mut device = device();
    device.session = device.session.with_muted(muted.clone());
    device.say(5);
    // The loop's own first state may arrive; no text and no sound may.
    while let Ok(Some(next)) =
        tokio::time::timeout(Duration::from_millis(200), device.sent.recv()).await
    {
        device.seen.push(next);
    }
    assert!(
        device.texts().is_empty() && binaries(&device.seen) == 0,
        "a muted device's sound reached a turn"
    );

    muted.store(false, Ordering::SeqCst);
    device.say(5);
    device.wait_until(|seen| binaries(seen) == 4).await;
    assert_eq!(device.texts()[0].append, "hello");
}

/// The pause that ends a sentence can be 5 seconds, and a muted device sends none of it.
#[tokio::test]
async fn a_mute_gives_the_recogniser_the_whole_pause_that_ends_a_sentence() {
    let received = Arc::new(Mutex::new(Vec::new()));
    let stt = RecordingStt {
        // Three of sound, and then five seconds.
        after_frames: 3 + 250,
        received,
    };
    let mut device = device_with(Arc::new(stt), Arc::new(MarkedVoice), timelines());
    device.say(3);
    device.session.end_sentence(5000);
    device.wait_until(|seen| binaries(seen) == 4).await;
}

#[tokio::test]
async fn the_request_sound_and_the_answer_sound_arrive_whole_and_in_order() {
    let received = Arc::new(Mutex::new(Vec::new()));
    let stt = RecordingStt {
        after_frames: 3,
        received: received.clone(),
    };
    let mut device = device_with(Arc::new(stt), Arc::new(MarkedVoice), timelines());
    let request = device.say(3);
    device.wait_until(|seen| binaries(seen) == 4).await;
    device.play(4 * SPEECH_FRAME_SAMPLES as u64);
    device.wait_until(listening_after_speaking).await;

    // The recogniser got the request frames just as they were sent.
    assert_eq!(received.lock().unwrap()[0], request);
    // The answer came back as the voice made it: clause 0, then clause 1.
    let answer: Vec<&Vec<u8>> = device
        .seen
        .iter()
        .filter_map(|sent| match sent {
            Sent::Binary(bytes) => Some(bytes),
            Sent::Message(_) => None,
        })
        .collect();
    let made = [(0, 0), (0, 1), (1, 0), (1, 1)]
        .map(|(clause, word_index)| encode_speech(&marked_frame(clause, word_index)));
    assert_eq!(answer, made.iter().collect::<Vec<_>>());
}

#[test]
fn a_timeline_keeps_its_device_and_person() {
    use heem_protocol::ids::{DeviceId, PersonId};

    let db = Database::open_in_memory().unwrap();
    let clock = Arc::new(FakeClock::new(Timestamp(0)));
    let plain = VoiceTimelines::new(db.clone(), clock.clone());
    let marked = plain
        .clone()
        .with_origin(DeviceId("d1".into()), Some(PersonId("p1".into())));
    let first = plain.record(&RequestTimeline::new()).unwrap();
    let second = marked.record(&RequestTimeline::new()).unwrap();

    let origin =
        |id: i64| {
            db.with(|connection| {
                connection.query_row(
                "SELECT device_id, person_id FROM request_timelines WHERE request_timeline_id = ?1",
                [id],
                |row| Ok((row.get::<_, Option<String>>(0)?, row.get::<_, Option<String>>(1)?)),
            )
            })
            .unwrap()
        };
    assert_eq!(origin(first), (None, None));
    assert_eq!(origin(second), (Some("d1".into()), Some("p1".into())));
}

#[tokio::test]
async fn timelines_outlive_their_connection() {
    let timelines = timelines();
    let mut first = device_with(
        Arc::new(FakeSpeechToText::new("hello", 3)),
        Arc::new(FakeTextToSpeech::new()),
        timelines.clone(),
    );
    first.say(3);
    first.wait_until(|seen| binaries(seen) == 4).await;
    first.play(4 * SPEECH_FRAME_SAMPLES as u64);
    first.wait_for_timelines(1).await;
    first.session.close();
    drop(first);
    assert_eq!(timelines.latest(10).unwrap().len(), 1);

    let mut second = device_with(
        Arc::new(FakeSpeechToText::new("hello", 3)),
        Arc::new(FakeTextToSpeech::new()),
        timelines.clone(),
    );
    second.say(3);
    second.wait_until(|seen| binaries(seen) == 4).await;
    second.play(4 * SPEECH_FRAME_SAMPLES as u64);
    second.wait_for_timelines(2).await;
    assert_eq!(timelines.latest(10).unwrap().len(), 2);
}

#[test]
fn a_timeline_is_read_back_after_the_database_is_reopened() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("heem.db");
    let clock = Arc::new(FakeClock::new(Timestamp(5_000)));
    let mut timeline = RequestTimeline::new();
    for (step, at) in [
        (TimelineStep::SpeechStarted, 100),
        (TimelineStep::SpeechStopped, 400),
        (TimelineStep::AssistantAsked, 450),
        (TimelineStep::FirstSoundPlayed, 1_200),
        (TimelineStep::Finished, 2_500),
    ] {
        timeline.push(step, at);
    }
    {
        let store = VoiceTimelines::new(Database::open(&path).unwrap(), clock.clone());
        store.push(timeline.clone());
    }

    let store = VoiceTimelines::new(Database::open(&path).unwrap(), clock);
    let kept = store.latest(10).unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].timeline.marks, timeline.marks);
    assert_eq!(kept[0].finished_at, Timestamp(5_000));
}

#[tokio::test]
async fn words_over_the_answer_stop_it_and_keep_what_was_heard() {
    let mut device = device();
    device.say(3);
    device.wait_until(|seen| binaries(seen) == 4).await;
    // Clause 0 ("One two.") is played, clause 1 is not.
    device.play(2 * SPEECH_FRAME_SAMPLES as u64);
    device.say(30);
    device.wait_until(listening_after_speaking).await;
    device.report_stopped(2 * SPEECH_FRAME_SAMPLES as u64);

    assert_eq!(
        device.outcome().await,
        AnswerOutcome::Interrupted {
            heard_text: "One two.".into()
        }
    );
}

#[tokio::test]
async fn a_stop_report_is_not_lost_when_sound_fills_the_queue() {
    let mut device = device();
    device.say(3);
    device.wait_until(|seen| binaries(seen) == 4).await;
    device.play(2 * SPEECH_FRAME_SAMPLES as u64);
    device.say(30);
    // The follow-up request is heard once the answer is cut, which now waits
    // for the stop report.
    device
        .wait_until(|seen| {
            seen.iter()
                .filter_map(|sent| match sent {
                    Sent::Message(envelope) => envelope.decode::<VoiceText>()?.ok(),
                    Sent::Binary(_) => None,
                })
                .filter(|text| text.from == Speaker::Heard && text.done)
                .count()
                == 2
        })
        .await;

    // The loop cannot run during this burst: far more frames than the queue
    // holds (500), so most are dropped. The report must still arrive.
    device.say(1000);
    device.report_stopped(3 * SPEECH_FRAME_SAMPLES as u64);

    assert_eq!(
        device.outcome().await,
        AnswerOutcome::Interrupted {
            heard_text: "One two. Three".into()
        }
    );
}

#[tokio::test]
async fn words_over_the_answer_cut_it_at_the_last_word_played() {
    let mut device = device();
    device.say(3);
    device.wait_until(|seen| binaries(seen) == 4).await;
    // The fake voice speaks a word per frame: three frames played means
    // "One two." and "Three" were heard, and "four." was not.
    device.play(3 * SPEECH_FRAME_SAMPLES as u64);
    device.say(30);
    device.wait_until(listening_after_speaking).await;
    device.report_stopped(3 * SPEECH_FRAME_SAMPLES as u64);

    assert_eq!(
        device.outcome().await,
        AnswerOutcome::Interrupted {
            heard_text: "One two. Three".into()
        }
    );
}
