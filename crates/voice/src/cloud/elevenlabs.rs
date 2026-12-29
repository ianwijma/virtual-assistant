//! `ElevenLabsTextToSpeech`: ElevenLabs' streaming endpoint with timestamps.

use std::ops::Range;

use futures::channel::mpsc::{UnboundedSender, unbounded};
use heem_core::character::VoiceExpression;
use heem_core::ports::text_to_speech::{
    Clause, ClauseTimings, ExpressionTime, PlacedExpression, SpeechChunk, TextToSpeech, Voice,
};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::{AudioFrame, SPEECH_SAMPLE_RATE};
use serde::Deserialize;

use super::frames::{ClauseAudio, middle_chunk, silent_chunk};
use super::{FailureReport, runtime, status_error, until_dropped};
use crate::cancel::{OutputDropped, watch};
use crate::tts::timings::timings_from_character_times;

/// The model used when none is chosen (decision 2488).
pub const DEFAULT_ELEVENLABS_MODEL: &str = "eleven_v4_turbo";

/// The models an admin can choose. The admin panel has the same list with a title for each
/// (apps/web-admin/src/pages/assistants/ElevenLabsFields.tsx).
pub const ELEVENLABS_MODELS: [&str; 4] = [
    DEFAULT_ELEVENLABS_MODEL,
    "eleven_v4",
    "eleven_multilingual_v2",
    "eleven_flash_v2_5",
];

/// Whether a model can laugh, whisper and so on. The others read the words of a tag out loud.
pub fn elevenlabs_model_expresses(model_name: &str) -> bool {
    model_name.starts_with("eleven_v4")
}

/// How much of what was said before is sent along, in characters, so that a clause goes on
/// in the same tone.
const SAID_BEFORE_CHARACTERS: usize = 300;

const BASE_URL: &str = "https://api.elevenlabs.io";

/// Text to speech by ElevenLabs.
pub struct ElevenLabsTextToSpeech {
    api_key: String,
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

    /// With the API key.
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
            on_failure: None,
        }
    }

    /// The request for one clause.
    fn request(
        &self,
        voice: &Voice,
        text: &RequestText,
        said_before: &str,
    ) -> reqwest::RequestBuilder {
        let body = request_body(voice, text, said_before);
        self.client
            .post(format!(
                "{BASE_URL}/v1/text-to-speech/{}/stream/with-timestamps?output_format=pcm_{SPEECH_SAMPLE_RATE}",
                voice.id
            ))
            .header("xi-api-key", &self.api_key)
            .json(&body)
    }
}

/// The model a voice speaks with.
fn model_of(voice: &Voice) -> &str {
    voice
        .elevenlabs
        .as_ref()
        .map_or(DEFAULT_ELEVENLABS_MODEL, |settings| &settings.model_name)
}

fn request_body(voice: &Voice, text: &RequestText, said_before: &str) -> serde_json::Value {
    let model = model_of(voice);
    let mut body = serde_json::json!({ "text": text.text, "model_id": model });
    // Multilingual v2 finds the language itself and refuses a code.
    if !voice.language.is_empty() && model != "eleven_multilingual_v2" {
        body["language_code"] = serde_json::json!(voice.language);
    }
    if !said_before.is_empty() {
        body["previous_text"] = serde_json::json!(said_before);
    }
    // Only what somebody set: without `voice_settings` the voice speaks with its own.
    if let Some(settings) = &voice.elevenlabs {
        for (name, percent) in [
            ("stability", settings.stability_percent),
            ("similarity_boost", settings.similarity_percent),
        ] {
            if let Some(percent) = percent {
                body["voice_settings"][name] = serde_json::json!(f64::from(percent) / 100.0);
            }
        }
    }
    body
}

/// Words with square brackets, such as the subject of an email, would be taken for a tag,
/// also one for a sound effect.
fn without_brackets(words: &str) -> String {
    words.replace('[', "(").replace(']', ")")
}

/// The words for an expression in ElevenLabs' own tags.
fn elevenlabs_tag(expression: VoiceExpression) -> &'static str {
    match expression {
        VoiceExpression::Laugh => "[laughs]",
        VoiceExpression::Giggle => "[giggles]",
        VoiceExpression::Chuckle => "[chuckles]",
        VoiceExpression::Snort => "[snorts]",
        VoiceExpression::Wheeze => "[wheezing]",
        VoiceExpression::Sigh => "[sighs]",
        VoiceExpression::BreatheIn => "[inhales deeply]",
        VoiceExpression::BreatheOut => "[exhales sharply]",
        VoiceExpression::ClearThroat => "[clears throat]",
        VoiceExpression::Whisper => "[whispers]",
        VoiceExpression::Sarcastic => "[sarcastic]",
        VoiceExpression::Curious => "[curious]",
        VoiceExpression::Excited => "[excited]",
        VoiceExpression::Crying => "[crying]",
        VoiceExpression::Mischievous => "[mischievously]",
        VoiceExpression::Happy => "[happy]",
        VoiceExpression::Sad => "[sad]",
        VoiceExpression::Angry => "[angry]",
        VoiceExpression::Annoyed => "[annoyed]",
        VoiceExpression::Appalled => "[appalled]",
        VoiceExpression::Thoughtful => "[thoughtful]",
        VoiceExpression::Surprised => "[surprised]",
    }
}

