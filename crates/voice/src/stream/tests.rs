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
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::ids::Timestamp;

use super::*;

/// Says when it is dropped.
struct DropFlag(Arc<AtomicBool>);

impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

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
}

#[async_trait::async_trait]
impl VoiceAssistant for ScriptedAssistant {
    async fn answer(&self, _request_text: String) -> Result<AnswerStart, PortError> {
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
            },
            tag_offer: None,
        })
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        self.calls.lock().unwrap().push("finish");
        let dropped = self.stream_dropped.lock().unwrap().load(Ordering::SeqCst);
        self.stream_dropped_at_finish.lock().unwrap().push(dropped);
        self.outcomes.lock().unwrap().push(outcome);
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
    let assistant = Arc::new(ScriptedAssistant {
        pieces,
        outcomes: Mutex::new(Vec::new()),
        stream_dropped: Mutex::new(Arc::new(AtomicBool::new(false))),
        stream_dropped_at_finish: Mutex::new(Vec::new()),
        calls: Mutex::new(Vec::new()),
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
        QUICK,
    );
    let (mut input_tx, input_rx) = mpsc::channel(512);
    for input in inputs {
        input_tx.try_send(input).unwrap();
    }
    drop(input_tx);
    let (output_tx, output_rx) = mpsc::channel(1024);
    // The tests send every input the same way; no reports come on their own.
    let (_report_tx, report_rx) = mpsc::unbounded();
    block_on(voice_loop.run(input_rx, report_rx, output_tx));
    let outputs = block_on(output_rx.collect());
    let outcomes = assistant.outcomes.lock().unwrap().clone();
    let stream_dropped_at_finish = assistant.stream_dropped_at_finish.lock().unwrap().clone();
    let calls = assistant.calls.lock().unwrap().clone();
    Run {
        outputs,
        outcomes,
        stream_dropped_at_finish,
        calls,
    }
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
fn overheard_speech_shows_nothing_and_the_next_request_is_answered() {
    let (stt, received) = RecordingStt::new(vec![SttEvent::EndOfTurn {
        text: "computer hi".into(),
    }]);
    // Stream 0 hears "hello" (overheard); stream 1 hears the request.
    let mut inputs = repeat(5, loud);
    inputs.push(played(4 * FRAME_SAMPLES as u64));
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
    inputs.push(played(2 * FRAME_SAMPLES as u64));
    inputs.push(stopped(4 * FRAME_SAMPLES as u64));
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
    inputs.push(stopped(2 * FRAME_SAMPLES as u64));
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

    inputs.push(stopped(4 * FRAME_SAMPLES as u64));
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
    inputs.push(played(4 * FRAME_SAMPLES as u64));
    inputs.push(stopped(4 * FRAME_SAMPLES as u64));
    inputs.push(LoopInput::Closed);
    let run = run(Arc::new(FakeSpeechToText::new("hello", 3)), inputs);

    assert_eq!(run.outcomes.len(), 1);
    assert!(matches!(run.outcomes[0], AnswerOutcome::Completed { .. }));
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
    let (stt, _received) = RecordingStt::new(Vec::new());
    let mut inputs = repeat(3, loud);
    inputs.push(played(2 * FRAME_SAMPLES as u64));
    // 600 ms of speech, then 1200 ms of silence.
    inputs.extend(repeat(30, loud));
    inputs.extend(repeat(60, quiet));
    // The device's stop report: the answer goes on from there.
    inputs.push(stopped(2 * FRAME_SAMPLES as u64));
    // The device plays the whole answer, so it completes by playback.
    inputs.push(played(4 * FRAME_SAMPLES as u64));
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

#[test]
fn closing_before_the_answer_is_played_keeps_only_what_was_heard() {
    let mut inputs = repeat(3, loud);
    // Everything is sent, but only clause 0 is played when the line closes.
    inputs.push(played(2 * FRAME_SAMPLES as u64));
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
    inputs.push(played(2 * FRAME_SAMPLES as u64));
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
    inputs.push(played(played_frames * FRAME_SAMPLES as u64));
    inputs.extend(repeat(20, loud));
    inputs.push(stopped(played_frames * FRAME_SAMPLES as u64));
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
    inputs.push(played(2 * FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(played(2 * FRAME_SAMPLES as u64));
    // The stop report: "Three" was heard as well.
    inputs.push(stopped(3 * FRAME_SAMPLES as u64));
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
    inputs.push(played(2 * FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(stopped(3 * FRAME_SAMPLES as u64));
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
    let frames = |count: u64| count * FRAME_SAMPLES as u64;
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
    let frames = |count: u64| count * FRAME_SAMPLES as u64;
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
            frames: vec![AudioFrame::silence(); 2],
            last: clause.id == 0,
            timings: None,
        })))
    }
}

#[test]
fn a_clause_without_its_final_chunk_is_not_credited() {
    let mut inputs = repeat(3, loud);
    inputs.push(played(4 * FRAME_SAMPLES as u64));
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
                vec![AudioFrame::silence(); 2]
            } else {
                Vec::new()
            },
            last: true,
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
    completed.push(played(2 * FRAME_SAMPLES as u64));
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
    cut.push(stopped(2 * FRAME_SAMPLES as u64));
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
    inputs.push(played(2 * FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(stopped(2 * FRAME_SAMPLES as u64));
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
    inputs.push(played(2 * FRAME_SAMPLES as u64));
    inputs.extend(repeat(30, loud));
    inputs.push(stopped(2 * FRAME_SAMPLES as u64));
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
    cut.push(played(2 * FRAME_SAMPLES as u64));
    cut.extend(repeat(30, loud));
    cut.push(LoopInput::Closed);
    let cut = run(Arc::new(FakeSpeechToText::new("hello", 3)), cut);
    assert!(!cut.stream_dropped_at_finish.is_empty());
    assert!(cut.stream_dropped_at_finish.iter().all(|dropped| *dropped));

    let mut completed = repeat(3, loud);
    completed.push(played(4 * FRAME_SAMPLES as u64));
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
