//! The loop runs on fakes. The inputs are all queued before the run, and the
//! loop handles what its own streams have ready before the next input, so the
//! order is fixed and nothing here waits on a clock.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use futures::StreamExt;
use futures::channel::mpsc;
use futures::executor::block_on;
use heem_core::fakes::{FakeClock, FakeSpeechToText, FakeTextToSpeech};
use heem_core::ports::sound::PlaybackPosition;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES, SPEECH_FRAME_SAMPLES};
use heem_protocol::ids::Timestamp;
use heem_protocol::push_to_talk::PushToTalkChange;

use super::voice_loop::STOP_REPORT_WAIT;
use super::*;

/// Says when it is dropped.
struct DropFlag(Arc<AtomicBool>);

impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

/// The request that the assistant of the tests drops before its answer starts.
const NOT_ANSWERED: &str = "nevermind";

/// The assistant of the tests: it answers with fixed pieces and notes how
/// each answer ended, and whether its answer stream was already dropped by
/// then.
struct ScriptedAssistant {
    pieces: Vec<&'static str>,
    outcomes: Mutex<Vec<AnswerOutcome>>,
    stream_dropped: Mutex<Arc<AtomicBool>>,
    stream_dropped_at_finish: Mutex<Vec<bool>>,
    /// "answer" and "finish", in the order the assistant was called.
    calls: Mutex<Vec<&'static str>>,
    /// The text of each request the assistant was asked to answer.
    requests: Mutex<Vec<String>>,
    /// How each announcement ended.
    announcements: Mutex<Vec<AnnouncementEnd>>,
    /// The requests whose answer was withdrawn, before the loop hears of it.
    withdrawn: Vec<&'static str>,
}

#[async_trait::async_trait]
impl VoiceAssistant for ScriptedAssistant {
    fn may_be_said(&self, request_id: &str) -> bool {
        !self.withdrawn.contains(&request_id)
    }

    fn take_unanswered_request(&self) -> Option<String> {
        Some("unanswered".into())
    }

    async fn answer(&self, request_text: String) -> Result<AnswerStart, PortError> {
        if request_text == NOT_ANSWERED {
            return Err(PortError::unavailable("no longer answered"));
        }
        self.requests.lock().unwrap().push(request_text);
        let answer_number = {
            let mut calls = self.calls.lock().unwrap();
            calls.push("answer");
            calls.iter().filter(|call| **call == "answer").count()
        };
        let pieces: Vec<String> = self
            .pieces
            .iter()
            .map(|piece| (*piece).to_owned())
            .collect();
        let flag = Arc::new(AtomicBool::new(false));
        *self.stream_dropped.lock().unwrap() = flag.clone();
        let guard = DropFlag(flag);
        Ok(AnswerStart {
            pieces: boxed(futures::stream::iter(pieces).map(move |piece| {
                let _guard = &guard;
                piece
            })),
            // Each answer has a voice of its own.
            voice: Voice {
                id: format!("voice-{answer_number}"),
                language: "en".into(),
                ..Voice::default()
            },
            tag_offer: None,
            request_id: Some(format!("request-{answer_number}")),
        })
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        self.calls.lock().unwrap().push("finish");
        let dropped = self.stream_dropped.lock().unwrap().load(Ordering::SeqCst);
        self.stream_dropped_at_finish.lock().unwrap().push(dropped);
        self.outcomes.lock().unwrap().push(outcome);
    }

    async fn start_announcement(&self) -> Option<AnswerStart> {
        Some(AnswerStart {
            pieces: boxed(futures::stream::iter(
                ["Dinner time. Come down.".to_owned()],
            )),
            voice: Voice {
                id: "announcer".into(),
                language: "en".into(),
                ..Voice::default()
            },
            tag_offer: None,
            request_id: Some("announcement".into()),
        })
    }

    async fn finish_announcement(&self, end: AnnouncementEnd) {
        self.announcements.lock().unwrap().push(end);
    }
}

/// Hears the first request like the fake does. The streams after that hear
/// `later_events` once they have received `later_after` frames. Every frame
/// each stream receives is kept, stream by stream.
struct RecordingStt {
    first: FakeSpeechToText,
    later_events: Vec<SttEvent>,
    later_after: usize,
    /// How many of the streams after the first hear nothing.
    quiet_streams: usize,
    received: Arc<Mutex<Vec<Vec<AudioFrame>>>>,
}

impl RecordingStt {
    fn new(later_events: Vec<SttEvent>) -> (Self, Arc<Mutex<Vec<Vec<AudioFrame>>>>) {
        let received = Arc::new(Mutex::new(Vec::new()));
        let stt = Self {
            first: FakeSpeechToText::new("hello", 3),
            later_events,
            later_after: 1,
            quiet_streams: 0,
            received: received.clone(),
        };
        (stt, received)
    }
}

