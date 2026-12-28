//! How loud the speech is that the speaker plays, for the figure's mouth. Plain
//! logic with no device in it: the desktop's voice and the phone's both feed it
//! what they hand to the speaker, and give the page what it returns.

use std::collections::VecDeque;

use heem_protocol::audio::SPEECH_FRAME_SAMPLES;
use heem_protocol::voice::SpeechLoudness;

/// Samples in one value: 20 ms.
const BLOCK_SAMPLES: u64 = SPEECH_FRAME_SAMPLES as u64;

/// The values in one message: 400 ms. A report comes every 100 ms and the page
/// runs on for at most 150 ms after one, so this leaves room for a late one.
const BLOCKS_AHEAD: usize = 20;

/// The speech of 20 ms, or the part of it that came so far.
#[derive(Clone, Copy, Debug, Default)]
struct Block {
    square_sum: f64,
    samples: u64,
}

/// The loudness of the speech handed to the speaker since it last started from
/// zero, without what was heard already.
#[derive(Debug, Default)]
pub struct SpokenLoudness {
    blocks: VecDeque<Block>,
    /// The number of the first block kept, counted from the start.
    first_block: u64,
    /// Samples handed to the speaker since the start.
    written: u64,
}

impl SpokenLoudness {
    /// The speaker accepted these samples, of any length.
    pub fn written(&mut self, samples: impl IntoIterator<Item = i16>) {
        for sample in samples {
            if self.written.is_multiple_of(BLOCK_SAMPLES) {
                self.blocks.push_back(Block::default());
            }
            if let Some(block) = self.blocks.back_mut() {
                let level = f64::from(sample) / 32_768.0;
                block.square_sum += level * level;
                block.samples += 1;
            }
            self.written += 1;
        }
    }

    /// Samples handed to the speaker since it started from zero.
    pub fn written_samples(&self) -> u64 {
        self.written
    }

    /// The speaker was stopped and counts from zero again.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The loudness from just before what is heard now. `heard` is how many
    /// samples the speaker played since it started from zero, and
    /// `samples_played` the same place counted in the answer. What lies further
    /// back is forgotten.
    pub fn ahead(&mut self, heard: u64, samples_played: u64) -> SpeechLoudness {
        let from_block = (heard / BLOCK_SAMPLES).saturating_sub(1);
        // A block that still fills is kept, so the next samples go on in it.
        while self.first_block < from_block && self.blocks.len() > 1 {
            self.blocks.pop_front();
            self.first_block += 1;
        }
        SpeechLoudness {
            from_sample: (samples_played + self.first_block * BLOCK_SAMPLES).saturating_sub(heard),
            loudness: self
                .blocks
                .iter()
                .take(BLOCKS_AHEAD)
                .map(|block| {
                    let rms = (block.square_sum / block.samples.max(1) as f64).sqrt();
                    // Three decimals are plenty for a mouth, and keep the message small.
                    ((rms * 1000.0).round() / 1000.0) as f32
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOUD: i16 = 16_384;

    #[test]
    fn a_pause_in_the_speech_is_quiet_where_it_is_heard() {
        let mut spoken = SpokenLoudness::default();
        // 40 ms loud, 40 ms of pause, 40 ms loud, in uneven pieces.
        let samples = [[LOUD; 960], [0; 960], [LOUD; 960]].concat();
        for piece in samples.chunks(250) {
            spoken.written(piece.iter().copied());
        }
        assert_eq!(spoken.written_samples(), 2880);
        let start = spoken.ahead(0, 0);
        assert_eq!(start.from_sample, 0);
        assert_eq!(start.loudness, [0.5, 0.5, 0.0, 0.0, 0.5, 0.5]);
        // At 70 ms: from the block before the one that is heard.
        let later = spoken.ahead(1680, 1680);
        assert_eq!(later.from_sample, 960);
        assert_eq!(later.loudness, [0.0, 0.0, 0.5, 0.5]);
    }

    #[test]
    fn an_answer_that_goes_on_counts_from_where_it_was_paused() {
        let mut spoken = SpokenLoudness::default();
        spoken.written([LOUD; 960]);
        spoken.reset();
        // The speaker counts from zero, the answer from 4800.
        spoken.written([LOUD; 1440]);
        assert_eq!(spoken.ahead(960, 5760).from_sample, 5280);
    }

    #[test]
    fn one_message_holds_400_ms_and_what_was_heard_is_forgotten() {
        let mut spoken = SpokenLoudness::default();
        spoken.written(std::iter::repeat_n(LOUD, 24_000));
        assert_eq!(spoken.ahead(0, 0).loudness.len(), 20);
        spoken.ahead(24_000, 24_000);
        assert_eq!(spoken.blocks.len(), 1);
        // More speech after everything was heard lands at its own place.
        spoken.written([0; 480]);
        let more = spoken.ahead(24_000, 24_000);
        assert_eq!(more.from_sample, 23_520);
        assert_eq!(more.loudness, [0.5, 0.0]);
    }
}
