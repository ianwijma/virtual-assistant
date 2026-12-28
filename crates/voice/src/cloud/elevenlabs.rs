//! `ElevenLabsTextToSpeech`: ElevenLabs' streaming endpoint with timestamps.

use futures::channel::mpsc::{UnboundedSender, unbounded};
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, SPEECH_SAMPLE_RATE};
use serde::Deserialize;

use super::frames::{ClauseAudio, middle_chunk, silent_chunk};
use super::{FailureReport, runtime, status_error, until_dropped};
use crate::cancel::{OutputDropped, watch};
use crate::tts::timings::timings_from_character_times;

/// The model used when none is chosen.
pub const DEFAULT_MODEL: &str = "eleven_flash_v2_5";

const BASE_URL: &str = "https://api.elevenlabs.io";

/// Text to speech by ElevenLabs.
pub struct ElevenLabsTextToSpeech {
    api_key: String,
    model: String,
    client: reqwest::Client,
    on_failure: Option<FailureReport>,
}

impl ElevenLabsTextToSpeech {
    /// Tell `report` why the voice stopped, when it stops on the way.
    pub fn reporting(mut self, report: FailureReport) -> Self {
        self.on_failure = Some(report);
        self
    }

    /// Report a failure. Gives `false`: the stream must end.
    fn failed(&self, error: PortError) -> bool {
        if let Some(report) = &self.on_failure {
            report(error);
        }
        false
    }

    fn unreadable(&self) -> bool {
        self.failed(PortError::other("elevenlabs: the sound cannot be read"))
    }

    /// With the default model.
    pub fn new(api_key: String) -> Self {
        Self::with_model(api_key, DEFAULT_MODEL.to_string())
    }

    /// With a chosen model.
    pub fn with_model(api_key: String, model: String) -> Self {
        Self {
            api_key,
            model,
            client: reqwest::Client::new(),
            on_failure: None,
        }
    }

    /// The request for one clause.
    fn request(&self, voice: &Voice, clause: &Clause) -> reqwest::RequestBuilder {
        let mut body = serde_json::json!({ "text": clause.text, "model_id": self.model });
        if !voice.language.is_empty() && self.model.contains("v2_5") {
            body["language_code"] = serde_json::json!(voice.language);
        }
        self.client
            .post(format!(
                "{BASE_URL}/v1/text-to-speech/{}/stream/with-timestamps?output_format=pcm_{SPEECH_SAMPLE_RATE}",
                voice.id
            ))
            .header("xi-api-key", &self.api_key)
            .json(&body)
    }
}

#[async_trait::async_trait]
impl TextToSpeech for ElevenLabsTextToSpeech {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let runtime = runtime()?;
        let (chunks_tx, chunks_rx) = unbounded::<SpeechChunk>();
        let (chunks_rx, mut dropped) = watch(chunks_rx);
        let mut clauses = clauses;
        // Nothing is sent before the first clause arrives, so a refused key
        // ends the output stream instead of being an `Err` here: the caller may
        // only send the first clause after this call returns.
        let this = Self {
            api_key: self.api_key.clone(),
            model: self.model.clone(),
            client: self.client.clone(),
            on_failure: self.on_failure.clone(),
        };
        runtime.spawn(async move {
            while let Some(clause) = dropped.next_of(&mut clauses).await {
                if !this
                    .speak_clause(&voice, &clause, &chunks_tx, &mut dropped)
                    .await
                {
                    return;
                }
            }
        });
        Ok(boxed(chunks_rx))
    }
}

impl ElevenLabsTextToSpeech {
    async fn send_request(
        &self,
        voice: &Voice,
        clause: &Clause,
    ) -> Result<reqwest::Response, PortError> {
        let response = self.request(voice, clause).send().await.map_err(|error| {
            PortError::unavailable(format!("elevenlabs: {}", error.without_url()))
        })?;
        if response.status().is_success() {
            Ok(response)
        } else {
            Err(status_error("elevenlabs", response.status().as_u16()))
        }
    }