#[async_trait::async_trait]
impl SpeechToText for RecordingStt {
    async fn transcribe(
        &self,
        settings: SttSettings,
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
        if stream_index == 0 {
            return self.first.transcribe(settings, audio).await;
        }
        let after = self.later_after;
        let waiting: VecDeque<SttEvent> = if stream_index <= self.quiet_streams {
            VecDeque::new()
        } else {
            self.later_events.iter().cloned().collect()
        };
        // The stream keeps reading the audio, so every frame is recorded.
        Ok(boxed(futures::stream::unfold(
            (audio, 0usize, waiting),
            move |(mut audio, mut seen, mut waiting)| async move {
                loop {
                    if seen >= after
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

struct Run {
    outputs: Vec<LoopOutput>,
    outcomes: Vec<AnswerOutcome>,
    stream_dropped_at_finish: Vec<bool>,
    calls: Vec<&'static str>,
    requests: Vec<String>,
    announcements: Vec<AnnouncementEnd>,
}

impl Run {
    fn speech_frames(&self) -> usize {
        self.outputs
            .iter()
            .filter(|output| matches!(output, LoopOutput::Speech(_)))
            .count()
    }

    fn count(&self, wanted: &LoopOutput) -> usize {
        self.outputs
            .iter()
            .filter(|output| *output == wanted)
            .count()
    }
}

fn loud() -> LoopInput {
    LoopInput::Microphone(AudioFrame {
        samples: vec![8000; FRAME_SAMPLES],
    })
}

fn quiet() -> LoopInput {
    LoopInput::Microphone(AudioFrame::silence())
}

fn played(samples_played: u64) -> LoopInput {
    played_with(samples_played, false)
}

/// The device's one report after it has stopped.
fn stopped(samples_played: u64) -> LoopInput {
    played_with(samples_played, true)
}

fn played_with(samples_played: u64, playback_stopped: bool) -> LoopInput {
    LoopInput::Played {
        position: PlaybackPosition {
            samples_played,
            output_delay_ms: 0,
        },
        playback_stopped,
    }
}

/// Small numbers, so the tests stay short: 500 ms of speech pauses, a gap of
/// 200 ms resets, 1000 ms of silence after a pause means a false alarm.
const QUICK: InterruptionSettings = InterruptionSettings {
    interrupt_speech_ms: 500,
    speech_gap_ms: 200,
    false_interruption_silence_ms: 1000,
};

fn run(stt: Arc<dyn SpeechToText>, inputs: Vec<LoopInput>) -> Run {
    run_with(
        stt,
        Arc::new(FakeTextToSpeech::new()),
        vec!["One two. ", "Three four."],
        inputs,
    )
}

/// Every heard turn is for the assistant, as it is.
struct AlwaysForAssistant;

#[async_trait::async_trait]
impl SummonCheck for AlwaysForAssistant {
    async fn check(&self, heard_text: &str, _utterance: &[AudioFrame]) -> SummonVerdict {
        SummonVerdict::ForAssistant {
            request_text: heard_text.to_owned(),
        }
    }
}

/// "hello" is overheard; anything else is a request, with "ask: " in front.
struct HelloIsOverheard;

#[async_trait::async_trait]
impl SummonCheck for HelloIsOverheard {
    async fn check(&self, heard_text: &str, _utterance: &[AudioFrame]) -> SummonVerdict {
        if heard_text == "hello" {
            SummonVerdict::NotForAssistant
        } else {
            SummonVerdict::ForAssistant {
                request_text: format!("ask: {heard_text}"),
            }
        }
    }
}

fn run_with(
    stt: Arc<dyn SpeechToText>,
    tts: Arc<dyn TextToSpeech>,
    pieces: Vec<&'static str>,
    inputs: Vec<LoopInput>,
) -> Run {
    run_checked(stt, tts, pieces, inputs, Arc::new(AlwaysForAssistant))
}

fn run_checked(
    stt: Arc<dyn SpeechToText>,
    tts: Arc<dyn TextToSpeech>,
    pieces: Vec<&'static str>,
    inputs: Vec<LoopInput>,
    summon_check: Arc<dyn SummonCheck>,
) -> Run {
    let (mut input_tx, input_rx) = mpsc::channel(inputs.len() + 1);
    for input in inputs {
        input_tx.try_send(input).unwrap();
    }
    drop(input_tx);
    run_on(stt, tts, pieces, input_rx, summon_check, QUICK)
}

/// The loop on inputs that may still be coming.
fn run_on(
    stt: Arc<dyn SpeechToText>,
    tts: Arc<dyn TextToSpeech>,
    pieces: Vec<&'static str>,
    input_rx: mpsc::Receiver<LoopInput>,
    summon_check: Arc<dyn SummonCheck>,
    interruption: InterruptionSettings,
) -> Run {
    run_withdrawn(
        stt,
        tts,
        pieces,
        input_rx,
        summon_check,
        interruption,
        Vec::new(),
    )
}

/// The same, with the answers of these requests withdrawn from the start.
fn run_withdrawn(
    stt: Arc<dyn SpeechToText>,
    tts: Arc<dyn TextToSpeech>,
    pieces: Vec<&'static str>,
    input_rx: mpsc::Receiver<LoopInput>,
    summon_check: Arc<dyn SummonCheck>,
    interruption: InterruptionSettings,
    withdrawn: Vec<&'static str>,
) -> Run {
    let assistant = Arc::new(ScriptedAssistant {
        withdrawn,
        pieces,
        outcomes: Mutex::new(Vec::new()),
        stream_dropped: Mutex::new(Arc::new(AtomicBool::new(false))),
        stream_dropped_at_finish: Mutex::new(Vec::new()),
        calls: Mutex::new(Vec::new()),
        requests: Mutex::new(Vec::new()),
        announcements: Mutex::new(Vec::new()),
    });
    let voice_loop = VoiceLoop::new(
        stt,
        tts,
        SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 700,
        },
        assistant.clone(),
        summon_check,
        Box::new(LoudnessGate),
        Arc::new(FakeClock::new(Timestamp(0))),
        interruption,
    );
    let (output_tx, output_rx) = mpsc::channel(1024);
    // The tests send every input the same way; no reports come on their own.
    let (_report_tx, report_rx) = mpsc::unbounded();
    block_on(voice_loop.run(input_rx, report_rx, output_tx));
    let outputs = block_on(output_rx.collect());
    let outcomes = assistant.outcomes.lock().unwrap().clone();
    let stream_dropped_at_finish = assistant.stream_dropped_at_finish.lock().unwrap().clone();
    let calls = assistant.calls.lock().unwrap().clone();
    let requests = assistant.requests.lock().unwrap().clone();
    let announcements = assistant.announcements.lock().unwrap().clone();
    Run {
        outputs,
        outcomes,
        stream_dropped_at_finish,
        calls,
        requests,
        announcements,
    }
}

/// Hears speech from the first frame on, and gives the text only when its sound ends.
struct SpeechWithoutAPause;

#[async_trait::async_trait]
impl SpeechToText for SpeechWithoutAPause {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let story = async move {
            let text = format!("a story of {} frames", audio.count().await);
            SttEvent::EndOfTurn { text }
        };
        Ok(boxed(
            futures::stream::iter([SttEvent::SpeechStarted]).chain(futures::stream::once(story)),
        ))
    }
}

#[test]
fn a_story_without_a_pause_is_handed_over_after_two_minutes() {
    let run = run_with(
        Arc::new(SpeechWithoutAPause),
        Arc::new(FakeTextToSpeech::new()),
        vec!["Nice."],
        repeat(6200, loud),
    );
    let first = run.requests.first().expect("the story is a request");
    assert!(first.starts_with("a story of 60"), "{first}");
}

/// A voice that cannot start, and no other to take over.
struct VoiceThatFails;

#[async_trait::async_trait]
impl TextToSpeech for VoiceThatFails {
    async fn speak(
        &self,
        _voice: Voice,
        _clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        Err(PortError::unavailable("no voice"))
    }
}

#[test]
fn an_answer_no_voice_can_speak_is_finished_as_not_spoken() {
    let (stt, _) = RecordingStt::new(Vec::new());
    let run = run_with(
        Arc::new(stt),
        Arc::new(VoiceThatFails),
        vec!["Nice."],
        repeat(20, loud),
    );
    assert_eq!(run.outcomes, [AnswerOutcome::NotSpoken]);
    assert_eq!(run.stream_dropped_at_finish, [true]);
}

fn repeat(count: usize, input: fn() -> LoopInput) -> Vec<LoopInput> {
    (0..count).map(|_| input()).collect()
}

#[test]
fn a_request_is_answered_and_spoken() {
    let mut inputs = repeat(3, loud);
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    let heard = LoopOutput::Heard {
        text: "hello".into(),
        done: true,
    };
    assert_eq!(run.count(&heard), 1);
    // The fake voice gives one frame per word: four words.
    assert_eq!(run.speech_frames(), 4);
    // Each clause is named with the place of its sound, for the captions.
    let clauses: Vec<(&str, u64)> = run
        .outputs
        .iter()
        .filter_map(|output| match output {
            LoopOutput::SpeechClause { text, start_sample } => Some((text.as_str(), *start_sample)),
            _ => None,
        })
        .collect();
    assert_eq!(
        clauses,
        [
            ("One two.", 0),
            ("Three four.", 2 * SPEECH_FRAME_SAMPLES as u64)
        ]
    );
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }]
    );
    let states: Vec<LoopState> = run
        .outputs
        .iter()
        .filter_map(|output| match output {
            LoopOutput::State(state) => Some(*state),
            _ => None,
        })
        .collect();
    assert_eq!(
        states,
        [
            LoopState::Listening,
            LoopState::Thinking,
            LoopState::Speaking,
            LoopState::Listening
        ]
    );
    let timeline = run
        .outputs
        .iter()
        .find_map(|output| match output {
            LoopOutput::RequestFinished(timeline) => Some(timeline.clone()),
            _ => None,
        })
        .expect("the request finished");
    let steps = timeline.steps();
    assert_eq!(steps.first(), Some(&TimelineStep::SpeechStarted));
    assert_eq!(steps.last(), Some(&TimelineStep::Finished));
    assert!(timeline.contains(TimelineStep::FirstSoundPlayed));
    assert_eq!(timeline.request_id.as_deref(), Some("request-1"));
}

#[test]
fn overheard_speech_shows_nothing_and_the_next_request_is_answered() {
    let (stt, received) = RecordingStt::new(vec![SttEvent::EndOfTurn {
        text: "computer hi".into(),
    }]);
    // Stream 0 hears "hello" (overheard); stream 1 hears the request.
    let mut inputs = repeat(5, loud);
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run_checked(
        Arc::new(stt),
        Arc::new(FakeTextToSpeech::new()),
        vec!["One two. ", "Three four."],
        inputs,
        Arc::new(HelloIsOverheard),
    );

    let heard: Vec<&LoopOutput> = run
        .outputs
        .iter()
        .filter(|output| matches!(output, LoopOutput::Heard { .. }))
        .collect();
    assert_eq!(
        heard,
        [&LoopOutput::Heard {
            text: "ask: computer hi".into(),
            done: true
        }]
    );
    let states: Vec<LoopState> = run
        .outputs
        .iter()
        .filter_map(|output| match output {
            LoopOutput::State(state) => Some(*state),
            _ => None,
        })
        .collect();
    assert_eq!(
        states,
        [
            LoopState::Listening,
            LoopState::Thinking,
            LoopState::Speaking,
            LoopState::Listening
        ]
    );
    let finished: Vec<&LoopOutput> = run
        .outputs
        .iter()
        .filter(|output| matches!(output, LoopOutput::RequestFinished(_)))
        .collect();
    assert_eq!(finished.len(), 1);
    assert_eq!(run.calls, ["answer", "finish"]);
    // Overheard turn, request, the stop listener of the answer, and the one
    // opened after the answer.
    assert_eq!(received.lock().unwrap().len(), 4);
}

#[test]
fn a_final_report_at_the_natural_end_completes_the_answer() {
    let mut inputs = repeat(3, loud);
    // A periodic report short of the four frames, then the device's last one.
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(stopped(4 * SPEECH_FRAME_SAMPLES as u64));
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }]
    );
    assert_eq!(run.count(&LoopOutput::State(LoopState::Listening)), 2);
}

#[test]
fn a_short_stop_report_waits_for_the_rest() {
    let mut inputs = repeat(3, loud);
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    let short = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs.clone());

    // The short report ends nothing and changes no state: the only outcome
    // is the disconnect that closes the input, which keeps what was heard.
    assert_eq!(
        short.outcomes,
        [AnswerOutcome::Interrupted {
            heard_text: "One two.".into()
        }]
    );
    // Same outputs as the run without the report: it emitted nothing.
    let without_report = run(Arc::new(FakeSpeechToText::new("hello", 3)), repeat(3, loud));
    assert!(short.outputs == without_report.outputs);

    inputs.push(stopped(4 * SPEECH_FRAME_SAMPLES as u64));
    let full = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(
        full.outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }]
    );
    assert_eq!(full.count(&LoopOutput::State(LoopState::Listening)), 2);
}

