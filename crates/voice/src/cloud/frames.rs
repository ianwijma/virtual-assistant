//! Cuts the sound a cloud voice sends into frames, and ends a clause.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use heem_core::ports::text_to_speech::{Clause, ClauseTimings, SpeechChunk, TimingSource};
use heem_protocol::audio::{AudioFrame, SPEECH_FRAME_SAMPLES, SPEECH_SAMPLE_RATE};

use crate::audio::{i16_to_f32, to_speech_frames};
use crate::tts::timings::{estimate_timings, no_timings};

/// The sound of one clause as it arrives.
#[derive(Default)]
pub(super) struct ClauseAudio {
    /// The first byte of a sample whose second byte has not arrived yet.
    odd_byte: Option<u8>,
    /// Samples that do not fill a frame yet.
    waiting: Vec<i16>,
    /// Every sample of the clause, to estimate word times when the voice gave none.
    clause_samples: Vec<i16>,
}

impl ClauseAudio {
    /// Add 16-bit little-endian sound. Gives the frames that are now complete.
    pub(super) fn push_pcm(&mut self, bytes: &[u8]) -> Vec<AudioFrame> {
        let mut joined: Vec<u8> = self.odd_byte.take().into_iter().collect();
        joined.extend_from_slice(bytes);
        if joined.len() % 2 == 1 {
            self.odd_byte = joined.pop();
        }
        let samples: Vec<i16> = joined
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect();
        self.clause_samples.extend_from_slice(&samples);
        self.waiting.extend_from_slice(&samples);
        let whole = self.waiting.len() / SPEECH_FRAME_SAMPLES * SPEECH_FRAME_SAMPLES;
        let ready: Vec<i16> = self.waiting.drain(..whole).collect();
        to_speech_frames(&ready)
    }

    /// Add base64 text that holds the sound. `None` when it is not base64.
    pub(super) fn push_base64(&mut self, encoded: &str) -> Option<Vec<AudioFrame>> {
        let bytes = STANDARD.decode(encoded).ok()?;
        Some(self.push_pcm(&bytes))
    }

    /// The last chunk of the clause: the samples left over, padded to a frame,
    /// and the word times. Without word times from the voice they are estimated.
    pub(super) fn finish(self, clause: &Clause, timings: Option<ClauseTimings>) -> SpeechChunk {
        let timings = match timings {
            Some(timings) if !timings.words.is_empty() => timings,
            _ => estimate_timings(
                &clause.text,
                &i16_to_f32(&self.clause_samples),
                SPEECH_SAMPLE_RATE,
            ),
        };
        SpeechChunk {
            clause: clause.id,
            frames: to_speech_frames(&self.waiting),
            last: true,
            restarts: false,
            timings: Some(timings),
        }
    }
}

/// A chunk that is not the last of its clause.
pub(super) fn middle_chunk(clause: &Clause, frames: Vec<AudioFrame>) -> SpeechChunk {
    SpeechChunk {
        clause: clause.id,
        frames,
        last: false,
        restarts: false,
        timings: None,
    }
}

/// The single chunk for a clause without anything to say.
pub(super) fn silent_chunk(clause: &Clause) -> SpeechChunk {
    SpeechChunk {
        clause: clause.id,
        frames: Vec::new(),
        last: true,
        restarts: false,
        timings: Some(no_timings(TimingSource::Voice)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_odd_byte_and_part_of_a_frame_wait_for_the_next_push() {
        let mut audio = ClauseAudio::default();
        let bytes: Vec<u8> = (0..SPEECH_FRAME_SAMPLES as i16 + 10)
            .flat_map(i16::to_le_bytes)
            .collect();
        let (first, second) = bytes.split_at(bytes.len() - 7);
        assert_eq!(audio.push_pcm(first).len(), 1);
        assert!(audio.push_pcm(second).is_empty());
        let clause = Clause {
            id: 3,
            text: "hi".to_string(),
            ..Clause::default()
        };
        let last = audio.finish(&clause, None);
        assert!(last.last);
        assert_eq!(last.frames.len(), 1);
        assert_eq!(last.frames[0].samples.len(), SPEECH_FRAME_SAMPLES);
        assert_eq!(last.frames[0].samples[9], SPEECH_FRAME_SAMPLES as i16 + 9);
    }
}
