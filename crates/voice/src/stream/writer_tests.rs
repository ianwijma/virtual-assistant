//! What goes to the recogniser that writes down requests, and what its text is used for.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::channel::{mpsc, oneshot};
use futures::executor::block_on;
use futures::{FutureExt, SinkExt, StreamExt};
use heem_core::fakes::{FakeClock, FakeTextToSpeech};
use heem_core::ports::sound::PlaybackPosition;
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::Voice;
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::ids::Timestamp;
use heem_protocol::push_to_talk::PushToTalkChange;

use super::*;

/// The own recogniser: in every six frames speech from the second on, and this text at the
/// sixth.
struct HearsText(&'static str);

#[async_trait::async_trait]
impl SpeechToText for HearsText {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let text = self.0;
        Ok(boxed(audio.enumerate().filter_map(
            move |(number, _)| async move {
                match number % 6 {
                    1 => Some(SttEvent::SpeechStarted),
                    5 => Some(SttEvent::EndOfTurn { text: text.into() }),
                    _ => None,
                }
            },
        )))
    }
}

/// "Jeff" in the text calls the assistant.
struct CalledJeff {
    spoken_to: bool,
    answered: bool,
}

#[async_trait::async_trait]
impl SummonCheck for CalledJeff {
    async fn check(&self, heard_text: &str, _utterance: &[AudioFrame]) -> SummonVerdict {
        if self.spoken_to {
            return SummonVerdict::ForAssistant {
                request_text: heard_text.to_owned(),
            };
        }
        match heard_text.split_once("Jeff ") {
            Some((_, request)) => SummonVerdict::ForAssistant {
                request_text: request.to_owned(),
            },
            None => SummonVerdict::NotForAssistant,
        }
    }

    fn is_spoken_to(&self) -> bool {
        self.spoken_to
    }

    fn is_answered(&self) -> bool {
        self.answered
    }

    fn request_in(&self, heard_text: &str) -> String {
        heard_text.replace("Hey Geoff, ", "")
    }
}

/// Notes what it is sent, and gives one text.
struct Company {
    text: Result<&'static str, PortError>,
    /// For each request, whether it came while it was said, and its number of frames.
    received: Arc<Mutex<Vec<(bool, usize)>>>,
}

impl RequestWriter for Company {
    fn write_down(&self, _language: String, sound: RequestSound) -> WrittenRequest {
        let text = self.text.clone().map(str::to_owned);
        let received = self.received.clone();
        async move {
            let sent = match sound {
                RequestSound::Whole(frames) => (false, frames.len()),
                RequestSound::Live(frames) => (true, frames.count().await),
            };
            received.lock().unwrap().push(sent);
            text
        }
        .boxed()
    }
}

struct Answers(Mutex<Vec<String>>);

#[async_trait::async_trait]
impl VoiceAssistant for Answers {
    async fn answer(&self, request_text: String) -> Result<AnswerStart, PortError> {
        self.0.lock().unwrap().push(request_text);
        Ok(AnswerStart {
            pieces: boxed(futures::stream::iter(["Fine.".to_owned()])),
            voice: Voice::default(),
            tag_offer: None,
            request_id: None,
        })
    }

    async fn finish(&self, _outcome: AnswerOutcome) {}
}

/// The requests the assistant got, what the person was shown, and what the company was sent.
type Heard = (Vec<String>, Vec<String>, Vec<(bool, usize)>);

fn run(
    heard: &'static str,
    text: Result<&'static str, PortError>,
    check: CalledJeff,
    key: bool,
) -> Heard {
    let received = Arc::new(Mutex::new(Vec::new()));
    let company = Company {
        text,
        received: received.clone(),
    };
    let (requests, shown) = run_with(heard, Arc::new(company), check, key, 6);
    let received = received.lock().unwrap().clone();
    (requests, shown, received)
}