#[test]
fn a_late_stop_report_with_no_answer_playing_is_ignored() {
    let mut inputs = repeat(3, loud);
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(stopped(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(run.outcomes.len(), 1);
    assert!(matches!(run.outcomes[0], AnswerOutcome::Completed { .. }));
}

#[test]
fn words_over_the_answer_cut_it_at_the_clause_that_was_heard() {
    let mut inputs = repeat(3, loud);
    // Clause 0 ("One two.") is played, clause 1 is not.
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 1);
    assert_eq!(
        run.outcomes.first(),
        Some(&AnswerOutcome::Interrupted {
            heard_text: "One two.".into()
        })
    );
}

#[test]
fn words_over_the_answer_cut_it_at_the_last_word_played() {
    let mut inputs = repeat(3, loud);
    // The fake voice speaks a word per frame. Clause 1 ("Three four.")
    // starts at frame 2, and "four." at frame 3: with 3 frames played the
    // person heard "Three" and has not reached "four.".
    inputs.push(played(3 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(
        run.outcomes.first(),
        Some(&AnswerOutcome::Interrupted {
            heard_text: "One two. Three".into()
        })
    );
}

/// A voice without word times: one clause of 12 frames, a silent frame at
/// each end and sound in between.
struct VoiceWithoutTimings;

#[async_trait::async_trait]
impl TextToSpeech for VoiceWithoutTimings {
    async fn speak(
        &self,
        _voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        Ok(boxed(clauses.map(|clause| {
            let mut frames = vec![AudioFrame::speech_silence()];
            frames.extend(vec![
                AudioFrame {
                    samples: vec![1000; SPEECH_FRAME_SAMPLES]
                };
                10
            ]);
            frames.push(AudioFrame::speech_silence());
            SpeechChunk {
                clause: clause.id,
                frames,
                last: true,
                restarts: false,
                timings: None,
            }
        })))
    }
}

#[test]
fn without_word_times_the_cut_is_estimated_from_the_text() {
    // "aa bb": "bb" starts at 3/5 of the text. The sound is 10 frames after
    // 1 silent frame, so "bb" starts at 480 + 0.6 * 4800 = 3360 samples.
    let heard = |samples_played: u64| {
        let mut inputs = repeat(3, loud);
        inputs.push(played(samples_played));
        inputs.extend(repeat(30, loud));
        inputs.push(LoopInput::Closed);
        run_with(
            Arc::new(FakeSpeechToText::new("hello", 3)),
            Arc::new(VoiceWithoutTimings),
            vec!["aa bb"],
            inputs,
        )
        .outcomes
        .first()
        .cloned()
    };
    let interrupted = |heard_text: &str| {
        Some(AnswerOutcome::Interrupted {
            heard_text: heard_text.into(),
        })
    };
    assert_eq!(heard(3400), interrupted("aa"));
    assert_eq!(heard(3300), interrupted(""));
}

#[test]
fn a_pause_without_words_goes_on_from_where_it_was_played() {
    let (stt, _received) = RecordingStt::new(Vec::new());
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    // 600 ms of speech, then 1200 ms of silence.
    inputs.extend(repeat(30, loud));
    inputs.extend(repeat(60, quiet));
    // The device's stop report: the answer goes on from there.
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    // The device plays the whole answer, so it completes by playback.
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(stt), inputs);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 1);
    // Four frames, then the last two again from the played place.
    assert_eq!(run.speech_frames(), 6);
    assert_eq!(run.count(&LoopOutput::State(LoopState::Speaking)), 2);
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }]
    );
}

/// The one test here that waits on the clock: nothing but time passes. The wait is a tenth
/// of a second and the last report comes long after it, for a busy machine.
#[test]
fn a_paused_answer_goes_on_when_the_microphone_closes() {
    let (stt, _received) = RecordingStt::new(Vec::new());
    let (mut input_tx, input_rx) = mpsc::channel(64);
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    // Too little silence to end the pause, and then no frame any more.
    inputs.extend(repeat(2, quiet));
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    for input in inputs {
        input_tx.try_send(input).unwrap();
    }
    let later = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        input_tx
            .try_send(played(4 * SPEECH_FRAME_SAMPLES as u64))
            .unwrap();
        input_tx.try_send(LoopInput::Closed).unwrap();
    });
    let run = run_on(
        Arc::new(stt),
        Arc::new(FakeTextToSpeech::new()),
        vec!["One two. ", "Three four."],
        input_rx,
        Arc::new(AlwaysForAssistant),
        InterruptionSettings {
            false_interruption_silence_ms: 100,
            ..QUICK
        },
    );
    later.join().unwrap();

    assert_eq!(run.speech_frames(), 6, "the last two again");
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }]
    );
}

#[test]
fn closing_before_the_answer_is_played_keeps_only_what_was_heard() {
    let mut inputs = repeat(3, loud);
    // Everything is sent, but only clause 0 is played when the line closes.
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(run.speech_frames(), 4);
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Interrupted {
            heard_text: "One two.".into()
        }]
    );
}

#[test]
fn the_speech_that_triggers_a_pause_reaches_the_new_recogniser() {
    let (stt, received) = RecordingStt::new(Vec::new());
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    // 25 frames of speech make 500 ms and pause the voice; each frame has its
    // own level. The person goes silent right after the pause.
    let speech: Vec<AudioFrame> = (0..25)
        .map(|index| AudioFrame {
            samples: vec![9000 + index; FRAME_SAMPLES],
        })
        .collect();
    inputs.extend(speech.iter().cloned().map(LoopInput::Microphone));
    inputs.extend(repeat(10, quiet));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(stt), inputs);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 1);
    let mut expected = speech;
    expected.extend(vec![AudioFrame::silence(); 10]);
    // Stream 0 heard the request, stream 1 is the stop listener, stream 2
    // heard the speech over the answer.
    assert_eq!(received.lock().unwrap()[2], expected);
}

/// Notes the frames that come with each heard turn.
struct UtterancesSeen(Mutex<Vec<Vec<AudioFrame>>>);

#[async_trait::async_trait]
impl SummonCheck for UtterancesSeen {
    async fn check(&self, heard_text: &str, utterance: &[AudioFrame]) -> SummonVerdict {
        self.0.lock().unwrap().push(utterance.to_vec());
        SummonVerdict::ForAssistant {
            request_text: heard_text.to_owned(),
        }
    }
}

#[test]
fn the_summon_check_gets_what_was_said_over_an_answer_from_its_first_frame() {
    let (mut stt, _received) = RecordingStt::new(vec![
        SttEvent::SpeechStarted,
        SttEvent::EndOfTurn {
            text: "hey jeff and tomorrow".into(),
        },
    ]);
    // Only the stream after the stop listener hears it, once it has it all.
    stt.quiet_streams = 1;
    stt.later_after = 30;
    let speech: Vec<AudioFrame> = (0..30)
        .map(|index| AudioFrame {
            samples: vec![9000 + index; FRAME_SAMPLES],
        })
        .collect();
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(speech.iter().cloned().map(LoopInput::Microphone));
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let seen = Arc::new(UtterancesSeen(Mutex::new(Vec::new())));
    run_checked(
        Arc::new(stt),
        Arc::new(FakeTextToSpeech::new()),
        vec!["One two. ", "Three four."],
        inputs,
        seen.clone(),
    );
    assert_eq!(seen.0.lock().unwrap().get(1), Some(&speech));
}

/// Counts the stop words the loop reports to the summon check.
struct CountingStopWords(Mutex<usize>);

#[async_trait::async_trait]
impl SummonCheck for CountingStopWords {
    async fn check(&self, heard_text: &str, _utterance: &[AudioFrame]) -> SummonVerdict {
        SummonVerdict::ForAssistant {
            request_text: heard_text.to_owned(),
        }
    }

    async fn on_stop_word(&self) {
        *self.0.lock().unwrap() += 1;
    }
}

