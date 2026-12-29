//! `CartesiaTextToSpeech`: Cartesia's text to speech websocket, with word times.

use futures::SinkExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use futures::stream::StreamExt;
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, SPEECH_SAMPLE_RATE};
use serde::Deserialize;
use tokio_tungstenite::tungstenite::Message;

use super::frames::{ClauseAudio, middle_chunk, silent_chunk};
use super::websocket::{Socket, connect};
use super::{FailureReport, runtime, until_dropped};
use crate::cancel::{OutputDropped, watch};
use crate::tts::timings::timings_from_word_times;

/// The model. Sonic 2 is retired.
pub const MODEL: &str = "sonic-3";

/// The API version sent with the handshake.
pub const API_VERSION: &str = "2025-04-16";

const SPEAK_URL: &str = "wss://api.cartesia.ai/tts/websocket";

/// Text to speech by Cartesia.
pub struct CartesiaTextToSpeech {
    api_key: String,
    on_failure: Option<FailureReport>,
}

impl CartesiaTextToSpeech {
    /// With the API key.
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            on_failure: None,
        }
    }

    /// Tell `report` why the voice stopped, when it stops on the way.
    pub fn reporting(mut self, report: FailureReport) -> Self {
        self.on_failure = Some(report);
        self
    }
}

#[async_trait::async_trait]
impl TextToSpeech for CartesiaTextToSpeech {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let runtime = runtime()?;
        let socket = connect(
            "cartesia",
            SPEAK_URL,
            &[
                ("X-API-Key", self.api_key.clone()),
                ("Cartesia-Version", API_VERSION.to_string()),
            ],
        )
        .await?;
        let (chunks_tx, chunks_rx) = unbounded::<SpeechChunk>();
        let (chunks_rx, dropped) = watch(chunks_rx);
        let on_failure = self.on_failure.clone();
        runtime.spawn(async move {
            let spoken = speak_clauses(voice, clauses, socket, chunks_tx, dropped).await;
            if let (Err(error), Some(report)) = (spoken, on_failure) {
                report(error);
            }
        });
        Ok(boxed(chunks_rx))
    }
}

/// Speak the clauses one after the other, until they end, the socket fails or
/// nobody listens any more. An error is a failure on the way.
async fn speak_clauses(
    voice: Voice,
    mut clauses: Stream<'static, Clause>,
    mut socket: Socket,
    chunks: UnboundedSender<SpeechChunk>,
    mut dropped: OutputDropped,
) -> Result<(), PortError> {
    let broke_off = || PortError::unavailable("cartesia: the connection broke off");
    while let Some(clause) = dropped.next_of(&mut clauses).await {
        if clause.text.trim().is_empty() {
            if chunks.unbounded_send(silent_chunk(&clause)).is_err() {
                return Ok(());
            }
            continue;
        }
        let request = speak_request(&voice, &clause);
        match until_dropped(&mut dropped, socket.send(Message::text(request))).await {
            Some(Ok(())) => {}
            Some(Err(_)) => return Err(broke_off()),
            None => return Ok(()),
        }
        let mut spoken = SpokenClause::default();
        loop {
            let message = match until_dropped(&mut dropped, socket.next()).await {
                Some(Some(Ok(message))) => message,
                Some(_) => return Err(broke_off()),
                None => return Ok(()),
            };
            let Message::Text(text) = message else {
                if matches!(message, Message::Close(_)) {
                    return Err(broke_off());
                }
                continue;
            };
            match spoken.absorb(text.as_str()) {
                Absorbed::Frames(frames) => {
                    if !frames.is_empty()
                        && chunks
                            .unbounded_send(middle_chunk(&clause, frames))
                            .is_err()
                    {
                        return Ok(());
                    }
                }
                Absorbed::Done => break,
                Absorbed::Failed => {
                    return Err(PortError::other("cartesia: the voice gave an error"));
                }
            }
        }
        if chunks.unbounded_send(spoken.finish(&clause)).is_err() {
            return Ok(());
        }
    }
    let _ = until_dropped(&mut dropped, socket.close(None)).await;
    Ok(())
}

