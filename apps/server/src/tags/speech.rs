//! The voice, watched: each clause's tags are timed against its audio and sent.
//!
//! A clause's tag events are sent when its last chunk arrives, which is right before or after
//! the clause's frames. That is early enough: the device fires a tag by its own clock when
//! the clause's sound plays, and a tag that arrives late fires at once.

use std::sync::{Arc, Mutex};

use futures::StreamExt;
use heem_core::character::{MAX_CHARACTER_TAGS_PER_CLAUSE, OfferedTag};
use heem_core::ports::text_to_speech::{Clause, SpeechChunk, TextToSpeech, Voice};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::SAMPLE_RATE;
use heem_protocol::character::TagMoment;
use heem_voice::tts::timings::{estimate_timings, tag_time_ms};

use super::ledger::AnswerTags;
use super::sink::TagSink;

/// What the stream of chunks carries along.
struct Watching {
    /// The voice's own chunks.
    chunks: Stream<'static, SpeechChunk>,
    /// The tags of this answer.
    ledger: Arc<Mutex<AnswerTags>>,
    /// The device.
    sink: Arc<TagSink>,
    /// Samples in all chunks so far.
    samples_so_far: u64,
    /// Where the clause being made starts, when one is under way.
    clause_start_sample: Option<u64>,
    /// The samples of the clause being made.
    clause_samples: Vec<i16>,
}

impl Watching {
    /// Take note of a chunk. On a clause's last chunk, its tags are timed and sent.
    fn watch(&mut self, chunk: &SpeechChunk) {
        let start_sample = *self.clause_start_sample.get_or_insert(self.samples_so_far);
        for frame in &chunk.frames {
            self.samples_so_far += frame.samples.len() as u64;
            self.clause_samples.extend_from_slice(&frame.samples);
        }
        if !chunk.last {
            return;
        }
        self.clause_start_sample = None;
        let samples = std::mem::take(&mut self.clause_samples);
        let (span, taken) = {
            let mut ledger = self.ledger.lock().unwrap();
            let Some(span) = ledger.clause(chunk.clause) else {
                return;
            };
            if samples.is_empty() {
                ledger.mark_silent(chunk.clause);
            }
            let taken = ledger.take_for_clause(span.end, MAX_CHARACTER_TAGS_PER_CLAUSE);
            (span, taken)
        };
        for tag in &taken.over_limit {
            tracing::warn!(
                tag = %tag.placed.tag.name,
                clause = chunk.clause,
                "a tag was removed: too many character tags in one clause"
            );
        }
        let mut fire = taken.fire;
        if samples.is_empty() {
            // A clause with no sound is never played: its character tags go with it.
            fire.retain(|tag| tag.offered != OfferedTag::Character);
        }
        if fire.is_empty() {
            return;
        }
        let estimated = estimate_timings(
            &span.text,
            &samples
                .iter()
                .map(|sample| f32::from(*sample) / 32768.0)
                .collect::<Vec<f32>>(),
            SAMPLE_RATE,
        );
        for tag in fire {
            let offset = tag.placed.offset;
            let place = offset.saturating_sub(span.start);
            // The voice's times count only when the word the tag stands before is aligned.
            let target = estimated
                .words
                .iter()
                .find(|word| place < word.text_end)
                .or(estimated.words.last());
            let timings = match (&chunk.timings, target) {
                (Some(timings), Some(target))
                    if timings.words.iter().any(|word| {
                        word_core(&span.text, word.text_start, word.text_end)
                            == word_core(&span.text, target.text_start, target.text_end)
                    }) =>
                {
                    timings
                }
                _ => &estimated,
            };
            let at_ms = if offset == 0 {
                0
            } else if std::ptr::eq(timings, &estimated) {
                // The tag's own place in the text, not the start of its word.
                estimate_tag_ms(&span.text, place, &samples)
            } else {
                tag_time_ms(timings, place)
            };
            self.sink.send_tag(
                &tag.placed.tag,
                TagMoment::InClause {
                    clause: chunk.clause,
                    clause_start_sample: start_sample,
                    at_ms,
                },
            );
        }
    }

    /// The voice is done: tags that stand after the last clause fire after the answer.
    fn end(&mut self) {
        let leftover = self.ledger.lock().unwrap().take_leftover();
        for tag in leftover {
            self.sink.send_tag(&tag.placed.tag, TagMoment::AfterAnswer);
        }
    }
}

/// Audio quieter than this (of full scale) counts as silence, as in the voice's own estimate.
const SILENCE_AMPLITUDE: f32 = 0.01;

/// The time of a tag at byte `place` of the clause text, when the voice gave no usable
/// timings: the tag's share of the clause's characters, over the clause's audio with the
/// silence at its start and end left out.
fn estimate_tag_ms(text: &str, place: usize, samples: &[i16]) -> u32 {
    let loud = |sample: &i16| f32::from(*sample).abs() / 32768.0 >= SILENCE_AMPLITUDE;
    let first = samples.iter().position(loud).unwrap_or(0);
    let last = samples.iter().rposition(loud).map_or(0, |index| index + 1);
    if last <= first {
        return 0;
    }
    let mut place = place.min(text.len());
    while !text.is_char_boundary(place) {
        place -= 1;
    }
    let share = text[..place].chars().count() as f64 / text.chars().count().max(1) as f64;
    let from_ms = first as f64 * 1000.0 / f64::from(SAMPLE_RATE);
    let to_ms = last as f64 * 1000.0 / f64::from(SAMPLE_RATE);
    (from_ms + (to_ms - from_ms) * share) as u32
}

/// The word at a span of the clause text, without the punctuation around it. A provider
/// may leave the punctuation out of its spans.
fn word_core(text: &str, start: usize, end: usize) -> Option<&str> {
    let word = text.get(start..end)?;
    Some(word.trim_matches(|letter: char| !letter.is_alphanumeric()))
}

/// Wraps the voice: clauses and sound pass through, and the tags are timed on the way.
pub struct TaggedSpeech {
    /// The voice that speaks.
    inner: Arc<dyn TextToSpeech>,
    /// The tags of the answer being given.
    ledger: Arc<Mutex<AnswerTags>>,
    /// The device.
    sink: Arc<TagSink>,
}

impl TaggedSpeech {
    /// Wrap a voice.
    pub fn new(
        inner: Arc<dyn TextToSpeech>,
        ledger: Arc<Mutex<AnswerTags>>,
        sink: Arc<TagSink>,
    ) -> Self {
        Self {
            inner,
            ledger,
            sink,
        }
    }
}

#[async_trait::async_trait]
impl TextToSpeech for TaggedSpeech {
    async fn speak(
        &self,
        voice: Voice,
        clauses: Stream<'static, Clause>,
    ) -> Result<Stream<'static, SpeechChunk>, PortError> {
        let noting = self.ledger.clone();
        let clauses = boxed(clauses.inspect(move |clause| {
            noting.lock().unwrap().note_clause(clause.id, &clause.text);
        }));
        let chunks = self.inner.speak(voice, clauses).await?;
        let watching = Watching {
            chunks,
            ledger: self.ledger.clone(),
            sink: self.sink.clone(),
            samples_so_far: 0,
            clause_start_sample: None,
            clause_samples: Vec::new(),
        };
        Ok(boxed(futures::stream::unfold(
            watching,
            |mut watching| async move {
                match watching.chunks.next().await {
                    Some(chunk) => {
                        watching.watch(&chunk);
                        Some((chunk, watching))
                    }
                    None => {
                        watching.end();
                        None
                    }
                }
            },
        )))
    }
}