/// The stop listener (stream 1) ends its turn with `heard` after 20 frames of
/// speech, which is less than the 25 that pause the voice.
fn run_with_stop_listener_hearing(
    heard: &str,
    pieces: Vec<&'static str>,
    played_frames: u64,
) -> (Run, usize) {
    let (mut stt, _received) = RecordingStt::new(vec![SttEvent::EndOfTurn { text: heard.into() }]);
    stt.later_after = 20;
    let mut inputs = repeat(3, loud);
    inputs.push(played(played_frames * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(20, loud));
    inputs.push(stopped(played_frames * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let summon_check = Arc::new(CountingStopWords(Mutex::new(0)));
    let run = run_checked(
        Arc::new(stt),
        Arc::new(FakeTextToSpeech::new()),
        pieces,
        inputs,
        summon_check.clone(),
    );
    let stop_words = *summon_check.0.lock().unwrap();
    (run, stop_words)
}

#[test]
fn an_announcement_is_spoken_when_the_loop_is_free_and_is_no_request() {
    let inputs = vec![
        LoopInput::Announce,
        played(4 * SPEECH_FRAME_SAMPLES as u64),
        LoopInput::Closed,
    ];
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(run.announcements, [AnnouncementEnd::Spoken]);
    assert_eq!(run.speech_frames(), 4);
    assert!(run.calls.is_empty());
    // No text line, no timeline, and the device is never told that it thinks. A clause
    // without words takes the captions of an answer before it away.
    let others: Vec<&LoopOutput> = run
        .outputs
        .iter()
        .filter(|output| !matches!(output, LoopOutput::Speech(_)))
        .collect();
    let no_captions = LoopOutput::SpeechClause {
        text: String::new(),
        start_sample: 0,
    };
    assert_eq!(
        others,
        [
            &LoopOutput::State(LoopState::Listening),
            &no_captions,
            &LoopOutput::State(LoopState::Speaking),
            &LoopOutput::State(LoopState::Listening)
        ]
    );
}

#[test]
fn a_late_stop_report_does_not_end_the_next_announcement() {
    let all = 4 * SPEECH_FRAME_SAMPLES as u64;
    let inputs = vec![
        LoopInput::Announce,
        played(all),
        // The device has not said yet that it stopped: the next one waits.
        LoopInput::Announce,
        stopped(all),
        LoopInput::Announce,
        played(all),
        LoopInput::Closed,
    ];
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(
        run.announcements,
        [
            AnnouncementEnd::Spoken,
            AnnouncementEnd::Busy,
            AnnouncementEnd::Spoken
        ]
    );
    assert_eq!(run.speech_frames(), 8);
}

#[test]
fn an_announcement_never_cuts_an_answer() {
    let mut inputs = repeat(3, loud);
    inputs.push(LoopInput::Announce);
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(run.announcements, [AnnouncementEnd::Busy]);
    assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
    assert!(matches!(
        run.outcomes[..],
        [AnswerOutcome::Completed { .. }]
    ));
}

#[test]
fn only_stop_or_the_device_itself_cuts_an_announcement() {
    let two_frames = 2 * SPEECH_FRAME_SAMPLES as u64;
    let hearing = |text: &str| {
        let (mut stt, _) = RecordingStt::new(vec![SttEvent::EndOfTurn { text: text.into() }]);
        stt.later_after = 20;
        Arc::new(stt)
    };
    // Long talk in the room leaves it.
    let mut inputs = vec![LoopInput::Announce, played(two_frames)];
    inputs.extend(repeat(60, loud));
    inputs.push(played(2 * two_frames));
    inputs.push(LoopInput::Closed);
    let talk = run(hearing("what a day"), inputs);
    assert_eq!(talk.announcements, [AnnouncementEnd::Spoken]);
    assert_eq!(talk.count(&LoopOutput::StopSpeech), 0);

    let mut inputs = vec![LoopInput::Announce, played(two_frames)];
    inputs.extend(repeat(20, loud));
    inputs.push(stopped(two_frames));
    inputs.push(LoopInput::Closed);
    let stop = run(hearing("Stop."), inputs);
    assert_eq!(stop.announcements, [AnnouncementEnd::Cut]);
    assert_eq!(stop.count(&LoopOutput::StopSpeech), 1);

    // The device was told to listen for a call that began: the loop listens too.
    let inputs = vec![LoopInput::Announce, stopped(0), LoopInput::Closed];
    let gave_way = run(hearing(""), inputs);
    assert_eq!(gave_way.announcements, [AnnouncementEnd::NotSpoken]);
    assert_eq!(
        gave_way.outputs.last(),
        Some(&LoopOutput::State(LoopState::Listening))
    );
}

fn withdraw(request_id: &str) -> LoopInput {
    LoopInput::WithdrawAnswer {
        request_id: request_id.into(),
    }
}

#[test]
fn a_request_dropped_before_its_answer_keeps_its_id_in_the_timeline() {
    let mut inputs = repeat(3, loud);
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new(NOT_ANSWERED, 3)), inputs);

    let request_ids: Vec<Option<&str>> = run
        .outputs
        .iter()
        .filter_map(|output| match output {
            LoopOutput::RequestFinished(timeline) => Some(timeline.request_id.as_deref()),
            _ => None,
        })
        .collect();
    assert_eq!(request_ids, [Some("unanswered")]);
}

#[test]
fn a_withdrawn_answer_is_cut_and_only_what_was_heard_counts() {
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(withdraw("request-1"));
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    // A second one finds no answer.
    inputs.push(withdraw("request-1"));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 1);
    assert_eq!(
        run.outcomes,
        vec![AnswerOutcome::Interrupted {
            heard_text: "One two.".into()
        }]
    );
    // The text of the answer was dropped, which cancels the work behind it.
    assert_eq!(run.stream_dropped_at_finish, vec![true]);
    let stop_at = run
        .outputs
        .iter()
        .position(|output| *output == LoopOutput::StopSpeech)
        .unwrap();
    assert!(run.outputs[stop_at..].contains(&LoopOutput::State(LoopState::Listening)));
}

#[test]
fn no_sound_goes_out_when_the_withdrawal_is_still_on_its_way() {
    let (mut input_tx, input_rx) = mpsc::channel(4);
    // The sound is ready before the loop reads the withdrawal behind it.
    for input in [
        LoopInput::Announce,
        withdraw("announcement"),
        LoopInput::Closed,
    ] {
        input_tx.try_send(input).unwrap();
    }
    let run = run_withdrawn(
        Arc::new(FakeSpeechToText::new("hello", 3)),
        Arc::new(FakeTextToSpeech::new()),
        Vec::new(),
        input_rx,
        Arc::new(AlwaysForAssistant),
        QUICK,
        vec!["announcement"],
    );
    assert_eq!(run.speech_frames(), 0);
    assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
    assert_eq!(run.announcements, [AnnouncementEnd::NotSpoken]);
}

#[test]
fn a_withdrawn_announcement_ends_also_when_the_device_never_says_that_it_stopped() {
    let two_frames = 2 * SPEECH_FRAME_SAMPLES as u64;
    let (mut input_tx, input_rx) = mpsc::channel(8);
    for input in [
        LoopInput::Announce,
        played(two_frames),
        withdraw("announcement"),
    ] {
        input_tx.try_send(input).unwrap();
    }
    let later = std::thread::spawn(move || {
        std::thread::sleep(STOP_REPORT_WAIT + std::time::Duration::from_millis(500));
        for input in [
            // The report comes after all, and is not that of the next one.
            stopped(two_frames),
            LoopInput::Announce,
            played(2 * two_frames),
            LoopInput::Closed,
        ] {
            input_tx.try_send(input).unwrap();
        }
    });
    let run = run_on(
        Arc::new(FakeSpeechToText::new("hello", 3)),
        Arc::new(FakeTextToSpeech::new()),
        Vec::new(),
        input_rx,
        Arc::new(AlwaysForAssistant),
        QUICK,
    );
    later.join().unwrap();
    assert_eq!(run.count(&LoopOutput::StopSpeech), 1);
    assert_eq!(
        run.announcements,
        [AnnouncementEnd::Cut, AnnouncementEnd::Spoken]
    );
}

#[test]
fn withdrawing_another_request_leaves_the_answer() {
    let mut inputs = repeat(3, loud);
    inputs.push(withdraw("request-0"));
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
    assert_eq!(
        run.outcomes,
        vec![AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }]
    );
}

#[test]
fn a_short_stop_over_the_answer_stops_it_at_once() {
    let (run, stop_words) =
        run_with_stop_listener_hearing(" Stop. ", vec!["One two. ", "Three four."], 2);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 1);
    assert_eq!(stop_words, 1);
    // All four frames went out at once; none after the stop.
    let stop_at = run
        .outputs
        .iter()
        .position(|output| *output == LoopOutput::StopSpeech)
        .unwrap();
    assert!(
        run.outputs[stop_at..]
            .iter()
            .all(|output| !matches!(output, LoopOutput::Speech(_)))
    );
    // The assistant hears what was played; "stop" is not a request.
    assert_eq!(run.calls, ["answer", "finish"]);
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Interrupted {
            heard_text: "One two.".into()
        }]
    );
    assert!(
        !run.outputs
            .iter()
            .any(|output| matches!(output, LoopOutput::Heard { text, .. } if text == "stop"))
    );
    assert_eq!(
        run.outputs.last(),
        Some(&LoopOutput::State(LoopState::Listening))
    );
}

#[test]
fn more_than_the_stop_word_does_not_stop_the_answer() {
    let (run, stop_words) =
        run_with_stop_listener_hearing("stop it now", vec!["One two. ", "Three four."], 2);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
    assert_eq!(stop_words, 0);
}

#[test]
fn a_clause_that_says_stop_is_not_stopped_by_its_own_echo() {
    let (run, stop_words) =
        run_with_stop_listener_hearing("stop", vec!["Please stop. ", "Go on."], 1);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
    assert_eq!(stop_words, 0);
}

#[test]
fn a_cut_waits_for_the_devices_stop_report() {
    // Words come while the device has not yet reported where it stopped.
    let (stt, _received) = RecordingStt::new(vec![SttEvent::Interim {
        text: "wait".into(),
    }]);
    let mut inputs = repeat(3, loud);
    // A periodic report of two words never triggers the cut.
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    // The stop report: "Three" was heard as well.
    inputs.push(stopped(3 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(stt), inputs);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 1);
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Interrupted {
            heard_text: "One two. Three".into()
        }]
    );
}

