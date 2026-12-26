//! `DeepgramSpeechToText`: Deepgram's live transcription over a websocket.

use futures::channel::mpsc::{UnboundedSender, unbounded};
use futures::stream::{self, StreamExt};
use futures::{Sink, SinkExt};
use heem_core::ports::speech_to_text::{SpeechToText, SttEvent, SttSettings};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, FRAME_MS};
use serde::Deserialize;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::{Error as WebSocketError, Message};

use super::websocket::connect;
use super::{runtime, until_dropped};
use crate::cancel::{OutputDropped, watch};

/// The model used when none is chosen.
pub const DEFAULT_MODEL: &str = "nova-3";

const LISTEN_URL: &str = "wss://api.deepgram.com/v1/listen";

/// Speech to text by Deepgram.
pub struct DeepgramSpeechToText {
    api_key: String,
    model: String,
}

impl DeepgramSpeechToText {
    /// With the default model.
    pub fn new(api_key: String) -> Self {
        Self::with_model(api_key, DEFAULT_MODEL.to_string())
    }

    /// With a chosen model.
    pub fn with_model(api_key: String, model: String) -> Self {
        Self { api_key, model }
    }
}

#[async_trait::async_trait]
impl SpeechToText for DeepgramSpeechToText {
    async fn transcribe(
        &self,
        settings: SttSettings,
        audio: Stream<'static, AudioFrame>,
    ) -> Result<Stream<'static, SttEvent>, PortError> {
        let runtime = runtime()?;
        let url = reqwest::Url::parse_with_params(
            LISTEN_URL,
            [
                ("model", self.model.as_str()),
                ("language", settings.language.as_str()),
                ("encoding", "linear16"),
                ("sample_rate", "16000"),
                ("channels", "1"),
                ("interim_results", "true"),
                ("vad_events", "true"),
                ("endpointing", &settings.early_end_ms.to_string()),
                ("smart_format", "true"),
            ],
        )
        .map_err(|_| PortError::other("deepgram: bad address"))?;
        let socket = connect(
            "deepgram",
            url.as_str(),
            &[("Authorization", format!("Token {}", self.api_key))],
        )
        .await?;
        let (events_tx, events_rx) = unbounded::<SttEvent>();
        let (events_rx, dropped) = watch(events_rx);
        let (sink, reader) = socket.split();
        runtime.spawn(listen(settings, audio, sink, reader, events_tx, dropped));
        Ok(boxed(events_rx))
    }
}

/// What the listening loop hears.
enum Heard {
    Frame(AudioFrame),
    AudioEnded,
    Server(Message),
    /// The socket failed.
    SocketFailed,
    /// The socket ended without a close message.
    SocketEnded,
}

/// Send the frames, read the transcripts and send events, until the socket
/// closes or nobody listens any more. A turn that has text is ended only when
/// the server closes with the normal code (1000) after the audio ended; a
/// failure, another close code, a bare end of the socket or an early close
/// just ends the stream, without an end of turn.
async fn listen<W, R>(
    settings: SttSettings,
    audio: Stream<'static, AudioFrame>,
    mut sink: W,
    reader: R,
    events: UnboundedSender<SttEvent>,
    mut dropped: OutputDropped,
) where
    W: Sink<Message> + Unpin,
    R: futures::Stream<Item = Result<Message, WebSocketError>> + Unpin,
{
    let heard = stream::select(
        audio
            .map(Heard::Frame)
            .chain(stream::once(async { Heard::AudioEnded })),
        reader
            .map(|message| message.map_or(Heard::SocketFailed, Heard::Server))
            .chain(stream::once(async { Heard::SocketEnded })),
    );
    let mut heard = Box::pin(heard);
    let mut turn = DeepgramTurn::new(settings.early_end_ms, settings.end_ms);
    let mut audio_ended = false;
    let mut drained = false;

    while let Some(next) = dropped.next_of(&mut heard).await {
        let turn_events = match next {
            Heard::Frame(frame) => {
                let bytes: Vec<u8> = frame
                    .samples
                    .iter()
                    .flat_map(|sample| sample.to_le_bytes())
                    .collect();
                let sent = until_dropped(&mut dropped, sink.send(Message::binary(bytes))).await;
                if !matches!(sent, Some(Ok(()))) {
                    break;
                }
                turn.on_frame_sent()
            }
            Heard::AudioEnded => {
                audio_ended = true;
                let close = Message::text(r#"{"type":"CloseStream"}"#);
                let sent = until_dropped(&mut dropped, sink.send(close)).await;
                if !matches!(sent, Some(Ok(()))) {
                    break;
                }
                Vec::new()
            }
            Heard::Server(Message::Text(text)) => turn.on_message(&parse_message(text.as_str())),
            Heard::Server(Message::Close(frame)) => {
                drained = audio_ended && frame.is_some_and(|frame| frame.code == CloseCode::Normal);
                break;
            }
            Heard::SocketFailed | Heard::SocketEnded => break,
            Heard::Server(_) => Vec::new(),
        };
        for event in turn_events {
            if events.unbounded_send(event).is_err() {
                return;
            }
        }
    }
    if drained && !events.is_closed() {
        for event in turn.on_close() {
            let _ = events.unbounded_send(event);
        }
    }
    let _ = until_dropped(&mut dropped, sink.close()).await;
}

/// A message from the server, as far as the turns need it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ServerMessage {
    SpeechStarted,
    Results {
        transcript: String,
        is_final: bool,
        speech_final: bool,
    },
    Other,
}

