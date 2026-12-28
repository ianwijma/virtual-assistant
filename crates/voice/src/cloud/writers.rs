//! Writing down a request in the cloud: [`ElevenLabsWriter`] and [`DeepgramWriter`].

use std::future::Future;
use std::pin::pin;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures::future::{Either, select};
use futures::stream::{self, StreamExt};
use futures::{FutureExt, Sink, SinkExt};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, SAMPLE_RATE};
use serde::Deserialize;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::{Error as WebSocketError, Message};

use super::deepgram::{DEFAULT_MODEL as DEEPGRAM_MODEL, ServerMessage, parse_message};
use super::websocket::connect;
use super::{runtime, status_error};
use crate::stream::{RequestSound, RequestWriter, WrittenRequest};

/// The model of ElevenLabs that writes while a person speaks.
const ELEVENLABS_MODEL: &str = "scribe_v3_live";

/// How many frames go in one message to ElevenLabs: 100 ms.
const FRAMES_IN_MESSAGE: usize = 5;

/// Work that is stopped when nobody waits for it any more.
struct StopsWhenDropped(JoinHandle<Result<String, PortError>>);

impl Drop for StopsWhenDropped {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Start the work now, whether or not the result is waited for.
fn started(
    work: impl Future<Output = Result<String, PortError>> + Send + 'static,
) -> WrittenRequest {
    let runtime = match runtime() {
        Ok(runtime) => runtime,
        Err(error) => return futures::future::ready(Err(error)).boxed(),
    };
    let mut task = StopsWhenDropped(runtime.spawn(work));
    async move {
        (&mut task.0)
            .await
            .unwrap_or_else(|_| Err(PortError::other("the transcription stopped")))
    }
    .boxed()
}

fn bytes_of(frames: &[AudioFrame]) -> Vec<u8> {
    frames
        .iter()
        .flat_map(|frame| &frame.samples)
        .flat_map(|sample| sample.to_le_bytes())
        .collect()
}

/// Writes down requests with ElevenLabs' Scribe v3 Live.
pub struct ElevenLabsWriter {
    api_key: String,
    word_hints: Vec<String>,
}

impl ElevenLabsWriter {
    /// With the API key, and names that are written well when they are said.
    pub fn new(api_key: String, word_hints: Vec<String>) -> Self {
        Self {
            api_key,
            word_hints,
        }
    }
}

impl RequestWriter for ElevenLabsWriter {
    fn write_down(&self, language: String, sound: RequestSound) -> WrittenRequest {
        let mut query = vec![
            ("model_id", ELEVENLABS_MODEL.to_string()),
            ("audio_format", format!("pcm_{SAMPLE_RATE}")),
            ("language_code", language),
            ("commit_strategy", "manual".to_string()),
        ];
        query.extend(
            self.word_hints
                .iter()
                .map(|hint| ("keyterms", hint.clone())),
        );
        let api_key = self.api_key.clone();
        started(async move {
            let url = reqwest::Url::parse_with_params(
                "wss://api.elevenlabs.io/v1/speech-to-text/realtime",
                query,
            )
            .map_err(|_| PortError::other("elevenlabs: bad address"))?;
            let socket = connect("elevenlabs", url.as_str(), &[("xi-api-key", api_key)]).await?;
            let (sink, messages) = socket.split();
            let frames = match sound {
                RequestSound::Whole(frames) => boxed(stream::iter(frames)),
                RequestSound::Live(frames) => frames,
            };
            conversation(send_to_elevenlabs(sink, frames), committed_text(messages)).await
        })
    }
}

/// How long the reason is waited for when the sound cannot be sent any more.
const REASON_WAIT: Duration = Duration::from_secs(1);

/// Send the sound and read the text beside it. When the company stops, its own reason comes
/// before the broken connection it leaves.
async fn conversation(
    send: impl Future<Output = Result<(), PortError>>,
    read: impl Future<Output = Result<String, PortError>>,
) -> Result<String, PortError> {
    let (send, read) = (pin!(send), pin!(read));
    match select(read, send).await {
        Either::Left((Ok(text), send)) => match send.now_or_never() {
            Some(Ok(())) => Ok(text),
            _ => Err(PortError::unavailable(
                "the company stopped before the end of the sound",
            )),
        },
        Either::Left((Err(reason), _)) => Err(reason),
        Either::Right((Ok(()), read)) => read.await,
        Either::Right((Err(broken), read)) => match tokio::time::timeout(REASON_WAIT, read).await {
            Ok(Err(reason)) => Err(reason),
            _ => Err(broken),
        },
    }
}

/// Send the sound, and ask for the final text at its end.
async fn send_to_elevenlabs(
    mut sink: impl Sink<Message> + Unpin,
    frames: Stream<'static, AudioFrame>,
) -> Result<(), PortError> {
    let message = |frames: &[AudioFrame], commit: bool| {
        Message::text(
            serde_json::json!({
                "message_type": "input_audio_chunk",
                "audio_base_64": STANDARD.encode(bytes_of(frames)),
                "sample_rate": SAMPLE_RATE,
                "commit": commit,
            })
            .to_string(),
        )
    };
    let broken = |_| PortError::unavailable("elevenlabs: the connection broke off");
    let mut pieces = frames.chunks(FRAMES_IN_MESSAGE);
    while let Some(piece) = pieces.next().await {
        sink.send(message(&piece, false)).await.map_err(broken)?;
    }
    sink.send(message(&[], true)).await.map_err(broken)
}

#[derive(Deserialize)]
struct ElevenLabsMessage {
    message_type: String,
    #[serde(default)]
    text: String,
    /// Only the messages that report a failure have it.
    error: Option<serde_json::Value>,
}

/// Read until the final text.
async fn committed_text(
    mut messages: impl futures::Stream<Item = Result<Message, WebSocketError>> + Unpin,
) -> Result<String, PortError> {
    while let Some(Ok(message)) = messages.next().await {
        let Message::Text(text) = message else {
            continue;
        };
        let Ok(message) = serde_json::from_str::<ElevenLabsMessage>(text.as_str()) else {
            continue;
        };
        if message.error.is_some() {
            let reason = format!("elevenlabs: {}", message.message_type);
            return Err(match message.message_type.as_str() {
                "auth_error" | "unaccepted_terms" => PortError::refused(reason),
                _ => PortError::unavailable(reason),
            });
        }
        if message.message_type == "committed_transcript" {
            return Ok(message.text.trim().to_string());
        }
    }
    Err(PortError::unavailable(
        "elevenlabs: the connection ended without a text",
    ))
}

/// Writes down requests with Deepgram's Nova-3.
pub struct DeepgramWriter {
    api_key: String,
    client: reqwest::Client,
}

impl DeepgramWriter {
    /// With the API key.
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
        }
    }
}