#[test]
fn a_new_answer_does_not_take_the_reports_of_the_cut_answer() {
    // The person's turn ends before the device's stop report comes.
    let (stt, _received) = RecordingStt::new(vec![
        SttEvent::Interim {
            text: "wait".into(),
        },
        SttEvent::EndOfTurn {
            text: "wait".into(),
        },
    ]);
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(stopped(3 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(stt), inputs);

    // The new answer started after the cut was finished: its words were sent too.
    assert_eq!(run.calls, ["answer", "finish", "answer", "finish"]);
    assert_eq!(run.speech_frames(), 8);
    assert_eq!(
        run.outcomes,
        [
            // The stop report finishes the cut answer with its position ...
            AnswerOutcome::Interrupted {
                heard_text: "One two. Three".into()
            },
            // ... and the new answer has played nothing.
            AnswerOutcome::Interrupted {
                heard_text: String::new()
            },
        ]
    );
}

#[test]
fn a_second_answer_never_starts_before_the_first_is_cut() {
    // Every later recogniser hears words and then ends the turn.
    let (stt, _received) = RecordingStt::new(vec![
        SttEvent::Interim {
            text: "wait".into(),
        },
        SttEvent::EndOfTurn {
            text: "wait".into(),
        },
    ]);
    let frames = |count: u64| count * SPEECH_FRAME_SAMPLES as u64;
    let mut inputs = repeat(3, loud);
    // Interrupt answer A; the person's turn ends before A's stop report.
    inputs.push(played(frames(2)));
    inputs.extend(repeat(30, loud));
    inputs.push(stopped(frames(3)));
    // Answer B plays, and is interrupted in turn.
    inputs.push(played(frames(2)));
    inputs.extend(repeat(30, loud));
    inputs.push(stopped(frames(2)));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(stt), inputs);

    assert_eq!(
        run.calls[..4],
        ["answer", "finish", "answer", "finish"],
        "{:?}",
        run.calls
    );
    // A is finished with A's position, B with B's: never unplayed words.
    assert_eq!(
        run.outcomes[..2],
        [
            AnswerOutcome::Interrupted {
                heard_text: "One two. Three".into()
            },
            AnswerOutcome::Interrupted {
                heard_text: "One two.".into()
            },
        ]
    );
}

#[test]
fn every_stop_is_paired_with_one_stop_report_before_anything_else_happens() {
    // The first pause hears nothing; the second hears words. The streams are:
    // 0 the request, 1 the stop listener, 2 pause A, 3 the stop listener
    // again after the resume, 4 pause B.
    let (mut stt, _received) = RecordingStt::new(vec![
        SttEvent::Interim {
            text: "wait".into(),
        },
        SttEvent::EndOfTurn {
            text: "wait".into(),
        },
    ]);
    stt.quiet_streams = 3;
    let frames = |count: u64| count * SPEECH_FRAME_SAMPLES as u64;
    let mut inputs = repeat(3, loud);
    inputs.push(played(frames(2)));
    // Pause A, then enough silence for a resume: the stop report is late.
    inputs.extend(repeat(25, loud));
    inputs.extend(repeat(50, quiet));
    // The late report: A resumes from its position, "Three" was heard.
    inputs.push(stopped(frames(3)));
    // A second pause; words confirm a cut. The follow-up request is held.
    inputs.extend(repeat(25, loud));
    // A's second stop report finalizes it; only then does B start.
    inputs.push(stopped(frames(4)));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(stt), inputs);

    assert_eq!(run.count(&LoopOutput::StopSpeech), 2);
    // A's four frames, one frame again from the late report, B's four frames.
    assert_eq!(run.speech_frames(), 9);
    assert_eq!(run.calls, ["answer", "finish", "answer", "finish"]);
    assert_eq!(
        run.outcomes,
        [
            AnswerOutcome::Interrupted {
                heard_text: "One two. Three four.".into()
            },
            // B played nothing; A's reports never reached it.
            AnswerOutcome::Interrupted {
                heard_text: String::new()
            },
        ]
    );
}

/// A voice whose second clause never gets its final chunk.
struct VoiceEndingEarly;

#[async_trait::async_trait]
impl TextToSpeech for VoiceEndingEarly {
    async fn speak(
        &self,
        _voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        Ok(boxed(clauses.map(|clause| SpeechChunk {
            clause: clause.id,
            frames: vec![AudioFrame::speech_silence(); 2],
            last: clause.id == 0,
            restarts: false,
            timings: None,
        })))
    }
}

#[test]
fn a_clause_without_its_final_chunk_is_not_credited() {
    let mut inputs = repeat(3, loud);
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run_with(
        Arc::new(FakeSpeechToText::new("hello", 3)),
        Arc::new(VoiceEndingEarly),
        vec!["One two. ", "Three four."],
        inputs,
    );
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two.".into()
        }]
    );
}

/// A voice that makes no sound for the second clause.
struct VoiceFailingOnSecondClause;

#[async_trait::async_trait]
impl TextToSpeech for VoiceFailingOnSecondClause {
    async fn speak(
        &self,
        _voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        Ok(boxed(clauses.map(|clause| SpeechChunk {
            clause: clause.id,
            frames: if clause.id == 0 {
                vec![AudioFrame::speech_silence(); 2]
            } else {
                Vec::new()
            },
            last: true,
            restarts: false,
            timings: None,
        })))
    }
}

#[test]
fn a_clause_with_no_audio_is_never_heard() {
    let run_with_inputs = |inputs: Vec<LoopInput>| {
        run_with(
            Arc::new(FakeSpeechToText::new("hello", 3)),
            Arc::new(VoiceFailingOnSecondClause),
            vec!["One two. ", "Three four."],
            inputs,
        )
    };
    // The first clause is played: the answer is complete, without the silent one.
    let mut completed = repeat(3, loud);
    completed.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    completed.push(LoopInput::Closed);
    assert_eq!(
        run_with_inputs(completed).outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two.".into()
        }]
    );

    // A cut after the first clause never keeps the silent one.
    let mut cut = repeat(3, loud);
    cut.extend(repeat(30, loud));
    cut.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    cut.push(LoopInput::Closed);
    assert_eq!(
        run_with_inputs(cut).outcomes.first(),
        Some(&AnswerOutcome::Interrupted {
            heard_text: "One two.".into()
        })
    );
}

