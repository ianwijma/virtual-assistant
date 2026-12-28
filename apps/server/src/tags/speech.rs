//! The voice, watched: each clause's tags are timed against its audio and sent.
//!
//! A clause's tag events are sent when its last chunk arrives, which is right before or after
//! the clause's frames. That is early enough: the device fires a tag by its own clock when
//! the clause's sound plays, and a tag that arrives late fires at once.

use std::ops::Range;
use std::sync::{Arc, Mutex};

use futures::StreamExt;
use heem_core::character::{OfferedTag, SystemTag, VoiceExpression};
use heem_core::ports::text_to_speech::{
    Clause, ClauseTimings, PlacedExpression, SpeechChunk, TextToSpeech, TimingSource, Voice,
};
use heem_core::ports::{PortError, Stream, boxed};
use heem_protocol::audio::SPEECH_SAMPLE_RATE;
use heem_protocol::character::TagMoment;

use super::ledger::AnswerTags;
use super::pause::{self, Pause};
use super::sink::TagSink;

/// The clause the voice is making.
struct CurrentClause {
    /// Where its sound starts, with a pause before its words.
    start_sample: u64,
    /// The voice's own samples, without pauses.
    samples: Vec<i16>,
    /// Where in `samples` the clause was started again by another voice, or 0.
    restarted_at: usize,
    /// The sound that was held back and dropped at a restart.
    dropped_ms: u32,
    /// The pauses before its words, until they are given out with the first sound.
    lead: Vec<Pause>,
    /// The pauses between its words. With one, its sound is held until it is complete.
    inner: Vec<Pause>,
}

/// What the stream of chunks carries along.
struct Watching {
    /// The voice's own chunks.
    chunks: Stream<'static, SpeechChunk>,
    /// The tags of this answer.
    ledger: Arc<Mutex<AnswerTags>>,
    /// The device.
    sink: Arc<TagSink>,
    /// Samples given out so far, with the pauses.
    samples_so_far: u64,
    /// The clause being made, when one is under way.
    current: Option<CurrentClause>,
}

impl Watching {
    /// The clause under way, or the one that starts now.
    fn take_current(&mut self, clause: u32) -> CurrentClause {
        self.current.take().unwrap_or_else(|| {
            let (lead, inner) = self
                .ledger
                .lock()
                .unwrap()
                .pauses_in(clause)
                .into_iter()
                .partition(|pause| pause.is_lead());
            CurrentClause {
                start_sample: self.samples_so_far,
                samples: Vec::new(),
                restarted_at: 0,
                dropped_ms: 0,
                lead,
                inner,
            }
        })
    }

    /// Take note of a chunk and put the pauses in. On a clause's last chunk, its tags are
    /// timed and sent.
    fn watch(&mut self, mut chunk: SpeechChunk) -> SpeechChunk {
        let mut current = self.take_current(chunk.clause);
        if std::mem::take(&mut chunk.restarts) {
            if current.inner.is_empty() {
                current.restarted_at = current.samples.len();
            } else {
                // Held back, so nobody heard it: only the new voice is given out.
                current.dropped_ms = length_ms(&current.samples);
                current.samples.clear();
            }
        }
        for word in chunk
            .timings
            .iter_mut()
            .flat_map(|timings| &mut timings.words)
        {
            word.start_ms = word.start_ms.saturating_sub(current.dropped_ms);
        }
        for frame in &chunk.frames {
            current.samples.extend_from_slice(&frame.samples);
        }
        let voice_timings = chunk.timings.clone();
        if !current.inner.is_empty() {
            chunk.frames = Vec::new();
            if chunk.last && !current.samples.is_empty() {
                let text = self
                    .ledger
                    .lock()
                    .unwrap()
                    .clause_text(chunk.clause)
                    .unwrap_or_default();
                chunk.frames =
                    pause::put_in(&current.inner, &text, &current.samples, &mut chunk.timings);
            }
        }
        // The word times come with the last chunk, so the length is kept until then.
        let lead_frames: usize = current.lead.iter().map(|pause| pause.frame_count).sum();
        let is_first_sound = self.samples_so_far == current.start_sample;
        if is_first_sound && lead_frames > 0 && !chunk.frames.is_empty() {
            chunk.frames.splice(0..0, pause::silence(lead_frames));
        }
        if let Some(timings) = &mut chunk.timings {
            let lead_ms: u32 = current.lead.iter().map(|pause| pause.length_ms()).sum();
            for word in &mut timings.words {
                word.start_ms += lead_ms;
            }
        }
        for frame in &chunk.frames {
            self.samples_so_far += frame.samples.len() as u64;
        }
        if chunk.last {
            self.send_tags(chunk.clause, &current, voice_timings.as_ref());
        } else {
            self.current = Some(current);
        }
        chunk
    }