impl RequestWriter for DeepgramWriter {
    fn write_down(&self, language: String, sound: RequestSound) -> WrittenRequest {
        match sound {
            // The live line reads no faster than a person speaks, so what was already said
            // goes as a recording.
            RequestSound::Whole(frames) => {
                let address = reqwest::Url::parse_with_params(
                    "https://api.deepgram.com/v1/listen",
                    [
                        ("model", DEEPGRAM_MODEL),
                        ("language", &language),
                        ("encoding", "linear16"),
                        ("sample_rate", &SAMPLE_RATE.to_string()),
                        ("smart_format", "true"),
                    ],
                );
                let Ok(address) = address else {
                    let error = PortError::other("deepgram: bad address");
                    return futures::future::ready(Err(error)).boxed();
                };
                let request = self
                    .client
                    .post(address)
                    .header("Authorization", format!("Token {}", self.api_key))
                    .header("Content-Type", "audio/raw")
                    .body(bytes_of(&frames));
                started(recording_text(request))
            }
            RequestSound::Live(frames) => {
                started(live_text(self.api_key.clone(), language, frames))
            }
        }
    }
}

#[derive(Deserialize)]
struct RecordingAnswer {
    results: RecordingResults,
}

#[derive(Deserialize)]
struct RecordingResults {
    channels: Vec<RecordingChannel>,
}

#[derive(Deserialize)]
struct RecordingChannel {
    alternatives: Vec<RecordingAlternative>,
}

#[derive(Deserialize)]
struct RecordingAlternative {
    transcript: String,
}

async fn recording_text(request: reqwest::RequestBuilder) -> Result<String, PortError> {
    let unavailable = |error: reqwest::Error| {
        PortError::unavailable(format!("deepgram: {}", error.without_url()))
    };
    let response = request.send().await.map_err(unavailable)?;
    if !response.status().is_success() {
        return Err(status_error("deepgram", response.status().as_u16()));
    }
    let answer: RecordingAnswer = response.json().await.map_err(unavailable)?;
    let text = answer
        .results
        .channels
        .into_iter()
        .flat_map(|channel| channel.alternatives.into_iter().take(1))
        .map(|alternative| alternative.transcript.trim().to_string())
        .collect::<Vec<_>>()
        .join(" ");
    Ok(text)
}