#[test]
fn the_speech_start_of_an_interrupting_request_goes_to_its_own_timeline() {
    let (stt, _received) = RecordingStt::new(vec![
        SttEvent::SpeechStarted,
        SttEvent::Interim {
            text: "wait".into(),
        },
        SttEvent::EndOfTurn {
            text: "wait".into(),
        },
    ]);
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(stt), inputs);

    let timelines: Vec<RequestTimeline> = run
        .outputs
        .iter()
        .filter_map(|output| match output {
            LoopOutput::RequestFinished(timeline) => Some(timeline.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(timelines.len(), 2);
    assert_eq!(
        timelines[1].steps().first(),
        Some(&TimelineStep::SpeechStarted)
    );
    assert_eq!(
        timelines[0]
            .steps()
            .iter()
            .filter(|step| **step == TimelineStep::SpeechStarted)
            .count(),
        1
    );
}

/// Notes the voice of every answer it is asked to speak.
struct NotesVoices {
    voices: Arc<Mutex<Vec<String>>>,
    inner: FakeTextToSpeech,
}

#[async_trait::async_trait]
impl TextToSpeech for NotesVoices {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        self.voices.lock().unwrap().push(voice.id.clone());
        self.inner.speak(voice, clauses).await
    }
}

#[test]
fn each_answer_is_spoken_with_its_own_voice() {
    let (stt, _received) = RecordingStt::new(vec![SttEvent::EndOfTurn {
        text: "wait".into(),
    }]);
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let voices = Arc::new(Mutex::new(Vec::new()));
    let tts = Arc::new(NotesVoices {
        voices: voices.clone(),
        inner: FakeTextToSpeech::new(),
    });
    let run = run_with(Arc::new(stt), tts, vec!["One two. ", "Three four."], inputs);

    assert_eq!(
        run.calls.iter().filter(|call| **call == "answer").count(),
        2
    );
    assert_eq!(*voices.lock().unwrap(), ["voice-1", "voice-2"]);
}

#[test]
fn the_answer_stream_is_dropped_before_the_assistant_hears_how_it_ended() {
    let mut cut = repeat(3, loud);
    cut.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    cut.extend(repeat(30, loud));
    cut.push(LoopInput::Closed);
    let cut = run(Arc::new(FakeSpeechToText::new("hello", 3)), cut);
    assert!(!cut.stream_dropped_at_finish.is_empty());
    assert!(cut.stream_dropped_at_finish.iter().all(|dropped| *dropped));

    let mut completed = repeat(3, loud);
    completed.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    completed.push(LoopInput::Closed);
    let completed = run(Arc::new(FakeSpeechToText::new("hello", 3)), completed);
    assert_eq!(completed.stream_dropped_at_finish, [true]);
}

fn speech_frames_until_event(
    settings: InterruptionSettings,
    frames: &[bool],
) -> Option<InterruptionEvent> {
    let mut tracker = InterruptionTracker::new(settings);
    frames
        .iter()
        .find_map(|is_speech| tracker.push_frame(*is_speech))
}

#[test]
fn short_speech_does_not_pause_and_long_speech_does() {
    let settings = InterruptionSettings::default();
    // 700 ms is 35 frames.
    assert_eq!(speech_frames_until_event(settings, &[true; 34]), None);
    assert_eq!(
        speech_frames_until_event(settings, &[true; 35]),
        Some(InterruptionEvent::Pause)
    );
}

#[test]
fn a_long_gap_resets_the_speech_count_and_a_short_one_does_not() {
    let with_gap = |gap_frames: usize| {
        let mut frames = vec![true; 20];
        frames.extend(vec![false; gap_frames]);
        frames.extend(vec![true; 20]);
        speech_frames_until_event(InterruptionSettings::default(), &frames)
    };
    // 520 ms of silence: two stretches do not add up.
    assert_eq!(with_gap(26), None);
    // 500 ms of silence is still one stretch of speech.
    assert_eq!(with_gap(25), Some(InterruptionEvent::Pause));
}

#[test]
fn a_pause_resumes_after_silence_and_is_confirmed_by_words() {
    let settings = InterruptionSettings::default();
    let mut tracker = InterruptionTracker::new(settings);
    assert!((0..35).any(|_| tracker.push_frame(true) == Some(InterruptionEvent::Pause)));
    assert!(tracker.is_paused());
    assert_eq!(tracker.push_frame(false), None);
    assert_eq!(tracker.confirm(), Some(InterruptionEvent::Confirmed));

    let mut tracker = InterruptionTracker::new(settings);
    for _ in 0..35 {
        tracker.push_frame(true);
    }
    // 4000 ms is 200 frames.
    let resumed_after = (1..=200).find(|_| tracker.push_frame(false).is_some());
    assert_eq!(resumed_after, Some(200));
    assert!(!tracker.is_paused());
}

#[test]
fn custom_settings_take_effect() {
    assert_eq!(
        speech_frames_until_event(QUICK, &[true; 25]),
        Some(InterruptionEvent::Pause)
    );
    assert_eq!(speech_frames_until_event(QUICK, &[true; 24]), None);
}

#[test]
fn text_is_cut_into_clauses() {
    let mut splitter = ClauseSplitter::new();
    let mut texts: Vec<String> = Vec::new();
    for piece in ["Well, th", "is is it. Next", "\nlast one"] {
        texts.extend(splitter.push(piece).into_iter().map(|clause| clause.text));
    }
    let last = splitter.finish().expect("a rest");
    texts.push(last.text);
    assert_eq!(texts, ["Well,", "this is it.", "Next", "last one"]);
    assert_eq!(last.id, 3);
}

#[test]
fn japanese_is_cut_after_a_sentence_without_a_space() {
    let mut splitter = ClauseSplitter::new();
    let mut texts: Vec<String> = Vec::new();
    for piece in [
        "はい。",
        "あと九分",
        "です！「終わりました。",
        "」Next step.",
    ] {
        texts.extend(splitter.push(piece).into_iter().map(|clause| clause.text));
    }
    texts.extend(splitter.finish().map(|clause| clause.text));
    assert_eq!(
        texts,
        [
            "はい。",
            "あと九分です！",
            "「終わりました。」",
            "Next step."
        ]
    );
}

/// What one stream of `ScriptedStt` hears.
#[derive(Default)]
struct HeardScript {
    /// Events given once the stream has had this many frames.
    steps: Vec<(usize, Vec<SttEvent>)>,
    /// Events given when the audio ends, as the real recognisers do. Then the stream ends.
    at_end: Vec<SttEvent>,
}

/// Each stream it opens hears the next script; streams past the scripts hear nothing.
struct ScriptedStt {
    scripts: Mutex<VecDeque<HeardScript>>,
}

#[async_trait::async_trait]
impl SpeechToText for ScriptedStt {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let script = self.scripts.lock().unwrap().pop_front().unwrap_or_default();
        let state = (
            audio,
            0usize,
            VecDeque::from(script.steps),
            Some(script.at_end),
            VecDeque::<SttEvent>::new(),
        );
        Ok(boxed(futures::stream::unfold(
            state,
            |(mut audio, mut seen, mut steps, mut at_end, mut ready)| async move {
                loop {
                    if let Some(event) = ready.pop_front() {
                        return Some((event, (audio, seen, steps, at_end, ready)));
                    }
                    if steps.front().is_some_and(|(after, _)| seen >= *after) {
                        ready.extend(steps.pop_front().unwrap().1);
                        continue;
                    }
                    if audio.next().await.is_some() {
                        seen += 1;
                        continue;
                    }
                    ready.extend(at_end.take()?);
                }
            },
        )))
    }
}

fn interim(text: &str) -> SttEvent {
    SttEvent::Interim { text: text.into() }
}

fn end_of_turn(text: &str) -> SttEvent {
    SttEvent::EndOfTurn { text: text.into() }
}

fn pressed() -> LoopInput {
    LoopInput::PushToTalk(PushToTalkChange::Pressed)
}

fn released() -> LoopInput {
    LoopInput::PushToTalk(PushToTalkChange::Released)
}

fn cancelled() -> LoopInput {
    LoopInput::PushToTalk(PushToTalkChange::Cancelled)
}

/// Notes what the loop tells the summon check about the key, and every check.
/// Every turn is for the assistant.
#[derive(Default)]
struct KeyCheck {
    log: Mutex<Vec<String>>,
    /// Where each kept turn that was checked came from.
    kept_origins: Mutex<Vec<SpeechOrigin>>,
}

impl KeyCheck {
    fn note(&self, entry: String) {
        self.log.lock().unwrap().push(entry);
    }
}

#[async_trait::async_trait]
impl SummonCheck for KeyCheck {
    async fn check(&self, heard_text: &str, _utterance: &[AudioFrame]) -> SummonVerdict {
        self.note(format!("check:{heard_text}"));
        SummonVerdict::ForAssistant {
            request_text: heard_text.to_owned(),
        }
    }

    async fn check_kept(&self, heard_text: &str, speech: KeptSpeech<'_>) -> SummonVerdict {
        self.note(format!("kept:{heard_text}"));
        self.kept_origins.lock().unwrap().push(speech.origin);
        SummonVerdict::ForAssistant {
            request_text: heard_text.to_owned(),
        }
    }

    /// Every turn is another voice.
    async fn kept_turns_together(&self, _turns: &[KeptSpeech<'_>]) -> usize {
        1
    }

    async fn on_next_words_waiting(&self) {
        self.note("next words".into());
    }

    async fn on_push_to_talk_pressed(&self) -> bool {
        self.note("pressed".into());
        true
    }

    async fn on_push_to_talk_listening(&self, cut_answer_ends_later: bool) {
        self.note(format!("listening({cut_answer_ends_later})"));
    }

    async fn on_push_to_talk_ended(&self, cancelled: bool) {
        self.note(format!("ended({cancelled})"));
    }
}

/// Run with scripted streams: the first is the loop's own, the next ones follow in the
/// order the loop opens them. Gives the run and what the check was told.
fn run_with_key(scripts: Vec<HeardScript>, inputs: Vec<LoopInput>) -> (Run, Vec<String>) {
    let check = Arc::new(KeyCheck::default());
    let stt = Arc::new(ScriptedStt {
        scripts: Mutex::new(scripts.into()),
    });
    let run = run_checked(
        stt,
        Arc::new(FakeTextToSpeech::new()),
        vec!["One two. ", "Three four."],
        inputs,
        check.clone(),
    );
    let log = check.log.lock().unwrap().clone();
    (run, log)
}

/// The first request, "hello" after three frames, which the fake voice answers in four frames.
fn hello_after_three_frames() -> HeardScript {
    HeardScript {
        steps: vec![(3, vec![SttEvent::SpeechStarted, end_of_turn("hello")])],
        at_end: Vec::new(),
    }
}

fn heard(text: &str) -> LoopOutput {
    LoopOutput::Heard {
        text: text.into(),
        done: true,
    }
}

fn states(run: &Run) -> Vec<LoopState> {
    run.outputs
        .iter()
        .filter_map(|output| match output {
            LoopOutput::State(state) => Some(*state),
            _ => None,
        })
        .collect()
}

#[test]
fn a_held_key_makes_one_request_of_all_its_turns() {
    let hold = HeardScript {
        steps: vec![
            (2, vec![SttEvent::SpeechStarted, end_of_turn("turn one")]),
            (5, vec![end_of_turn("turn two")]),
        ],
        // This turn ends only with the audio, which the release closes.
        at_end: vec![end_of_turn("turn three")],
    };
    let mut inputs = vec![pressed()];
    inputs.extend(repeat(8, loud));
    inputs.extend([released(), LoopInput::Closed]);
    let (run, log) = run_with_key(vec![HeardScript::default(), hold], inputs);

    assert_eq!(
        log,
        [
            "pressed",
            "listening(false)",
            "check:turn one turn two turn three",
            "ended(false)"
        ]
    );
    assert_eq!(run.requests, ["turn one turn two turn three"]);
    assert_eq!(run.count(&heard("turn one turn two turn three")), 1);
}

#[test]
fn a_press_cuts_nothing_and_the_first_words_cut_the_answer() {
    let hold = HeardScript {
        steps: vec![(1, vec![interim("what about")])],
        at_end: vec![end_of_turn("what about tomorrow")],
    };
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(pressed());
    inputs.extend(repeat(2, loud));
    inputs.extend([
        released(),
        stopped(3 * SPEECH_FRAME_SAMPLES as u64),
        LoopInput::Closed,
    ]);
    // Streams: the first request, the answer's stop listener, the hold.
    let (run, log) = run_with_key(
        vec![hello_after_three_frames(), HeardScript::default(), hold],
        inputs,
    );

    assert_eq!(run.count(&LoopOutput::StopSpeech), 1);
    // The summoner is told the device listens before the cut, and again when the held
    // request is checked, with the cut answer's end still to come.
    assert_eq!(
        log,
        [
            "check:hello",
            "pressed",
            "listening(true)",
            "listening(true)",
            "listening(true)",
            "check:what about tomorrow",
            "ended(false)"
        ]
    );
    assert_eq!(
        run.outcomes[0],
        AnswerOutcome::Interrupted {
            heard_text: "One two. Three".into()
        }
    );
    // The whole text is the request, answered once the cut answer is finished.
    assert_eq!(run.calls[..3], ["answer", "finish", "answer"]);
    assert_eq!(run.requests, ["hello", "what about tomorrow"]);
}

#[test]
fn a_tap_or_the_replys_own_words_leave_the_answer_playing() {
    let tap = HeardScript::default();
    // The reply's clause "One two." is heard through the microphone, a word at a time
    // and then whole.
    let own_sound = HeardScript {
        steps: vec![(1, vec![SttEvent::SpeechStarted, interim("one two")])],
        at_end: vec![end_of_turn("One two")],
    };
    for hold in [tap, own_sound] {
        let mut inputs = repeat(3, loud);
        inputs.push(pressed());
        inputs.extend(repeat(2, loud));
        inputs.extend([
            released(),
            played(4 * SPEECH_FRAME_SAMPLES as u64),
            LoopInput::Closed,
        ]);
        let (run, log) = run_with_key(
            vec![hello_after_three_frames(), HeardScript::default(), hold],
            inputs,
        );

        assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
        assert_eq!(log, ["check:hello", "pressed", "ended(false)"]);
        assert_eq!(
            run.outcomes,
            [AnswerOutcome::Completed {
                answer_text: "One two. Three four.".into()
            }]
        );
        // Nobody told the device it listens while the answer played.
        assert_eq!(
            states(&run),
            [
                LoopState::Listening,
                LoopState::Thinking,
                LoopState::Speaking,
                LoopState::Listening
            ]
        );
    }
}

#[test]
fn a_cancelled_hold_drops_what_was_said_and_the_next_turn_works() {
    let hold = HeardScript {
        steps: vec![(1, vec![SttEvent::SpeechStarted, end_of_turn("secret")])],
        at_end: Vec::new(),
    };
    let mut inputs = vec![pressed()];
    inputs.extend(repeat(1, loud));
    inputs.push(cancelled());
    inputs.extend(repeat(3, loud));
    inputs.extend([played(4 * SPEECH_FRAME_SAMPLES as u64), LoopInput::Closed]);
    let (run, log) = run_with_key(
        vec![HeardScript::default(), hold, hello_after_three_frames()],
        inputs,
    );

    assert_eq!(log, ["pressed", "ended(true)", "check:hello"]);
    assert_eq!(run.requests, ["hello"]);
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }]
    );
}