/// Only the type, read first: the other fields differ by type (`channel` is
/// an object in `Results` and an array in `SpeechStarted`).
#[derive(Deserialize)]
struct RawKind {
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Deserialize)]
struct RawResults {
    #[serde(default)]
    is_final: bool,
    #[serde(default)]
    speech_final: bool,
    channel: Option<RawChannel>,
}

#[derive(Deserialize)]
struct RawChannel {
    #[serde(default)]
    alternatives: Vec<RawAlternative>,
}

#[derive(Deserialize)]
struct RawAlternative {
    #[serde(default)]
    transcript: String,
}

/// Read one text message of the server.
pub(super) fn parse_message(text: &str) -> ServerMessage {
    let Ok(raw) = serde_json::from_str::<RawKind>(text) else {
        return ServerMessage::Other;
    };
    match raw.kind.as_str() {
        "SpeechStarted" => ServerMessage::SpeechStarted,
        "Results" => {
            let Ok(results) = serde_json::from_str::<RawResults>(text) else {
                return ServerMessage::Other;
            };
            ServerMessage::Results {
                transcript: results
                    .channel
                    .and_then(|channel| channel.alternatives.into_iter().next())
                    .map(|alternative| alternative.transcript.trim().to_string())
                    .unwrap_or_default(),
                is_final: results.is_final,
                speech_final: results.speech_final,
            }
        }
        _ => ServerMessage::Other,
    }
}

/// A turn that had no words for 5 seconds was a noise: it ends with no text.
const WORDLESS_FRAMES_TO_END: u32 = 5_000 / FRAME_MS;

/// Turns Deepgram's messages and the frames sent into the recogniser's events.
pub(super) struct DeepgramTurn {
    /// Frames of silence after an early end that end the turn.
    frames_to_end: u32,
    in_turn: bool,
    /// The turn has had words, also ones that are not final yet.
    words_heard: bool,
    /// Frames sent in a turn that has had no words.
    wordless_frames: u32,
    committed: String,
    early_end_reported: bool,
    frames_since_early_end: u32,
}

impl DeepgramTurn {
    pub(super) fn new(early_end_ms: u32, end_ms: u32) -> Self {
        Self {
            frames_to_end: (end_ms.saturating_sub(early_end_ms) / FRAME_MS).max(1),
            in_turn: false,
            words_heard: false,
            wordless_frames: 0,
            committed: String::new(),
            early_end_reported: false,
            frames_since_early_end: 0,
        }
    }

    /// A message of the server.
    pub(super) fn on_message(&mut self, message: &ServerMessage) -> Vec<SttEvent> {
        let mut events = Vec::new();
        match message {
            ServerMessage::SpeechStarted => {
                self.start_turn(&mut events);
                self.resume_turn(&mut events);
            }
            ServerMessage::Results {
                transcript,
                is_final,
                speech_final,
            } => {
                if !transcript.is_empty() {
                    self.words_heard = true;
                    self.start_turn(&mut events);
                    self.resume_turn(&mut events);
                    if *is_final {
                        if !self.committed.is_empty() {
                            self.committed.push(' ');
                        }
                        self.committed.push_str(transcript);
                    } else {
                        let text = format!("{} {transcript}", self.committed);
                        events.push(SttEvent::Interim {
                            text: text.trim().to_string(),
                        });
                    }
                }
                if *speech_final && !self.committed.is_empty() && !self.early_end_reported {
                    self.early_end_reported = true;
                    self.frames_since_early_end = 0;
                    events.push(SttEvent::EarlyEndOfTurn {
                        text: self.committed.clone(),
                    });
                }
            }
            ServerMessage::Other => {}
        }
        events
    }

    /// One frame of audio was sent.
    pub(super) fn on_frame_sent(&mut self) -> Vec<SttEvent> {
        if self.in_turn && !self.words_heard {
            self.wordless_frames += 1;
            if self.wordless_frames >= WORDLESS_FRAMES_TO_END {
                self.end_turn();
                let text = String::new();
                return vec![SttEvent::EndOfTurn { text }];
            }
        }
        if !self.early_end_reported {
            return Vec::new();
        }
        self.frames_since_early_end += 1;
        if self.frames_since_early_end < self.frames_to_end {
            return Vec::new();
        }
        self.end_turn().into_iter().collect()
    }