    /// Time the tags of a complete clause and send them. `timings` are the voice's own,
    /// without the pauses.
    fn send_tags(&mut self, clause: u32, current: &CurrentClause, timings: Option<&ClauseTimings>) {
        let samples = &current.samples;
        let Some((span, taken)) = self
            .ledger
            .lock()
            .unwrap()
            .finish_clause(clause, samples.is_empty())
        else {
            return;
        };
        for tag in &taken.over_limit {
            tracing::warn!(
                tag = %tag.placed.tag.name,
                clause,
                "a tag was removed: too many character tags in one clause"
            );
        }
        // The silence of the pauses that stand before the tag.
        let mut paused_ms = 0;
        for tag in taken.fire {
            let place = tag.placed.offset.saturating_sub(span.start);
            // A pause is in the sound itself: the device is not told.
            if let OfferedTag::System(SystemTag::Pause { ms }) = tag.offered {
                paused_ms += Pause::new(place, ms).length_ms();
                continue;
            }
            // So is a laugh or a whisper of the voice.
            if tag.offered == OfferedTag::Voice {
                continue;
            }
            // A tag before the clause's words takes effect when the clause starts. One the
            // voice does too, when the voice does it.
            let at_ms = if place == 0 {
                0
            } else {
                let expression = VoiceExpression::of_tag(&tag.placed.tag.name)
                    .map(|expression| PlacedExpression { place, expression });
                expression
                    .and_then(|expression| expression_time_ms(timings?, expression))
                    .or_else(|| voice_time_ms(timings?, &span.text, place))
                    .unwrap_or_else(|| {
                        let (before, whole) = samples.split_at(current.restarted_at);
                        length_ms(before) + estimate_tag_ms(&span.text, place, whole)
                    })
            };
            self.sink.send_tag(
                &tag.placed.tag,
                TagMoment::InClause {
                    clause,
                    clause_start_sample: current.start_sample,
                    at_ms: at_ms + paused_ms,
                },
            );
        }
    }

    /// The voice is done: tags that stand after the last clause fire after the answer. A
    /// pause or a tag of the voice there has nothing after it, so it does nothing.
    fn end(&mut self) {
        let (leftover, dropped) = {
            let mut ledger = self.ledger.lock().unwrap();
            (ledger.take_after_speech(), ledger.take_never_placed())
        };
        for tag in leftover {
            if !matches!(
                tag.offered,
                OfferedTag::System(SystemTag::Pause { .. }) | OfferedTag::Voice
            ) {
                self.sink.send_tag(&tag.placed.tag, TagMoment::AfterAnswer);
            }
        }
        for tag in dropped {
            tracing::warn!(
                tag = %tag.placed.tag.name,
                "a tag was dropped: its clause was not found or not spoken"
            );
        }
    }
}

fn length_ms(samples: &[i16]) -> u32 {
    (samples.len() as u64 * 1000 / u64::from(SPEECH_SAMPLE_RATE)) as u32
}

/// Audio quieter than this (of full scale) counts as silence, as in the voice's own estimate.
const SILENCE_AMPLITUDE: f32 = 0.01;

/// The time of a tag at byte `place` of the clause text, when the voice gave no usable
/// timings: the tag's share of the clause's characters, over the clause's audio with the
/// silence at its start and end left out.
pub(super) fn estimate_tag_ms(text: &str, place: usize, samples: &[i16]) -> u32 {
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
    let from_ms = first as f64 * 1000.0 / f64::from(SPEECH_SAMPLE_RATE);
    let to_ms = last as f64 * 1000.0 / f64::from(SPEECH_SAMPLE_RATE);
    (from_ms + (to_ms - from_ms) * share) as u32
}

/// When the voice starts to laugh, whisper and so on, where it says so.
pub(super) fn expression_time_ms(
    timings: &ClauseTimings,
    expression: PlacedExpression,
) -> Option<u32> {
    let mut times = timings.expressions.iter();
    let found = times.find(|time| time.placed == expression)?;
    Some(found.start_ms)
}

/// The time of a tag at byte `place` of the clause text from the voice's own timings: the
/// start of the word the tag stands in or before. `None` when the times are themselves an
/// estimate, or the voice has no time for that word (they failed to line up with the text):
/// then the time is estimated from the tag's own place.
pub(super) fn voice_time_ms(timings: &ClauseTimings, text: &str, place: usize) -> Option<u32> {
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
    let word = words_of(text).find(|word| place < word.end)?;
    Some(word_core(text, word))
}

/// Where the words of a text stand, with the punctuation around them.
pub(super) fn words_of(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    text.split_whitespace().map(|word| {
        let start = word.as_ptr() as usize - text.as_ptr() as usize;
        start..start + word.len()
    })
}

/// A word without the punctuation around it. One of only punctuation stays whole.
pub(super) fn word_core(text: &str, word: Range<usize>) -> Range<usize> {
    let punctuation = |letter: char| !letter.is_alphanumeric();
    let whole = &text[word.clone()];
    let core = whole.trim_matches(punctuation);
    if core.is_empty() {
        return word;
    }
    let start = word.start + (whole.len() - whole.trim_start_matches(punctuation).len());
    start..start + core.len()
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
        let clauses = boxed(clauses.map(move |mut clause| {
            let mut ledger = noting.lock().unwrap();
            ledger.note_clause(clause.id, &clause.text);
            clause.expressions = ledger.expressions_in(clause.id);
            clause
        }));
        let chunks = self.inner.speak(voice, clauses).await?;
        let watching = Watching {
            chunks,
            ledger: self.ledger.clone(),
            sink: self.sink.clone(),
            samples_so_far: 0,
            current: None,
        };
        Ok(boxed(futures::stream::unfold(
            watching,
            |mut watching| async move {
                match watching.chunks.next().await {
                    Some(chunk) => {
                        let chunk = watching.watch(chunk);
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