/// The answer to "hello" is cut by speech and its request "wait" is held, as the device's
/// stop report has not come: the loop is Thinking. Then the key is held with `hold`.
fn hold_while_thinking(hold: HeardScript) -> (Run, Vec<String>) {
    let interrupting = HeardScript {
        steps: vec![(1, vec![interim("wait")]), (2, vec![end_of_turn("wait")])],
        at_end: Vec::new(),
    };
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    // 500 ms of speech pause the voice; the recogniser that hears it confirms the cut.
    inputs.extend(repeat(25, loud));
    inputs.push(pressed());
    inputs.extend(repeat(2, loud));
    inputs.extend([
        released(),
        stopped(3 * SPEECH_FRAME_SAMPLES as u64),
        LoopInput::Closed,
    ]);
    run_with_key(
        vec![
            hello_after_three_frames(),
            HeardScript::default(),
            interrupting,
            hold,
        ],
        inputs,
    )
}

#[test]
fn held_while_thinking_a_tap_leaves_the_request_and_words_replace_it() {
    let (tap, log) = hold_while_thinking(HeardScript::default());
    assert_eq!(
        log,
        ["check:hello", "check:wait", "pressed", "ended(false)"]
    );
    assert_eq!(tap.requests, ["hello", "wait"]);

    let words = HeardScript {
        steps: vec![(1, vec![interim("actually")])],
        at_end: vec![end_of_turn("actually")],
    };
    let (replaced, log) = hold_while_thinking(words);
    assert!(log.contains(&"check:actually".to_owned()));
    assert_eq!(log.last().map(String::as_str), Some("ended(false)"));
    // "wait" was heard, but never answered: the words of the hold took its place, and
    // were answered once the cut answer was finished.
    assert_eq!(replaced.count(&heard("wait")), 1);
    assert_eq!(replaced.requests, ["hello", "actually"]);
    assert_eq!(replaced.calls[..3], ["answer", "finish", "answer"]);
    // Only the pause stopped the voice: thinking has no sound to stop.
    assert_eq!(tap.count(&LoopOutput::StopSpeech), 1);
    assert_eq!(replaced.count(&LoopOutput::StopSpeech), 1);
}

/// A voice that never makes a sound, so an answer that was asked for stays Thinking.
struct VoiceThatNeverSpeaks;

#[async_trait::async_trait]
impl TextToSpeech for VoiceThatNeverSpeaks {
    async fn speak(
        &self,
        _voice: Voice,
        _clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        Ok(boxed(futures::stream::pending()))
    }
}

/// The fake voice, with its first sound only after the loop has looked for it ten times:
/// once for each piece of the answer and for each microphone frame.
struct SlowVoice(FakeTextToSpeech);

#[async_trait::async_trait]
impl TextToSpeech for SlowVoice {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let mut chunks = self.0.speak(voice, clauses).await?;
        let mut looks = 0;
        Ok(boxed(futures::stream::poll_fn(move |context| {
            looks += 1;
            if looks <= 10 {
                context.waker().wake_by_ref();
                return std::task::Poll::Pending;
            }
            chunks.poll_next_unpin(context)
        })))
    }
}

/// "hello" is asked, and the same recogniser hears these steps while it is thought about.
fn run_while_thinking(
    voice: Arc<dyn TextToSpeech>,
    steps: Vec<(usize, Vec<SttEvent>)>,
    inputs: Vec<LoopInput>,
) -> (Run, Vec<String>) {
    let mut script = hello_after_three_frames();
    script.steps.extend(steps);
    let check = Arc::new(KeyCheck::default());
    let run = run_checked(
        Arc::new(ScriptedStt {
            scripts: Mutex::new(vec![script].into()),
        }),
        voice,
        vec!["One two. ", "Three four."],
        inputs,
        check.clone(),
    );
    let log = check.log.lock().unwrap().clone();
    (run, log)
}