/// The text of a clause as it is sent, with the expressions in it.
#[derive(Debug, Default, PartialEq)]
struct RequestText {
    text: String,
    /// The expressions, and where each stands in `text`, in bytes. They are not words of the
    /// clause.
    added: Vec<(Range<usize>, PlacedExpression)>,
}

impl RequestText {
    fn new(clause: &Clause, model_name: &str) -> Self {
        if !elevenlabs_model_expresses(model_name) {
            return Self {
                text: clause.text.clone(),
                added: Vec::new(),
            };
        }
        let mut request = Self::default();
        let mut from = 0;
        for placed in &clause.expressions {
            let place = placed.place.clamp(from, clause.text.len());
            if !clause.text.is_char_boundary(place) {
                continue;
            }
            request
                .text
                .push_str(&without_brackets(&clause.text[from..place]));
            let start = request.text.len();
            request.text.push_str(elevenlabs_tag(placed.expression));
            request.text.push(' ');
            request.added.push((start..request.text.len(), *placed));
            from = place;
        }
        request
            .text
            .push_str(&without_brackets(&clause.text[from..]));
        request
    }
}

/// The end of a text, at most `length` characters of it.
fn last_characters(text: &str, length: usize) -> &str {
    let skipped = text.chars().count().saturating_sub(length);
    let start = text.char_indices().nth(skipped).map_or(0, |(at, _)| at);
    &text[start..]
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
            client: self.client.clone(),
            on_failure: self.on_failure.clone(),
        };
        runtime.spawn(async move {
            let mut said_before = String::new();
            while let Some(clause) = dropped.next_of(&mut clauses).await {
                if !this
                    .speak_clause(&voice, &clause, &said_before, &chunks_tx, &mut dropped)
                    .await
                {
                    return;
                }
                said_before.push_str(&without_brackets(clause.text.trim()));
                said_before.push(' ');
                said_before = last_characters(&said_before, SAID_BEFORE_CHARACTERS).to_owned();
            }
        });
        Ok(boxed(chunks_rx))
    }
}