/// The same with any writer, and this many frames.
fn run_with(
    heard: &'static str,
    writer: Arc<dyn RequestWriter>,
    check: CalledJeff,
    key: bool,
    frame_count: usize,
) -> (Vec<String>, Vec<String>) {
    let assistant = Arc::new(Answers(Mutex::new(Vec::new())));
    let voice_loop = VoiceLoop::new(
        Arc::new(HearsText(heard)),
        Arc::new(FakeTextToSpeech::new()),
        SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 700,
        },
        assistant.clone(),
        Arc::new(check),
        Box::new(LoudnessGate),
        Arc::new(FakeClock::new(Timestamp(0))),
        InterruptionSettings {
            interrupt_speech_ms: 500,
            speech_gap_ms: 200,
            false_interruption_silence_ms: 1000,
        },
    )
    .with_request_writer(Some(writer));
    let mut inputs = Vec::new();
    if key {
        inputs.push(LoopInput::PushToTalk(PushToTalkChange::Pressed));
    }
    inputs.extend(vec![
        LoopInput::Microphone(AudioFrame {
            samples: vec![8000; FRAME_SAMPLES],
        });
        frame_count
    ]);
    if key {
        inputs.push(LoopInput::PushToTalk(PushToTalkChange::Released));
    }
    let (mut input_tx, input_rx) = mpsc::channel(inputs.len() + 1);
    for input in inputs {
        input_tx.try_send(input).unwrap();
    }
    drop(input_tx);
    let (output_tx, output_rx) = mpsc::channel(256);
    let (_report_tx, report_rx) = mpsc::unbounded();
    block_on(voice_loop.run(input_rx, report_rx, output_tx));
    let shown = block_on(output_rx.collect::<Vec<LoopOutput>>())
        .into_iter()
        .filter_map(|output| match output {
            LoopOutput::Heard { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    let requests = assistant.0.lock().unwrap().clone();
    (requests, shown)
}

/// Notes whether the sound of a turn had ended when the next one began.
#[derive(Default)]
struct TwoLines {
    sounds: Mutex<Vec<Stream<'static, AudioFrame>>>,
    first_ended: Mutex<Option<bool>>,
}

impl RequestWriter for Arc<TwoLines> {
    fn write_down(&self, _language: String, sound: RequestSound) -> WrittenRequest {
        let RequestSound::Live(frames) = sound else {
            panic!("the key says at once that it is for the assistant");
        };
        let mut sounds = self.sounds.lock().unwrap();
        if let Some(first) = sounds.last_mut() {
            let mut ended = false;
            while let Some(next) = first.next().now_or_never() {
                if next.is_none() {
                    ended = true;
                    break;
                }
            }
            *self.first_ended.lock().unwrap() = Some(ended);
        }
        sounds.push(frames);
        let text = ["Turn on", "the lights."][sounds.len() - 1];
        futures::future::ready(Ok(text.to_owned())).boxed()
    }
}

#[test]
fn a_pause_while_the_key_is_held_ends_the_sound_of_that_turn() {
    let lines = Arc::new(TwoLines::default());
    let held = CalledJeff {
        spoken_to: true,
        answered: true,
    };
    let (requests, _) = run_with("turn on", Arc::new(lines.clone()), held, true, 12);
    assert_eq!(requests, ["Turn on the lights."]);
    assert_eq!(*lines.first_ended.lock().unwrap(), Some(true));
}

/// Gives these texts in turn, for each request that is written down.
struct Texts(Mutex<Vec<Result<&'static str, PortError>>>);

impl RequestWriter for Texts {
    fn write_down(&self, _language: String, _sound: RequestSound) -> WrittenRequest {
        let text = self.0.lock().unwrap().remove(0);
        futures::future::ready(text.map(str::to_owned)).boxed()
    }
}

#[test]
fn one_failed_turn_of_a_hold_keeps_the_text_of_the_others() {
    for failed in [Err(PortError::unavailable("no internet")), Ok("")] {
        let texts = Texts(Mutex::new(vec![Ok("Turn on the lights"), failed]));
        let held = CalledJeff {
            spoken_to: true,
            answered: true,
        };
        let (requests, _) = run_with("and wait", Arc::new(texts), held, true, 12);
        assert_eq!(requests, ["Turn on the lights and wait"]);
    }
}

/// The frames of one turn in the tests below.
const TURN_FRAMES: usize = 20;

/// Hears these texts, one for every [`TURN_FRAMES`] frames, and reports that somebody speaks
/// only halfway.
struct ReportsLate {
    texts: Arc<Mutex<Vec<&'static str>>>,
    frames_heard: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl SpeechToText for ReportsLate {
    async fn transcribe(
        &self,
        _settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let texts = self.texts.clone();
        let frames_heard = self.frames_heard.clone();
        let events = audio.enumerate().filter_map(move |(number, _)| {
            frames_heard.fetch_add(1, Ordering::SeqCst);
            let event = match number % TURN_FRAMES {
                10 => Some(SttEvent::SpeechStarted),
                19 => Some(SttEvent::EndOfTurn {
                    text: texts.lock().unwrap().remove(0).into(),
                }),
                _ => None,
            };
            futures::future::ready(event)
        });
        Ok(boxed(events))
    }
}

/// Writes down the first request only when it is told to, and the others at once. Notes the
/// number of frames of each.
struct SlowAtFirst {
    first: Mutex<Option<oneshot::Receiver<&'static str>>>,
    received: Arc<Mutex<Vec<usize>>>,
}

impl RequestWriter for SlowAtFirst {
    fn write_down(&self, _language: String, sound: RequestSound) -> WrittenRequest {
        let RequestSound::Whole(frames) = sound else {
            panic!("nobody is spoken to before the wake word");
        };
        self.received.lock().unwrap().push(frames.len());
        match self.first.lock().unwrap().take() {
            Some(text) => async move { Ok(text.await.expect("told").to_owned()) }.boxed(),
            None => futures::future::ready(Ok("the better second".to_owned())).boxed(),
        }
    }
}

/// Notes the requests and how each ended.
#[derive(Default)]
struct Notes {
    requests: Mutex<Vec<String>>,
    outcomes: Mutex<Vec<AnswerOutcome>>,
}

#[async_trait::async_trait]
impl VoiceAssistant for Notes {
    async fn answer(&self, request_text: String) -> Result<AnswerStart, PortError> {
        self.requests.lock().unwrap().push(request_text);
        Ok(AnswerStart {
            pieces: boxed(futures::stream::iter(["Fine.".to_owned()])),
            voice: Voice::default(),
            tag_offer: None,
            request_id: None,
        })
    }

    async fn finish(&self, outcome: AnswerOutcome) {
        self.outcomes.lock().unwrap().push(outcome);
    }
}

/// A running loop whose first request waits for its better text.
struct Waiting {
    inputs: mpsc::Sender<LoopInput>,
    better_text: oneshot::Sender<&'static str>,
    frames_heard: Arc<AtomicUsize>,
    received: Arc<Mutex<Vec<usize>>>,
    assistant: Arc<Notes>,
}

impl Waiting {
    /// Say one turn, and wait until the recogniser has heard it.
    async fn say_turn(&mut self) {
        let heard = self.frames_heard.load(Ordering::SeqCst) + TURN_FRAMES;
        for _ in 0..TURN_FRAMES {
            self.send(LoopInput::Microphone(AudioFrame::silence()))
                .await;
        }
        let frames_heard = self.frames_heard.clone();
        until("the loop hears", || {
            frames_heard.load(Ordering::SeqCst) == heard
        })
        .await;
    }

    async fn send(&mut self, input: LoopInput) {
        self.inputs.send(input).await.unwrap();
    }

    fn requests(&self) -> Vec<String> {
        self.assistant.requests.lock().unwrap().clone()
    }
}

/// Wait until it is so, for less than the loop waits for a better text.
async fn until(what: &str, is_so: impl Fn() -> bool) {
    for _ in 0..400 {
        if is_so() {
            return;
        }
        futures_timer::Delay::new(Duration::from_millis(5)).await;
    }
    panic!("this never came: {what}");
}

/// Say "hey Jeff what dime is it", and hand over while its better text is waited for. The
/// texts are those of the turns after it.
fn while_waiting<F: Future<Output = ()>>(
    texts: Vec<&'static str>,
    check: CalledJeff,
    test: impl FnOnce(Waiting) -> F,
) {
    let frames_heard = Arc::new(AtomicUsize::new(0));
    let received = Arc::new(Mutex::new(Vec::new()));
    let assistant = Arc::new(Notes::default());
    let (better_text, first) = oneshot::channel();
    let mut all_texts = vec!["hey Jeff what dime is it"];
    all_texts.extend(texts);
    let voice_loop = VoiceLoop::new(
        Arc::new(ReportsLate {
            texts: Arc::new(Mutex::new(all_texts)),
            frames_heard: frames_heard.clone(),
        }),
        Arc::new(FakeTextToSpeech::new()),
        SttSettings {
            language: "en".into(),
            early_end_ms: 300,
            end_ms: 700,
        },
        assistant.clone(),
        Arc::new(check),
        Box::new(LoudnessGate),
        Arc::new(FakeClock::new(Timestamp(0))),
        InterruptionSettings {
            interrupt_speech_ms: 500,
            speech_gap_ms: 200,
            false_interruption_silence_ms: 1000,
        },
    )
    .with_request_writer(Some(Arc::new(SlowAtFirst {
        first: Mutex::new(Some(first)),
        received: received.clone(),
    })));
    let (inputs, input_rx) = mpsc::channel(1);
    let (output_tx, output_rx) = mpsc::channel(256);
    let (_report_tx, report_rx) = mpsc::unbounded();
    let mut waiting = Waiting {
        inputs,
        better_text,
        frames_heard,
        received,
        assistant,
    };
    let script = async move {
        waiting.say_turn().await;
        let received = waiting.received.clone();
        until("the first request is sent", || {
            received.lock().unwrap().len() == 1
        })
        .await;
        test(waiting).await;
    };
    block_on(async {
        let run = voice_loop.run(input_rx, report_rx, output_tx);
        futures::join!(run, script, output_rx.for_each(async |_| {}));
    });
}

#[test]
fn what_is_said_while_the_better_text_is_waited_for_is_heard_whole() {
    let texts = vec!["hey Jeff and the second"];
    while_waiting(texts, NOT_SPOKEN_TO, async |mut waiting| {
        waiting.say_turn().await;
        assert_eq!(waiting.requests(), Vec::<String>::new());
        let (unused, _) = oneshot::channel();
        let better_text = std::mem::replace(&mut waiting.better_text, unused);
        better_text.send("Hey Geoff, what time is it?").unwrap();
        let assistant = waiting.assistant.clone();
        until("the first request is asked", || {
            assistant.requests.lock().unwrap().len() == 1
        })
        .await;
        // The device plays the answer to its end, and says that it stopped.
        for playback_stopped in [false, true] {
            waiting
                .send(LoopInput::Played {
                    position: PlaybackPosition {
                        samples_played: 1_000_000,
                        output_delay_ms: 0,
                    },
                    playback_stopped,
                })
                .await;
        }
        until("the second request is asked", || {
            assistant.requests.lock().unwrap().len() == 2
        })
        .await;
        assert_eq!(
            waiting.requests(),
            ["what time is it?", "the better second"]
        );
        // All of the second turn: the ten frames before the report, and those after it.
        assert_eq!(waiting.received.lock().unwrap()[1], TURN_FRAMES);
    });
}

#[test]
fn stop_ends_the_wait_for_the_better_text() {
    while_waiting(vec!["stop"], NOT_SPOKEN_TO, async |mut waiting| {
        waiting.say_turn().await;
        let assistant = waiting.assistant.clone();
        until("the request ends", || {
            !assistant.outcomes.lock().unwrap().is_empty()
        })
        .await;
        // It started with the own text, and nothing of its answer was heard.
        assert_eq!(waiting.requests(), ["what dime is it"]);
        let cut = AnswerOutcome::Interrupted {
            heard_text: String::new(),
        };
        assert_eq!(*waiting.assistant.outcomes.lock().unwrap(), [cut]);
    });
}

#[test]
fn a_held_key_replaces_the_request_whose_better_text_is_waited_for() {
    // The check of the hold finds the name in its text.
    let texts = vec!["hey Jeff and the second"];
    while_waiting(texts, NOT_SPOKEN_TO, async |mut waiting| {
        waiting
            .send(LoopInput::PushToTalk(PushToTalkChange::Pressed))
            .await;
        waiting.say_turn().await;
        waiting
            .send(LoopInput::PushToTalk(PushToTalkChange::Released))
            .await;
        let assistant = waiting.assistant.clone();
        until("the hold is asked", || {
            !assistant.requests.lock().unwrap().is_empty()
        })
        .await;
        assert_eq!(waiting.requests(), ["the better second"]);
    });
}

const NOT_SPOKEN_TO: CalledJeff = CalledJeff {
    spoken_to: false,
    answered: true,
};

#[test]
fn what_is_overheard_goes_to_nobody() {
    let (requests, shown, sent) = run("dinner is ready", Ok("Dinner"), NOT_SPOKEN_TO, false);
    assert_eq!((requests, shown, sent), (vec![], vec![], vec![]));
}

#[test]
fn a_request_with_the_wake_word_is_sent_when_it_is_over() {
    let better = Ok("Hey Geoff, what time is it?");
    let (requests, shown, sent) = run("hey Jeff what dime is it", better, NOT_SPOKEN_TO, false);
    assert_eq!(requests, ["what time is it?"]);
    assert_eq!(shown, requests, "the person sees the text that is answered");
    // All six frames, with the short run-up before the speech was noticed.
    assert_eq!(sent, [(false, 6)]);
}

#[test]
fn speech_in_a_conversation_goes_along_while_it_is_said() {
    let spoken_to = CalledJeff {
        spoken_to: true,
        answered: true,
    };
    let (requests, _, sent) = run("and to morrow", Ok("And tomorrow?"), spoken_to, false);
    assert_eq!(requests, ["And tomorrow?"]);
    assert_eq!(sent, [(true, 6)]);
}

#[test]
fn so_does_speech_while_the_key_is_held() {
    // The check of a held key takes the whole text.
    let held = CalledJeff {
        spoken_to: true,
        answered: true,
    };
    let (requests, _, sent) = run("and to morrow", Ok("And tomorrow?"), held, true);
    assert_eq!(requests, ["And tomorrow?"]);
    assert_eq!(sent, [(true, 6)]);
}

#[test]
fn without_a_text_from_the_company_the_own_one_counts() {
    for failed in [Err(PortError::unavailable("no internet")), Ok(" ")] {
        let (requests, _, sent) = run("hey Jeff stop the music", failed, NOT_SPOKEN_TO, false);
        assert_eq!(requests, ["stop the music"]);
        assert_eq!(sent.len(), 1);
    }
}

#[test]
fn a_refused_voice_goes_to_nobody() {
    let refused = CalledJeff {
        spoken_to: false,
        answered: false,
    };
    let (requests, _, sent) = run("hey Jeff open the door", Ok("Open"), refused, false);
    // The refusal is what the assistant answers.
    assert_eq!(requests, ["open the door"]);
    assert!(sent.is_empty());
}