async fn live_text(
    api_key: String,
    language: String,
    frames: Stream<'static, AudioFrame>,
) -> Result<String, PortError> {
    let url = reqwest::Url::parse_with_params(
        "wss://api.deepgram.com/v1/listen",
        [
            ("model", DEEPGRAM_MODEL),
            ("language", &language),
            ("encoding", "linear16"),
            ("sample_rate", &SAMPLE_RATE.to_string()),
            ("channels", "1"),
            ("smart_format", "true"),
        ],
    )
    .map_err(|_| PortError::other("deepgram: bad address"))?;
    let authorization = format!("Token {api_key}");
    let headers = [("Authorization", authorization)];
    let socket = connect("deepgram", url.as_str(), &headers).await?;
    let (sink, messages) = socket.split();
    conversation(send_to_deepgram(sink, frames), closing_text(messages)).await
}

/// Send the sound, and say that it is over at its end.
async fn send_to_deepgram(
    mut sink: impl Sink<Message> + Unpin,
    mut frames: Stream<'static, AudioFrame>,
) -> Result<(), PortError> {
    let broken = |_| PortError::unavailable("deepgram: the connection broke off");
    while let Some(frame) = frames.next().await {
        let message = Message::binary(bytes_of(&[frame]));
        sink.send(message).await.map_err(broken)?;
    }
    let close = Message::text(r#"{"type":"CloseStream"}"#);
    sink.send(close).await.map_err(broken)
}

/// Read until Deepgram closes the line. After a clean close no text means that nothing was
/// said. A line that breaks off is a failure, also when some of the text came.
async fn closing_text(
    mut messages: impl futures::Stream<Item = Result<Message, WebSocketError>> + Unpin,
) -> Result<String, PortError> {
    let mut texts: Vec<String> = Vec::new();
    while let Some(Ok(message)) = messages.next().await {
        match message {
            Message::Text(text) => {
                if let ServerMessage::Results {
                    transcript,
                    is_final: true,
                    ..
                } = parse_message(text.as_str())
                    && !transcript.is_empty()
                {
                    texts.push(transcript);
                }
            }
            Message::Close(Some(frame)) if frame.code == CloseCode::Normal => {
                return Ok(texts.join(" "));
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
    Err(PortError::unavailable("deepgram: the line broke off"))
}

#[cfg(test)]
mod tests {
    use heem_core::ports::PortErrorKind;

    use super::*;

    fn read(messages: &[serde_json::Value]) -> Result<String, PortError> {
        let messages: Vec<_> = messages
            .iter()
            .map(|message| Ok(Message::text(message.to_string())))
            .collect();
        futures::executor::block_on(committed_text(stream::iter(messages)))
    }

    #[test]
    fn the_final_text_is_read_and_a_failure_says_what_kind_it_is() {
        let started = serde_json::json!({ "message_type": "session_started", "session_id": "1" });
        let partial = serde_json::json!({ "message_type": "partial_transcript", "text": "What" });
        let done = serde_json::json!({
            "message_type": "committed_transcript", "text": " What time is it? ",
        });
        let text = read(&[started.clone(), partial.clone(), done]);
        assert_eq!(text.unwrap(), "What time is it?");

        let refused = serde_json::json!({ "message_type": "auth_error", "error": "secret words" });
        let error = read(&[started, refused]).unwrap_err();
        assert_eq!(error.kind, PortErrorKind::Refused);
        assert_eq!(error.message, "elevenlabs: auth_error");
        // The words so far are not the text.
        assert!(read(&[partial]).is_err());
    }

    #[test]
    fn a_line_that_breaks_off_is_no_silence() {
        let results = |words: &str| {
            Ok(Message::text(format!(
                r#"{{"type":"Results","is_final":true,"channel":{{"alternatives":[{{"transcript":"{words}"}}]}}}}"#
            )))
        };
        let close = |code| {
            use tokio_tungstenite::tungstenite::protocol::CloseFrame;
            let reason = "".into();
            Ok(Message::Close(Some(CloseFrame { code, reason })))
        };
        let read = |messages: Vec<Result<Message, WebSocketError>>| {
            futures::executor::block_on(closing_text(stream::iter(messages)))
        };
        let whole = read(vec![
            results("Turn on"),
            results(""),
            results("the lights."),
            close(CloseCode::Normal),
        ]);
        assert_eq!(whole.unwrap(), "Turn on the lights.");
        // Nothing was said.
        assert_eq!(read(vec![close(CloseCode::Normal)]).unwrap(), "");
        for broken in [
            vec![results("Turn on"), Err(WebSocketError::AlreadyClosed)],
            vec![results("Turn on"), close(CloseCode::Error)],
        ] {
            assert_eq!(read(broken).unwrap_err().kind, PortErrorKind::Unavailable);
        }
    }

    #[tokio::test]
    async fn the_companys_reason_comes_before_the_broken_connection() {
        let broken = || async { Err(PortError::unavailable("broken")) };
        let refused = async {
            tokio::task::yield_now().await;
            Err(PortError::refused("auth_error"))
        };
        let error = conversation(broken(), refused).await.unwrap_err();
        assert_eq!(error.kind, PortErrorKind::Refused);
        // While sound still goes out.
        let refused = async { Err(PortError::refused("auth_error")) };
        let error = conversation(std::future::pending(), refused).await;
        assert_eq!(error.unwrap_err().kind, PortErrorKind::Refused);
        // A text before the end of the sound is not the whole text.
        let early = async { Ok("Turn".to_string()) };
        assert!(conversation(std::future::pending(), early).await.is_err());
    }

    #[test]
    fn the_sound_goes_in_pieces_and_its_end_asks_for_the_text() {
        let (sink, sent) = futures::channel::mpsc::unbounded::<Message>();
        let frames = vec![AudioFrame::silence(); FRAMES_IN_MESSAGE + 1];
        futures::executor::block_on(send_to_elevenlabs(sink, boxed(stream::iter(frames)))).unwrap();
        let sent: Vec<serde_json::Value> =
            futures::executor::block_on(sent.collect::<Vec<Message>>())
                .iter()
                .map(|message| serde_json::from_str(message.to_text().unwrap()).unwrap())
                .collect();
        let bytes: Vec<usize> = sent
            .iter()
            .map(|one| {
                STANDARD
                    .decode(one["audio_base_64"].as_str().unwrap())
                    .unwrap()
                    .len()
            })
            .collect();
        assert_eq!(bytes, [FRAMES_IN_MESSAGE * 640, 640, 0]);
        let commits: Vec<bool> = sent.iter().map(|one| one["commit"] == true).collect();
        assert_eq!(commits, [false, false, true]);
    }

    /// Needs the keys and the test models: see crates/voice/README.md.
    #[tokio::test]
    #[ignore = "calls ElevenLabs and Deepgram with their keys: see crates/voice/README.md"]
    async fn live_a_request_is_written_down_whole_and_while_it_is_said() {
        use std::time::{Duration, Instant};

        use crate::audio::{read_wav, to_frames};

        let wav = crate::test_support::models_dir()
            .join("sherpa-onnx-moonshine-tiny-en-int8/test_wavs/0.wav");
        let recording = read_wav(&wav).expect("read the recording");
        assert_eq!(recording.sample_rate, SAMPLE_RATE);
        let frames = to_frames(&recording.samples[..3 * SAMPLE_RATE as usize]);
        let length = Duration::from_millis(20) * frames.len() as u32;

        let mut writers: Vec<(&str, Box<dyn RequestWriter>)> = Vec::new();
        if let Ok(key) = std::env::var("ELEVENLABS_API_KEY") {
            let hints = vec!["Heem".to_string()];
            writers.push(("elevenlabs", Box::new(ElevenLabsWriter::new(key, hints))));
        }
        if let Ok(key) = std::env::var("DEEPGRAM_API_KEY") {
            writers.push(("deepgram", Box::new(DeepgramWriter::new(key))));
        }
        for (name, writer) in writers {
            for is_live in [false, true] {
                let began = Instant::now();
                let sound = if is_live {
                    let paced = stream::iter(frames.clone()).then(|frame| async {
                        tokio::time::sleep(Duration::from_millis(19)).await;
                        frame
                    });
                    RequestSound::Live(boxed(paced))
                } else {
                    RequestSound::Whole(frames.clone())
                };
                let text = tokio::time::timeout(
                    Duration::from_secs(20),
                    writer.write_down("en".to_string(), sound),
                )
                .await
                .expect("a text within 20 seconds")
                .expect("a text");
                let spoken = if is_live { length } else { Duration::ZERO };
                let wait = began.elapsed().saturating_sub(spoken);
                println!("{name}, live {is_live}: {wait:?} {text}");
                assert!(text.to_lowercase().contains("nightfall"), "{text}");
            }
        }
    }
}