/// The request that asks for one clause to be spoken.
fn speak_request(voice: &Voice, clause: &Clause) -> String {
    serde_json::json!({
        "model_id": MODEL,
        "transcript": clause.text,
        "voice": { "mode": "id", "id": voice.id },
        "language": voice.language,
        "context_id": format!("clause-{}", clause.id),
        "output_format": { "container": "raw", "encoding": "pcm_s16le", "sample_rate": SPEECH_SAMPLE_RATE },
        "add_timestamps": true,
        "continue": false,
    })
    .to_string()
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServerMessage {
    Chunk {
        #[serde(rename = "data")]
        audio_base64: String,
    },
    Timestamps {
        word_timestamps: WordTimestamps,
    },
    Done,
    Error,
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct WordTimestamps {
    words: Vec<String>,
    start: Vec<f32>,
}

/// What a message of the server comes to.
#[derive(Debug, PartialEq)]
enum Absorbed {
    /// Frames that are now complete, maybe none.
    Frames(Vec<AudioFrame>),
    /// The clause is spoken.
    Done,
    /// The server gave an error or sent something unreadable.
    Failed,
}

/// The sound and word times of the clause being spoken.
#[derive(Default)]
struct SpokenClause {
    audio: ClauseAudio,
    words: Vec<String>,
    word_starts_seconds: Vec<f32>,
}

impl SpokenClause {
    fn absorb(&mut self, text: &str) -> Absorbed {
        let Ok(message) = serde_json::from_str::<ServerMessage>(text) else {
            return Absorbed::Failed;
        };
        match message {
            ServerMessage::Chunk { audio_base64 } => self
                .audio
                .push_base64(&audio_base64)
                .map_or(Absorbed::Failed, Absorbed::Frames),
            ServerMessage::Timestamps { word_timestamps } => {
                self.words.extend(word_timestamps.words);
                self.word_starts_seconds.extend(word_timestamps.start);
                Absorbed::Frames(Vec::new())
            }
            ServerMessage::Done => Absorbed::Done,
            ServerMessage::Error => Absorbed::Failed,
            ServerMessage::Other => Absorbed::Frames(Vec::new()),
        }
    }

    /// The last chunk. The word times are used only when they cover every word
    /// of the clause, each found in its text; otherwise they are estimated.
    fn finish(self, clause: &Clause) -> SpeechChunk {
        let timings = timings_from_word_times(&clause.text, &self.words, &self.word_starts_seconds);
        let complete = self.words.len() == self.word_starts_seconds.len()
            && timings.words.len() == self.words.len()
            && timings.words.len() == clause.text.split_whitespace().count();
        self.audio.finish(clause, complete.then_some(timings))
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use heem_core::ports::text_to_speech::TimingSource;
    use heem_protocol::audio::SPEECH_FRAME_SAMPLES;

    use super::*;

    #[test]
    fn messages_give_frames_and_word_times() {
        let clause = Clause {
            id: 1,
            text: "Hello there".to_string(),
            ..Clause::default()
        };
        let bytes: Vec<u8> = (0..SPEECH_FRAME_SAMPLES as i16 + 100)
            .flat_map(i16::to_le_bytes)
            .collect();
        let chunk = format!(r#"{{"type":"chunk","data":"{}"}}"#, STANDARD.encode(bytes));
        let timestamps = r#"{"type":"timestamps","word_timestamps":
            {"words":["Hello","there"],"start":[0.1,0.45],"end":[0.4,0.8]}}"#;

        let mut spoken = SpokenClause::default();
        let Absorbed::Frames(frames) = spoken.absorb(&chunk) else {
            panic!("chunk not read");
        };
        assert_eq!(frames.len(), 1);
        assert_eq!(spoken.absorb(timestamps), Absorbed::Frames(Vec::new()));
        assert_eq!(spoken.absorb(r#"{"type":"done"}"#), Absorbed::Done);

        let last = spoken.finish(&clause);
        assert!(last.last);
        assert_eq!(last.frames.len(), 1);
        let timings = last.timings.expect("timings");
        assert_eq!(timings.source, TimingSource::Voice);
        let starts: Vec<u32> = timings.words.iter().map(|word| word.start_ms).collect();
        assert_eq!(starts, vec![100, 450]);
        assert_eq!(timings.words[1].text_start, 6);
    }

    #[test]
    fn times_for_only_the_first_words_are_estimated() {
        let clause = Clause {
            id: 1,
            text: "Hello there friend".to_string(),
            ..Clause::default()
        };
        let mut spoken = SpokenClause::default();
        spoken.absorb(
            r#"{"type":"timestamps","word_timestamps":
            {"words":["Hello","there"],"start":[0.1,0.45],"end":[0.4,0.8]}}"#,
        );
        let timings = spoken.finish(&clause).timings.expect("timings");
        assert_eq!(timings.source, TimingSource::Estimate);
    }

    #[test]
    fn an_error_message_fails_the_clause() {
        let mut spoken = SpokenClause::default();
        assert_eq!(
            spoken.absorb(r#"{"type":"error","error":"no"}"#),
            Absorbed::Failed
        );
    }

    #[test]
    fn the_request_names_the_model_voice_and_context() {
        let voice = Voice {
            id: "abc".to_string(),
            language: "en".to_string(),
            ..Voice::default()
        };
        let clause = Clause {
            id: 7,
            text: "Hi".to_string(),
            ..Clause::default()
        };
        let request: serde_json::Value =
            serde_json::from_str(&speak_request(&voice, &clause)).expect("json");
        assert_eq!(request["model_id"], "sonic-3");
        assert_eq!(request["context_id"], "clause-7");
        assert_eq!(request["voice"]["id"], "abc");
    }

    /// Needs a Cartesia key: see crates/voice/README.md.
    #[tokio::test]
    #[ignore = "calls Cartesia with CARTESIA_API_KEY: see crates/voice/README.md"]
    async fn live_cartesia_speaks_a_clause() {
        use std::time::Duration;

        let Ok(api_key) = std::env::var("CARTESIA_API_KEY") else {
            println!("CARTESIA_API_KEY is not set: skipped");
            return;
        };
        let speech = CartesiaTextToSpeech::new(api_key);
        let voice = Voice {
            id: LIVE_TEST_VOICE.to_string(),
            language: "en".to_string(),
            ..Voice::default()
        };
        let clauses = futures::stream::iter([Clause {
            id: 1,
            text: "Hello, this is a short test of the cloud voice.".to_string(),
            ..Clause::default()
        }]);
        let mut chunks = speech.speak(voice, boxed(clauses)).await.expect("connect");
        let mut all = Vec::new();
        let collect = async {
            while let Some(chunk) = chunks.next().await {
                all.push(chunk);
            }
        };
        tokio::time::timeout(Duration::from_secs(30), collect)
            .await
            .expect("speech within 30 seconds");
        let frames: usize = all.iter().map(|chunk| chunk.frames.len()).sum();
        assert!(frames > 0);
        assert_eq!(all.iter().filter(|chunk| chunk.last).count(), 1);
        let timings = all
            .last()
            .and_then(|chunk| chunk.timings.clone())
            .expect("timings");
        println!("audio: {} ms", frames * 20);
        println!("word starts: {:?}", timings.words);
        assert_eq!(timings.source, TimingSource::Voice);
        assert!(timings.words.len() >= 8);
        assert!(
            timings
                .words
                .windows(2)
                .all(|pair| pair[0].start_ms < pair[1].start_ms)
        );
    }

    /// A stock English voice of Cartesia: "Daniel - Modern Assistant".
    const LIVE_TEST_VOICE: &str = "47c38ca4-5f35-497b-b1a3-415245fb35e1";
}