    /// Speak one clause. `false` when the stream must end: a failure or nobody
    /// listening.
    async fn speak_clause(
        &self,
        voice: &Voice,
        clause: &Clause,
        chunks: &UnboundedSender<SpeechChunk>,
        dropped: &mut OutputDropped,
    ) -> bool {
        if clause.text.trim().is_empty() {
            return chunks.unbounded_send(silent_chunk(clause)).is_ok();
        }
        let response = match until_dropped(dropped, self.send_request(voice, clause)).await {
            Some(Ok(response)) => response,
            Some(Err(error)) => return self.failed(error),
            None => return false,
        };
        let mut body = Box::pin(response.bytes_stream());
        let mut lines = LineBuffer::default();
        let mut spoken = SpokenClause::default();
        while let Some(next) = dropped.next_of(&mut body).await {
            let Ok(bytes) = next else {
                return self.failed(PortError::unavailable("elevenlabs: the sound broke off"));
            };
            for line in lines.push(&bytes) {
                let Some(frames) = spoken.absorb(&line) else {
                    return self.unreadable();
                };
                if !frames.is_empty()
                    && chunks.unbounded_send(middle_chunk(clause, frames)).is_err()
                {
                    return false;
                }
            }
        }
        if chunks.is_closed() {
            return false;
        }
        if let Some(line) = lines.rest() {
            let Some(frames) = spoken.absorb(&line) else {
                return self.unreadable();
            };
            if !frames.is_empty() && chunks.unbounded_send(middle_chunk(clause, frames)).is_err() {
                return false;
            }
        }
        chunks.unbounded_send(spoken.finish(clause)).is_ok()
    }
}

/// Splits bytes into lines, keeping a partial line for the next push.
#[derive(Default)]
struct LineBuffer {
    partial: Vec<u8>,
}

impl LineBuffer {
    /// The complete, non-empty lines now available.
    fn push(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        self.partial.extend_from_slice(bytes);
        let mut lines = Vec::new();
        while let Some(end) = self.partial.iter().position(|&byte| byte == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=end).collect();
            let line = line.trim_ascii();
            if !line.is_empty() {
                lines.push(line.to_vec());
            }
        }
        lines
    }

    /// The last line, when the body did not end with a newline.
    fn rest(&mut self) -> Option<Vec<u8>> {
        let line = std::mem::take(&mut self.partial);
        let line = line.trim_ascii();
        (!line.is_empty()).then(|| line.to_vec())
    }
}

#[derive(Deserialize)]
struct ResponseLine {
    audio_base64: Option<String>,
    alignment: Option<Alignment>,
}

#[derive(Deserialize)]
struct Alignment {
    characters: Vec<String>,
    character_start_times_seconds: Vec<f64>,
}

/// The sound and character times of the clause being spoken.
#[derive(Default)]
struct SpokenClause {
    audio: ClauseAudio,
    characters: Vec<String>,
    character_start_times_ms: Vec<u32>,
}

impl SpokenClause {
    /// Read one line of the response. Gives the frames that are now complete,
    /// or `None` when the line is not readable.
    fn absorb(&mut self, line: &[u8]) -> Option<Vec<AudioFrame>> {
        let line: ResponseLine = serde_json::from_slice(line).ok()?;
        if let Some(alignment) = line.alignment {
            self.characters.extend(alignment.characters);
            self.character_start_times_ms.extend(
                alignment
                    .character_start_times_seconds
                    .iter()
                    .map(|seconds| (seconds * 1000.0).round().max(0.0) as u32),
            );
        }
        match line.audio_base64 {
            Some(encoded) => self.audio.push_base64(&encoded),
            None => Some(Vec::new()),
        }
    }

