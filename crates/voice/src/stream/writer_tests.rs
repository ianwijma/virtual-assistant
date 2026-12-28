//! What goes to the recogniser that writes down requests, and what its text is used for.

use std::sync::{Arc, Mutex};

use futures::channel::mpsc;
use futures::executor::block_on;
use futures::{FutureExt, StreamExt};
use heem_core::fakes::{FakeClock, FakeTextToSpeech};
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::text_to_speech::Voice;
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};
use heem_protocol::ids::Timestamp;
use heem_protocol::push_to_talk::PushToTalkChange;

use super::*;

/// The own recogniser: speech from the second frame on, and this text at the sixth.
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
                match number {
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
    .with_request_writer(Some(Arc::new(company)));
    let mut inputs = Vec::new();
    if key {
        inputs.push(LoopInput::PushToTalk(PushToTalkChange::Pressed));
    }
    inputs.extend(vec![
        LoopInput::Microphone(AudioFrame {
            samples: vec![8000; FRAME_SAMPLES],
        });
        6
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
    let received = received.lock().unwrap().clone();
    (requests, shown, received)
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