#[test]
fn words_said_while_thinking_are_answered_after_the_first_answer() {
    let mut inputs = repeat(12, loud);
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(stopped(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let (run, log) = run_while_thinking(
        Arc::new(SlowVoice(FakeTextToSpeech::new())),
        vec![
            (5, vec![SttEvent::SpeechStarted]),
            (12, vec![end_of_turn("and tomorrow")]),
        ],
        inputs,
    );

    assert_eq!(run.requests, ["hello", "and tomorrow"]);
    assert_eq!(run.calls[..3], ["answer", "finish", "answer"]);
    assert_eq!(
        run.outcomes[0],
        AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }
    );
    assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
    assert_eq!(log, ["check:hello", "next words", "kept:and tomorrow"]);
}

/// "hello" is thought about, a visitor speaks, and the key goes down in the middle of it.
fn visitor_before_the_press(press_ends_with: Vec<SttEvent>) -> (Run, Vec<String>) {
    let mut first = hello_after_three_frames();
    first.steps.push((5, vec![SttEvent::SpeechStarted]));
    first.at_end = vec![end_of_turn("read me the mail")];
    let hold = HeardScript {
        steps: Vec::new(),
        at_end: press_ends_with,
    };
    let mut inputs = repeat(7, loud);
    inputs.push(pressed());
    inputs.extend(repeat(4, loud));
    inputs.push(released());
    inputs.push(LoopInput::Closed);
    let check = Arc::new(KeyCheck::default());
    let run = run_checked(
        Arc::new(ScriptedStt {
            scripts: Mutex::new(vec![first, hold].into()),
        }),
        Arc::new(VoiceThatNeverSpeaks),
        vec!["One two."],
        inputs,
        check.clone(),
    );
    let log = check.log.lock().unwrap().clone();
    (run, log)
}

#[test]
fn words_from_before_the_press_are_not_the_holds() {
    let (run, log) =
        visitor_before_the_press(vec![SttEvent::SpeechStarted, end_of_turn("set a timer")]);
    assert_eq!(run.requests, ["hello", "set a timer"]);
    // The hold's own words alone are checked with the rights of the key.
    assert!(log.contains(&"check:set a timer".to_owned()), "{log:?}");
    assert!(
        !log.iter().any(|it| it.starts_with("check:read")),
        "{log:?}"
    );

    // A tap leaves the request alone: the words before it are nobody's hold.
    let (tapped, log) = visitor_before_the_press(Vec::new());
    assert_eq!(tapped.requests, ["hello"]);
    assert!(!log.iter().any(|it| it.contains("read")), "{log:?}");
}

#[test]
fn speech_that_began_before_a_call_does_not_come_from_it() {
    // A visitor speaks from frame 4 on, the call starts at frame 7, and only at frame 8 the
    // recogniser reports the speech.
    let mut script = hello_after_three_frames();
    script.steps.extend([
        (8, vec![SttEvent::SpeechStarted]),
        (13, vec![end_of_turn("read me the mail")]),
    ]);
    let from = |call| {
        let origin = SpeechOrigin {
            call,
            ..SpeechOrigin::default()
        };
        LoopInput::MicrophoneFrom(
            AudioFrame {
                samples: vec![8000; FRAME_SAMPLES],
            },
            origin,
        )
    };
    let mut inputs = vec![from(None); 6];
    inputs.extend(vec![from(Some(1)); 7]);
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(stopped(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let check = Arc::new(KeyCheck::default());
    let run = run_checked(
        Arc::new(ScriptedStt {
            scripts: Mutex::new(vec![script].into()),
        }),
        Arc::new(SlowVoice(FakeTextToSpeech::new())),
        vec!["One two. ", "Three four."],
        inputs,
        check.clone(),
    );
    assert_eq!(run.requests, ["hello", "read me the mail"]);
    assert_eq!(
        *check.kept_origins.lock().unwrap(),
        [SpeechOrigin::default()]
    );
}

#[test]
fn a_sentence_over_a_paused_answer_is_not_lost_at_a_quick_press() {
    let over_the_answer = HeardScript {
        steps: vec![(25, vec![SttEvent::SpeechStarted])],
        at_end: vec![end_of_turn("and tomorrow")],
    };
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    // 500 ms of speech pause the answer, and the key is tapped in the middle of it.
    inputs.extend(repeat(27, loud));
    inputs.push(pressed());
    inputs.push(released());
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(stopped(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let (run, log) = run_with_key(
        vec![
            hello_after_three_frames(),
            HeardScript::default(),
            over_the_answer,
        ],
        inputs,
    );
    assert_eq!(run.requests, ["hello", "and tomorrow"]);
    assert_eq!(log.last().map(String::as_str), Some("kept:and tomorrow"));
}

#[test]
fn an_answer_waits_while_the_person_still_speaks() {
    let (run, _) = run_while_thinking(
        Arc::new(SlowVoice(FakeTextToSpeech::new())),
        vec![(4, vec![SttEvent::SpeechStarted])],
        repeat(40, loud),
    );
    assert_eq!(run.requests, ["hello"]);
    assert_eq!(run.speech_frames(), 0);
    // No captions either.
    let is_caption = |output: &LoopOutput| matches!(output, LoopOutput::SpeechClause { .. });
    assert!(!run.outputs.iter().any(is_caption));
}

#[test]
fn an_answer_does_not_wait_for_a_microphone_that_went_quiet() {
    // The person begins to speak and no frame comes any more, on a line that stays open.
    let mut script = hello_after_three_frames();
    script.steps.push((4, vec![SttEvent::SpeechStarted]));
    script.at_end = vec![end_of_turn("and")];
    let (mut input_tx, input_rx) = mpsc::channel(16);
    for input in repeat(6, loud) {
        input_tx.try_send(input).unwrap();
    }
    let line = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        drop(input_tx);
    });
    let run = run_on(
        Arc::new(ScriptedStt {
            scripts: Mutex::new(vec![script].into()),
        }),
        Arc::new(SlowVoice(FakeTextToSpeech::new())),
        vec!["One two."],
        input_rx,
        Arc::new(AlwaysForAssistant),
        QUICK,
    );
    line.join().unwrap();
    assert_eq!(run.speech_frames(), 2);
}

#[test]
fn words_heard_just_before_the_answer_sounds_are_kept() {
    // The whole turn is ready at the same moment as the first sound of the answer.
    let mut inputs = repeat(10, loud);
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(stopped(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let (run, _) = run_while_thinking(
        Arc::new(SlowVoice(FakeTextToSpeech::new())),
        vec![(
            10,
            vec![SttEvent::SpeechStarted, end_of_turn("and tomorrow")],
        )],
        inputs,
    );
    assert_eq!(run.requests, ["hello", "and tomorrow"]);
}

#[test]
fn only_the_newest_kept_turns_stay_and_the_timeline_names_the_rest() {
    let steps = (4..14)
        .map(|frame| {
            let text = format!("turn {frame}");
            (frame, vec![SttEvent::SpeechStarted, end_of_turn(&text)])
        })
        .collect();
    let mut inputs = repeat(15, loud);
    inputs.push(LoopInput::Closed);
    let (run, _) = run_while_thinking(Arc::new(VoiceThatNeverSpeaks), steps, inputs);
    let dropped = run.outputs.iter().find_map(|output| match output {
        LoopOutput::RequestFinished(timeline) => Some(
            timeline
                .steps()
                .iter()
                .filter(|step| **step == TimelineStep::KeptTurnDropped)
                .count(),
        ),
        _ => None,
    });
    assert_eq!(dropped, Some(2));
}

#[test]
fn a_misheard_word_in_an_interim_text_does_not_cut_the_answer() {
    let echo = HeardScript {
        steps: vec![
            (25, vec![SttEvent::SpeechStarted, interim("one too")]),
            (26, vec![end_of_turn("one two")]),
        ],
        at_end: Vec::new(),
    };
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(27, loud));
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let (run, _) = run_with_key(
        vec![hello_after_three_frames(), HeardScript::default(), echo],
        inputs,
    );
    assert_eq!(run.requests, ["hello"]);
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }]
    );
}

#[test]
fn a_stop_while_thinking_drops_the_request() {
    let (run, _) = run_while_thinking(
        Arc::new(VoiceThatNeverSpeaks),
        vec![(5, vec![SttEvent::SpeechStarted, end_of_turn("Stop.")])],
        repeat(8, loud),
    );
    assert_eq!(run.requests, ["hello"]);
    assert_eq!(run.calls, ["answer", "finish"]);
    assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
    assert_eq!(states(&run).last(), Some(&LoopState::Listening));
}

#[test]
fn the_answers_own_sound_does_not_cut_it() {
    let echo = HeardScript {
        steps: vec![(25, vec![SttEvent::SpeechStarted, end_of_turn("one two")])],
        at_end: Vec::new(),
    };
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(26, loud));
    inputs.push(stopped(2 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let (run, _) = run_with_key(
        vec![hello_after_three_frames(), HeardScript::default(), echo],
        inputs,
    );
    assert_eq!(run.requests, ["hello"]);
    assert_eq!(
        run.outcomes,
        [AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }]
    );
}

#[test]
fn words_of_a_hold_replace_an_answer_that_has_not_sounded_yet() {
    let hold = HeardScript {
        steps: vec![(1, vec![interim("actually")])],
        at_end: vec![end_of_turn("actually")],
    };
    let mut inputs = repeat(3, loud);
    inputs.push(pressed());
    inputs.extend(repeat(2, loud));
    inputs.extend([released(), LoopInput::Closed]);
    let run = run_checked(
        Arc::new(ScriptedStt {
            scripts: Mutex::new(vec![hello_after_three_frames(), hold].into()),
        }),
        Arc::new(VoiceThatNeverSpeaks),
        vec!["One two."],
        inputs,
        Arc::new(KeyCheck::default()),
    );

    assert_eq!(run.requests, ["hello", "actually"]);
    // The first answer ended once, before the second was asked for.
    assert_eq!(run.calls[..3], ["answer", "finish", "answer"]);
    assert_eq!(
        run.outcomes[0],
        AnswerOutcome::Interrupted {
            heard_text: String::new()
        }
    );
    assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
}

#[test]
fn words_of_the_reply_said_well_after_it_ended_are_the_persons() {
    let hold = HeardScript {
        // 40 frames are 800 ms, after the last sound of the reply.
        steps: vec![(40, vec![SttEvent::SpeechStarted, end_of_turn("four")])],
        at_end: Vec::new(),
    };
    let mut inputs = repeat(3, loud);
    inputs.push(pressed());
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(42, loud));
    inputs.extend([released(), LoopInput::Closed]);
    let (run, _) = run_with_key(
        vec![hello_after_three_frames(), HeardScript::default(), hold],
        inputs,
    );

    assert_eq!(run.requests, ["hello", "four"]);
}

#[test]
fn a_reply_that_ends_during_a_hold_leaves_the_hold_listening() {
    let hold = HeardScript {
        // The last sound of the reply comes through after the reply is over.
        steps: vec![(2, vec![end_of_turn("Three four")])],
        at_end: vec![end_of_turn("and tomorrow")],
    };
    let mut inputs = repeat(3, loud);
    inputs.push(pressed());
    inputs.extend(repeat(1, loud));
    inputs.push(played(4 * SPEECH_FRAME_SAMPLES as u64));
    inputs.extend(repeat(2, loud));
    inputs.extend([released(), LoopInput::Closed]);
    let (run, log) = run_with_key(
        vec![hello_after_three_frames(), HeardScript::default(), hold],
        inputs,
    );

    assert_eq!(
        run.outcomes[0],
        AnswerOutcome::Completed {
            answer_text: "One two. Three four.".into()
        }
    );
    assert_eq!(run.count(&LoopOutput::StopSpeech), 0);
    assert_eq!(run.requests, ["hello", "and tomorrow"]);
    // The device listens from the reply's end on, not only once the request is checked.
    assert_eq!(
        log,
        [
            "check:hello",
            "pressed",
            "listening(false)",
            "listening(false)",
            "check:and tomorrow",
            "ended(false)"
        ]
    );
}
