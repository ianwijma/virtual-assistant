//! What the speaker played, as the far end of the echo canceller: its own
//! sound, which the microphone hears too. It follows the speaker's position,
//! one frame of far end for every microphone frame.

use std::collections::VecDeque;

use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};

#[derive(Default)]
pub struct FarEnd {
    /// Queued to the speaker and not yet heard.
    queued_not_heard: VecDeque<i16>,
    /// Heard from the speaker and not yet given to the echo canceller.
    heard_not_fed: VecDeque<i16>,
    /// The speaker's position when the last microphone frame came.
    last_heard: u64,
}

impl FarEnd {
    /// Samples were handed to the speaker.
    pub fn queued(&mut self, samples: &[i16]) {
        self.queued_not_heard.extend(samples);
    }

    /// The speaker was stopped and holds nothing.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// One frame of far end for a microphone frame, given the speaker's
    /// position (`heard`, since it was last stopped). Silence when the
    /// speaker played nothing.
    pub fn frame(&mut self, heard: u64) -> AudioFrame {
        if heard < self.last_heard {
            self.last_heard = 0;
        }
        for _ in self.last_heard..heard {
            if let Some(sample) = self.queued_not_heard.pop_front() {
                self.heard_not_fed.push_back(sample);
            }
        }
        self.last_heard = heard;
        let samples = (0..FRAME_SAMPLES)
            .map(|_| self.heard_not_fed.pop_front().unwrap_or(0))
            .collect();
        AudioFrame { samples }
    }
}