impl ElevenLabsTextToSpeech {
    async fn send_request(
        &self,
        voice: &Voice,
        text: &RequestText,
        said_before: &str,
    ) -> Result<reqwest::Response, PortError> {
        let request = self.request(voice, text, said_before);
        let response = request.send().await.map_err(|error| {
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
        said_before: &str,
        chunks: &UnboundedSender<SpeechChunk>,
        dropped: &mut OutputDropped,
    ) -> bool {
        if clause.text.trim().is_empty() {
            return chunks.unbounded_send(silent_chunk(clause)).is_ok();
        }
        let text = RequestText::new(clause, model_of(voice));
        let request = self.send_request(voice, &text, said_before);
        let response = match until_dropped(dropped, request).await {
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
        chunks.unbounded_send(spoken.finish(clause, &text)).is_ok()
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
    /// whole text that was sent, one time for each character; when a piece of
    /// the alignment is missing, the times are estimated instead. The
    /// expressions are not among the words, and have times of their own.
    fn finish(self, clause: &Clause, sent: &RequestText) -> SpeechChunk {
        let complete = self.characters.len() == self.character_start_times_ms.len()
            && self.characters.concat() == sent.text;
        let timings = complete.then(|| {
            let mut at = 0;
            let mut expressions = Vec::new();
            let mut characters = Vec::new();
            let mut times = Vec::new();
            for (character, start_ms) in self
                .characters
                .into_iter()
                .zip(self.character_start_times_ms)
            {
                let start = at;
                at += character.len();
                match sent.added.iter().find(|(added, _)| added.contains(&start)) {
                    Some((added, placed)) if added.start == start => {
                        expressions.push(ExpressionTime {
                            placed: *placed,
                            start_ms,
                        });
                    }
                    Some(_) => {}
                    None => {
                        characters.push(character);
                        times.push(start_ms);
                    }
                }
            }
            ClauseTimings {
                expressions,
                ..timings_from_character_times(&characters, &times)
            }
        });
        self.audio.finish(clause, timings)
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use futures::StreamExt;
    use heem_core::ports::text_to_speech::{ElevenLabsSettings, TimingSource};
    use heem_protocol::audio::SPEECH_FRAME_SAMPLES;

    use super::*;

    fn placed(place: usize, expression: VoiceExpression) -> PlacedExpression {
        PlacedExpression { place, expression }
    }

    #[test]
    fn expressions_are_sent_as_tags_and_take_no_place_in_the_word_times() {
        let clause = Clause {
            id: 2,
            text: "Oh [no] you".to_string(),
            expressions: vec![
                placed(0, VoiceExpression::Whisper),
                placed(8, VoiceExpression::Laugh),
            ],
        };
        let sent = RequestText::new(&clause, "eleven_v4_turbo");
        // What looks like a tag in the words themselves is not one.
        assert_eq!(sent.text, "[whispers] Oh (no) [laughs] you");

        let characters: Vec<String> = sent.text.chars().map(String::from).collect();
        let starts: Vec<f64> = (0..characters.len()).map(|n| n as f64 / 10.0).collect();
        let line = serde_json::json!({
            "alignment": { "characters": characters, "character_start_times_seconds": starts },
        });
        let mut spoken = SpokenClause::default();
        spoken.absorb(line.to_string().as_bytes());
        let timings = spoken.finish(&clause, &sent).timings.expect("timings");
        assert_eq!(timings.source, TimingSource::Voice);
        let words: Vec<(usize, u32)> = timings
            .words
            .iter()
            .map(|word| (word.text_start, word.start_ms))
            .collect();
        assert_eq!(words, [(0, 1100), (3, 1400), (8, 2800)]);
        // The figure laughs when the voice does, not at the word after it.
        let expressions: Vec<(usize, u32)> = timings
            .expressions
            .iter()
            .map(|one| (one.placed.place, one.start_ms))
            .collect();
        assert_eq!(expressions, [(0, 0), (8, 1900)]);
    }

    #[test]
    fn a_model_without_expressions_gets_the_words_only() {
        let clause = Clause {
            id: 2,
            text: "Oh [no]".to_string(),
            expressions: vec![placed(0, VoiceExpression::Laugh)],
        };
        let sent = RequestText::new(&clause, "eleven_flash_v2_5");
        assert_eq!(sent.text, "Oh [no]");
    }

    #[test]
    fn the_settings_of_the_assistant_are_sent() {
        let mut voice = Voice {
            language: "en".to_string(),
            ..Voice::default()
        };
        let text = RequestText {
            text: "Hi".to_string(),
            added: Vec::new(),
        };
        assert_eq!(
            request_body(&voice, &text, ""),
            serde_json::json!({
                "text": "Hi", "model_id": "eleven_v4_turbo", "language_code": "en",
            })
        );
        voice.elevenlabs = Some(ElevenLabsSettings {
            model_name: "eleven_multilingual_v2".to_string(),
            stability_percent: None,
            similarity_percent: None,
        });
        // Only a model was chosen: the voice keeps its own settings.
        let body = request_body(&voice, &text, "Hello there. ");
        assert_eq!(
            body,
            serde_json::json!({
                "text": "Hi", "model_id": "eleven_multilingual_v2",
                "previous_text": "Hello there. ",
            })
        );
        voice.elevenlabs.as_mut().unwrap().stability_percent = Some(30);
        assert_eq!(
            request_body(&voice, &text, "")["voice_settings"],
            serde_json::json!({ "stability": 0.3 })
        );
    }

    #[test]
    fn only_the_end_of_a_long_text_is_kept() {
        assert_eq!(last_characters("één twee", 6), "n twee");
        assert_eq!(last_characters("twee", 6), "twee");
    }

    #[test]
    fn a_missing_piece_of_the_alignment_gives_estimated_times() {
        let clause = Clause {
            id: 2,
            text: "Hi you".to_string(),
            ..Clause::default()
        };
        let sent = RequestText::new(&clause, DEFAULT_ELEVENLABS_MODEL);
        let mut spoken = SpokenClause::default();
        let only_the_end = serde_json::json!({
            "alignment": {
                "characters": ["y", "o", "u"],
                "character_start_times_seconds": [0.3, 0.4, 0.5],
            },
        });
        spoken.absorb(only_the_end.to_string().as_bytes());
        let timings = spoken.finish(&clause, &sent).timings.expect("timings");
        assert_eq!(timings.source, TimingSource::Estimate);
    }

    #[test]
    fn two_lines_give_frames_and_word_times() {
        let clause = Clause {
            id: 2,
            text: "Hi you".to_string(),
            ..Clause::default()
        };
        let sent = RequestText::new(&clause, DEFAULT_ELEVENLABS_MODEL);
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

        let last = spoken.finish(&clause, &sent);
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
            elevenlabs: None,
        };
        let clauses = futures::stream::iter([Clause {
            id: 1,
            text: "Hello, this is a short test of the cloud voice.".to_string(),
            expressions: vec![placed(0, VoiceExpression::Laugh)],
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
