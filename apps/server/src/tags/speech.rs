//! The voice, watched: each clause's tags are timed against its audio and sent.
//!
//! A clause's tag events are sent when its last chunk arrives, which is right before or after
//! the clause's frames. That is early enough: the device fires a tag by its own clock when
//! the clause's sound plays, and a tag that arrives late fires at once.

use std::ops::Range;
use std::sync::{Arc, Mutex};

use futures::StreamExt;
use heem_core::ports::text_to_speech::{
    Clause, ClauseTimings, SpeechChunk, TextToSpeech, TimingSource, Voice,
};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::SAMPLE_RATE;
use heem_protocol::character::TagMoment;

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
        let Some((span, taken)) = self
            .ledger
            .lock()
            .unwrap()
            .finish_clause(chunk.clause, samples.is_empty())
        else {
            return;
        };
        for tag in &taken.over_limit {
            tracing::warn!(
                tag = %tag.placed.tag.name,
                clause = chunk.clause,
                "a tag was removed: too many character tags in one clause"
            );
        }
        for tag in taken.fire {
            let place = tag.placed.offset.saturating_sub(span.start);
            // A tag before the clause's words takes effect when the clause starts.
            let at_ms = if place == 0 {
                0
            } else {
                chunk
                    .timings
                    .as_ref()
                    .and_then(|timings| voice_time_ms(timings, &span.text, place))
                    .unwrap_or_else(|| estimate_tag_ms(&span.text, place, &samples))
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
        let leftover = self.ledger.lock().unwrap().take_after_speech();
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

/// The time of a tag at byte `place` of the clause text from the voice's own timings: the
/// start of the word the tag stands in or before. `None` when the times are themselves an
/// estimate, or the voice has no time for that word (they failed to line up with the text):
/// then the time is estimated from the tag's own place.
fn voice_time_ms(timings: &ClauseTimings, text: &str, place: usize) -> Option<u32> {
    if timings.source != TimingSource::Voice {
        return None;
    }
    let word = word_at(text, place)?;
    timings
        .words
        .iter()
        .find(|timed| timed.text_start < word.end && word.start < timed.text_end)
        .map(|timed| timed.start_ms)
}

/// The word of `text` that holds byte `place`, or else the first word after it, without the
/// punctuation around it. A provider may leave the punctuation out of its spans.
fn word_at(text: &str, place: usize) -> Option<Range<usize>> {
    let word = text
        .split_whitespace()
        .map(|word| {
            let start = word.as_ptr() as usize - text.as_ptr() as usize;
            start..start + word.len()
        })
        .find(|word| place < word.end)?;
    let letters = |letter: char| !letter.is_alphanumeric();
    let whole = &text[word.clone()];
    let core = whole.trim_matches(letters);
    if core.is_empty() {
        return Some(word);
    }
    let start = word.start + (whole.len() - whole.trim_start_matches(letters).len());
    Some(start..start + core.len())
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
