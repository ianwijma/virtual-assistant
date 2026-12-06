//! The loop runs on fakes. The inputs are all queued before the run, and the
//! loop handles what its own streams have ready before the next input, so the
//! order is fixed and nothing here waits on a clock.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use futures::StreamExt;
use futures::channel::mpsc;
use futures::executor::block_on;
use heem_core::fakes::{FakeClock, FakeSpeechToText, FakeTextToSpeech};
use heem_core::ports::sound::PlaybackPosition;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::ids::Timestamp;

use super::*;

/// The assistant of the tests: it answers with fixed pieces and notes how
/// each answer ended.
struct ScriptedAssistant {
    pieces: Vec<&'static str>,
    outcomes: Mutex<Vec<AnswerOutcome>>,
}

#[async_trait::async_trait]
impl VoiceAssistant for ScriptedAssistant {
    async fn answer(&self, _request_text: String) -> Result<Stream<'static, String>, PortError> {
        let pieces: Vec<String> = self
            .pieces
            .iter()
            .map(|piece| (*piece).to_owned())
            .collect();
        Ok(boxed(futures::stream::iter(pieces)))
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        self.outcomes.lock().unwrap().push(outcome);
    }
}

/// Hears the first request like the fake does, and nothing after that.
struct QuietAfterFirstRequest {
    first: FakeSpeechToText,
    calls: AtomicUsize,
}

#[async_trait::async_trait]
impl SpeechToText for QuietAfterFirstRequest {
    async fn transcribe(
        &self,
        settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            self.first.transcribe(settings, audio).await
        } else {
            Ok(boxed(futures::stream::pending()))
        }
    }
}

struct Run {
    outputs: Vec<LoopOutput>,
    outcomes: Vec<AnswerOutcome>,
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
    LoopInput::Played(PlaybackPosition {
        samples_played,
        output_delay_ms: 0,
    })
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

fn run_with(
    stt: Arc<dyn SpeechToText>,
    tts: Arc<dyn TextToSpeech>,
    pieces: Vec<&'static str>,
    inputs: Vec<LoopInput>,
) -> Run {
    let assistant = Arc::new(ScriptedAssistant {
        pieces,
        outcomes: Mutex::new(Vec::new()),
    });
    let voice_loop = VoiceLoop::new(
        stt,
        tts,
        Voice {
            id: "test".into(),
            language: "en".into(),
        },
        SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 700,
        },
        assistant.clone(),
        Box::new(LoudnessGate),
        Arc::new(FakeClock::new(Timestamp(0))),
        QUICK,
    );
    let (mut input_tx, input_rx) = mpsc::channel(512);
    for input in inputs {
        input_tx.try_send(input).unwrap();
    }
    drop(input_tx);
    let (output_tx, output_rx) = mpsc::channel(1024);
    block_on(voice_loop.run(input_rx, output_tx));
    let outputs = block_on(output_rx.collect());
    let outcomes = assistant.outcomes.lock().unwrap().clone();
    Run { outputs, outcomes }
}

fn repeat(count: usize, input: fn() -> LoopInput) -> Vec<LoopInput> {
    (0..count).map(|_| input()).collect()
}

#[test]
fn a_request_is_answered_and_spoken() {
    let mut inputs = repeat(3, loud);
    inputs.push(played(4 * FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    let heard = LoopOutput::Heard {
        text: "hello".into(),
        done: true,
    };
    assert_eq!(run.count(&heard), 1);
    // The fake voice gives one frame per word: four words.
    assert_eq!(run.speech_frames(), 4);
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
}

#[test]
fn words_over_the_answer_cut_it_at_the_clause_that_was_heard() {
    let mut inputs = repeat(3, loud);
    // Clause 0 ("One two.") is played, clause 1 is not.
    inputs.push(played(2 * FRAME_SAMPLES as u64));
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
    inputs.push(played(3 * FRAME_SAMPLES as u64));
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
            let mut frames = vec![AudioFrame::silence()];
            frames.extend(vec![
                AudioFrame {
                    samples: vec![1000; FRAME_SAMPLES]
                };
                10
            ]);
            frames.push(AudioFrame::silence());
            SpeechChunk {
                clause: clause.id,
                frames,
                last: true,
                timings: None,
            }
        })))
    }
}

#[test]
fn without_word_times_the_cut_is_estimated_from_the_text() {
    // "aa bb": "bb" starts at 3/5 of the text. The sound is 10 frames after
    // 1 silent frame, so "bb" starts at 320 + 0.6 * 3200 = 2240 samples.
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
    assert_eq!(heard(2300), interrupted("aa"));
    assert_eq!(heard(2200), interrupted(""));
}

#[test]
fn a_pause_without_words_goes_on_from_where_it_was_played() {
    let stt = QuietAfterFirstRequest {
        first: FakeSpeechToText::new("hello", 3),
        calls: AtomicUsize::new(0),
    };
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * FRAME_SAMPLES as u64));
    // 600 ms of speech, then 1200 ms of silence.
    inputs.extend(repeat(30, loud));
    inputs.extend(repeat(60, quiet));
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
    // 2000 ms is 100 frames.
    assert_eq!(speech_frames_until_event(settings, &[true; 99]), None);
    assert_eq!(
        speech_frames_until_event(settings, &[true; 100]),
        Some(InterruptionEvent::Pause)
    );
}

#[test]
fn a_long_gap_resets_the_speech_count_and_a_short_one_does_not() {
    let with_gap = |gap_frames: usize| {
        let mut frames = vec![true; 60];
        frames.extend(vec![false; gap_frames]);
        frames.extend(vec![true; 60]);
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
    assert!((0..100).any(|_| tracker.push_frame(true) == Some(InterruptionEvent::Pause)));
    assert!(tracker.is_paused());
    assert_eq!(tracker.push_frame(false), None);
    assert_eq!(tracker.confirm(), Some(InterruptionEvent::Confirmed));

    let mut tracker = InterruptionTracker::new(settings);
    for _ in 0..100 {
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