    /// The server closed the socket cleanly after the audio ended.
    pub(super) fn on_close(&mut self) -> Vec<SttEvent> {
        self.end_turn().into_iter().collect()
    }

    fn start_turn(&mut self, events: &mut Vec<SttEvent>) {
        if !self.in_turn {
            self.in_turn = true;
            events.push(SttEvent::SpeechStarted);
        }
    }

    /// Speech after an early end: the person went on, and the pause counts
    /// again from the next early end.
    fn resume_turn(&mut self, events: &mut Vec<SttEvent>) {
        if self.early_end_reported {
            self.early_end_reported = false;
            self.frames_since_early_end = 0;
            events.push(SttEvent::TurnResumed);
        }
    }

    /// End the turn when it has text, and get ready for the next.
    fn end_turn(&mut self) -> Option<SttEvent> {
        let text = std::mem::take(&mut self.committed);
        self.in_turn = false;
        self.words_heard = false;
        self.wordless_frames = 0;
        self.early_end_reported = false;
        self.frames_since_early_end = 0;
        (!text.is_empty()).then_some(SttEvent::EndOfTurn { text })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn results(transcript: &str, is_final: bool, speech_final: bool) -> ServerMessage {
        ServerMessage::Results {
            transcript: transcript.to_string(),
            is_final,
            speech_final,
        }
    }

    fn text(text: &str) -> String {
        text.to_string()
    }

    #[test]
    fn a_turn_runs_from_speech_to_the_end_after_enough_frames() {
        let mut turn = DeepgramTurn::new(300, 800);
        assert_eq!(
            turn.on_message(&ServerMessage::SpeechStarted),
            vec![SttEvent::SpeechStarted]
        );
        assert_eq!(
            turn.on_message(&results("hello", false, false)),
            vec![SttEvent::Interim {
                text: text("hello")
            }]
        );
        assert!(
            turn.on_message(&results("hello there", true, false))
                .is_empty()
        );
        assert_eq!(
            turn.on_message(&results("", true, true)),
            vec![SttEvent::EarlyEndOfTurn {
                text: text("hello there")
            }]
        );
        for _ in 0..24 {
            assert!(turn.on_frame_sent().is_empty());
        }
        assert_eq!(
            turn.on_frame_sent(),
            vec![SttEvent::EndOfTurn {
                text: text("hello there")
            }]
        );
        assert!(turn.on_frame_sent().is_empty());
    }

    #[test]
    fn new_words_after_an_early_end_resume_the_turn() {
        let mut turn = DeepgramTurn::new(300, 800);
        turn.on_message(&results("one", true, true));
        assert_eq!(
            turn.on_message(&results("two", false, false)),
            vec![
                SttEvent::TurnResumed,
                SttEvent::Interim {
                    text: text("one two")
                }
            ]
        );
        assert!(turn.on_message(&results("two", true, false)).is_empty());
        assert_eq!(
            turn.on_message(&results("", true, true)),
            vec![SttEvent::EarlyEndOfTurn {
                text: text("one two")
            }]
        );
        assert_eq!(
            turn.on_close(),
            vec![SttEvent::EndOfTurn {
                text: text("one two")
            }]
        );
    }

    #[test]
    fn the_first_words_start_the_turn_without_a_speech_started_message() {
        let mut turn = DeepgramTurn::new(300, 800);
        assert_eq!(
            turn.on_message(&results("hi", false, false)),
            vec![
                SttEvent::SpeechStarted,
                SttEvent::Interim { text: text("hi") }
            ]
        );
    }

    #[test]
    fn results_are_read_from_the_servers_json() {
        let json = r#"{"type":"Results","is_final":true,"speech_final":false,
            "channel":{"alternatives":[{"transcript":" good night "}]}}"#;
        assert_eq!(parse_message(json), results("good night", true, false));
        assert_eq!(
            parse_message(r#"{"type":"SpeechStarted"}"#),
            ServerMessage::SpeechStarted
        );
        assert_eq!(
            parse_message(r#"{"type":"Metadata"}"#),
            ServerMessage::Other
        );
    }

    #[test]
    fn a_real_speech_started_message_is_read() {
        let json = r#"{"type":"SpeechStarted","channel":[0,1],"timestamp":1.24}"#;
        assert_eq!(parse_message(json), ServerMessage::SpeechStarted);
    }

    #[test]
    fn speech_after_an_early_end_resets_the_pause() {
        let mut turn = DeepgramTurn::new(300, 800);
        turn.on_message(&results("one", true, true));
        for _ in 0..20 {
            assert!(turn.on_frame_sent().is_empty());
        }
        assert_eq!(
            turn.on_message(&ServerMessage::SpeechStarted),
            vec![SttEvent::TurnResumed]
        );
        for _ in 0..30 {
            assert!(turn.on_frame_sent().is_empty());
        }
    }

    /// Runs the listening loop on `server` messages, with no audio, and gives
    /// the events.
    fn listen_to(server: Vec<Result<Message, WebSocketError>>) -> Vec<SttEvent> {
        let (sink, _sent) = unbounded::<Message>();
        let (events_tx, events_rx) = unbounded::<SttEvent>();
        let (events_rx, dropped) = watch(events_rx);
        let settings = SttSettings {
            language: "en".to_string(),
            early_end_ms: 300,
            end_ms: 800,
        };
        futures::executor::block_on(async move {
            listen(
                settings,
                boxed(stream::empty()),
                sink,
                stream::iter(server),
                events_tx,
                dropped,
            )
            .await;
            events_rx.collect().await
        })
    }

    fn final_words(words: &str) -> Result<Message, WebSocketError> {
        Ok(Message::text(format!(
            r#"{{"type":"Results","is_final":true,"speech_final":true,
            "channel":{{"alternatives":[{{"transcript":"{words}"}}]}}}}"#
        )))
    }