    /// The last chunk. The character times are used only when they cover the
    /// whole clause text, one time for each character; when a piece of the
    /// alignment is missing, the times are estimated instead.
    fn finish(self, clause: &Clause) -> SpeechChunk {
        let complete = self.characters.len() == self.character_start_times_ms.len()
            && self.characters.concat() == clause.text;
        let timings = complete.then(|| {
            timings_from_character_times(&self.characters, &self.character_start_times_ms)
        });
        self.audio.finish(clause, timings)
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use futures::StreamExt;
    use heem_core::ports::text_to_speech::TimingSource;
    use heem_protocol::audio::SPEECH_FRAME_SAMPLES;

    use super::*;

    #[test]
    fn a_missing_piece_of_the_alignment_gives_estimated_times() {
        let clause = Clause {
            id: 2,
            text: "Hi you".to_string(),
        };
        let mut spoken = SpokenClause::default();
        let only_the_end = serde_json::json!({
            "alignment": {
                "characters": ["y", "o", "u"],
                "character_start_times_seconds": [0.3, 0.4, 0.5],
            },
        });
        spoken.absorb(only_the_end.to_string().as_bytes());
        let timings = spoken.finish(&clause).timings.expect("timings");
        assert_eq!(timings.source, TimingSource::Estimate);
    }

    #[test]
    fn two_lines_give_frames_and_word_times() {
        let clause = Clause {
            id: 2,
            text: "Hi you".to_string(),
        };
        let bytes: Vec<u8> = (0..SPEECH_FRAME_SAMPLES as i16 * 2 + 50)
            .flat_map(i16::to_le_bytes)
            .collect();
        let (first_half, second_half) = bytes.split_at(SPEECH_FRAME_SAMPLES * 2 + 1);
        let first = serde_json::json!({
            "audio_base64": STANDARD.encode(first_half),
            "alignment": {
                "characters": ["H", "i", " "],
                "character_start_times_seconds": [0.0, 0.1, 0.2],
                "character_end_times_seconds": [0.1, 0.2, 0.3],
            },
        });
        let second = serde_json::json!({
            "audio_base64": STANDARD.encode(second_half),
            "alignment": {
                "characters": ["y", "o", "u"],
                "character_start_times_seconds": [0.3, 0.4, 0.5],
                "character_end_times_seconds": [0.4, 0.5, 0.6],
            },
        });
        let response = format!("{first}\n{second}\n");

        let mut lines = LineBuffer::default();
        let mut spoken = SpokenClause::default();
        let (head, tail) = response.as_bytes().split_at(30);
        let mut frames = 0;
        for line in lines.push(head).into_iter().chain(lines.push(tail)) {
            frames += spoken.absorb(&line).expect("readable line").len();
        }
        assert_eq!(frames, 2);

        let last = spoken.finish(&clause);
        assert!(last.last);
        assert_eq!(last.frames.len(), 1);
        let timings = last.timings.expect("timings");
        assert_eq!(timings.source, TimingSource::Voice);
        let starts: Vec<u32> = timings.words.iter().map(|word| word.start_ms).collect();
        assert_eq!(starts, vec![0, 300]);
        assert_eq!(timings.words[1].text_start, 3);
    }

    /// Needs an ElevenLabs key: see crates/voice/README.md.
    #[tokio::test]
    #[ignore = "calls ElevenLabs with ELEVENLABS_API_KEY: see crates/voice/README.md"]
    async fn live_elevenlabs_speaks_a_clause() {
        use std::time::Duration;

        let Ok(api_key) = std::env::var("ELEVENLABS_API_KEY") else {
            println!("ELEVENLABS_API_KEY is not set: skipped");
            return;
        };
        let speech = ElevenLabsTextToSpeech::new(api_key);
        let voice = Voice {
            id: LIVE_TEST_VOICE.to_string(),
            language: "en".to_string(),
        };
        let clauses = futures::stream::iter([Clause {
            id: 1,
            text: "Hello, this is a short test of the cloud voice.".to_string(),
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

    /// A premade ElevenLabs voice: "Sarah".
    const LIVE_TEST_VOICE: &str = "EXAVITQu4vr4xnSDxMaL";
}