    #[test]
    fn a_dropped_connection_gives_no_end_of_turn() {
        let events = listen_to(vec![
            final_words("hello there"),
            Err(WebSocketError::AlreadyClosed),
        ]);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, SttEvent::EndOfTurn { .. })),
            "{events:?}"
        );
    }

    fn close(code: CloseCode) -> Result<Message, WebSocketError> {
        use tokio_tungstenite::tungstenite::protocol::CloseFrame;
        Ok(Message::Close(Some(CloseFrame {
            code,
            reason: "".into(),
        })))
    }

    fn has_end_of_turn(events: &[SttEvent]) -> bool {
        events
            .iter()
            .any(|event| matches!(event, SttEvent::EndOfTurn { .. }))
    }

    #[test]
    fn an_error_close_or_a_bare_end_gives_no_end_of_turn() {
        let error_close = listen_to(vec![final_words("hello there"), close(CloseCode::Error)]);
        assert!(!has_end_of_turn(&error_close), "{error_close:?}");
        let bare_end = listen_to(vec![final_words("hello there")]);
        assert!(!has_end_of_turn(&bare_end), "{bare_end:?}");
    }

    #[test]
    fn a_clean_close_after_the_audio_ends_the_turn() {
        let events = listen_to(vec![final_words("hello there"), close(CloseCode::Normal)]);
        assert_eq!(
            events.last(),
            Some(&SttEvent::EndOfTurn {
                text: text("hello there")
            })
        );
    }

    /// Needs a Deepgram key and the test models: see crates/voice/README.md.
    #[tokio::test]
    #[ignore = "calls Deepgram with DEEPGRAM_API_KEY: see crates/voice/README.md"]
    async fn live_deepgram_transcribes_a_recording() {
        use std::time::Duration;

        use crate::audio::{f32_to_i16, i16_to_f32, read_wav, resample, to_frames};

        let Ok(api_key) = std::env::var("DEEPGRAM_API_KEY") else {
            println!("DEEPGRAM_API_KEY is not set: skipped");
            return;
        };
        let wav = crate::test_support::models_dir()
            .join("sherpa-onnx-moonshine-tiny-en-int8/test_wavs/0.wav");
        let recording = read_wav(&wav).expect("read the recording");
        let mut samples = f32_to_i16(&resample(
            &i16_to_f32(&recording.samples),
            recording.sample_rate,
            16_000,
        ));
        samples.extend(std::iter::repeat_n(0i16, 24_000));
        let frames = to_frames(&samples);
        let paced = stream::iter(frames).then(|frame| async move {
            tokio::time::sleep(Duration::from_millis(20)).await;
            frame
        });

        let speech = DeepgramSpeechToText::new(api_key);
        let settings = SttSettings {
            language: "en".to_string(),
            early_end_ms: 300,
            end_ms: 800,
        };
        let mut events = speech
            .transcribe(settings, boxed(paced))
            .await
            .expect("connect");
        let mut heard = Vec::new();
        let collect = async {
            while let Some(event) = events.next().await {
                let done = matches!(event, SttEvent::EndOfTurn { .. });
                heard.push(event);
                if done {
                    break;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(30), collect)
            .await
            .expect("an end of turn within 30 seconds");
        println!("{heard:#?}");
        assert!(heard.contains(&SttEvent::SpeechStarted));
        let Some(SttEvent::EndOfTurn { text }) = heard.last() else {
            panic!("no end of turn");
        };
        let lower = text.to_lowercase();
        assert!(
            lower.contains("nightfall") && lower.contains("lamps"),
            "{text}"
        );
    }
}
