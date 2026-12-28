//! What the speaker played, as the far end of the echo canceller: its own
//! sound, which the microphone hears too. It follows the speaker's position,
//! one frame of far end for every microphone frame.

use std::collections::VecDeque;

use heem_protocol::audio::{AudioFrame, SPEECH_FRAME_SAMPLES};

#[derive(Default)]
pub struct FarEnd {
    /// Queued to the speaker and not yet heard.
    queued_not_heard: VecDeque<i16>,
    /// Heard from the speaker and not yet given to the echo canceller.
    heard_not_fed: VecDeque<i16>,
    /// The speaker's position when the last microphone frame came.
    last_heard: u64,
    /// The last frame of [`FarEnd::frame_ending_with_sound`] held a sound.
    sounding: bool,
}

impl FarEnd {
    /// Samples were handed to the speaker.
    pub fn queued(&mut self, samples: &[i16]) {
        self.queued_not_heard.extend(samples);
    }

    /// Samples held, heard or not.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.queued_not_heard.len() + self.heard_not_fed.len()
    }

    /// The speaker was stopped and holds nothing.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// A capture opens: what was heard while no microphone listened is of no
    /// use to the echo canceller, so it is dropped. What is still queued and
    /// not heard stays.
    pub fn catch_up(&mut self, heard: u64) {
        self.take_heard(heard);
        self.heard_not_fed.clear();
    }

    /// Move what the speaker has heard by now from the queue to the heard.
    fn take_heard(&mut self, heard: u64) {
        if heard < self.last_heard {
            self.last_heard = 0;
        }
        for _ in self.last_heard..heard {
            if let Some(sample) = self.queued_not_heard.pop_front() {
                self.heard_not_fed.push_back(sample);
            }
        }
        self.last_heard = heard;
    }

    /// One frame of far end for a microphone frame, given the speaker's
    /// position (`heard`, since it was last stopped). Silence when the
    /// speaker played nothing.
    pub fn frame(&mut self, heard: u64) -> AudioFrame {
        self.take_heard(heard);
        let samples = (0..SPEECH_FRAME_SAMPLES)
            .map(|_| self.heard_not_fed.pop_front().unwrap_or(0))
            .collect();
        AudioFrame { samples }
    }

    /// Like [`FarEnd::frame`], for a sound that may start partway through the
    /// frame: when nothing sounded in the frame before, the silence comes
    /// first, so the samples end at the frame's end like the sound does.
    pub fn frame_ending_with_sound(&mut self, heard: u64) -> AudioFrame {
        let silent_before = !self.sounding && self.heard_not_fed.is_empty();
        self.take_heard(heard);
        let taken = self.heard_not_fed.len().min(SPEECH_FRAME_SAMPLES);
        let sound: Vec<i16> = self.heard_not_fed.drain(..taken).collect();
        self.sounding = !sound.is_empty();
        let mut samples = Vec::with_capacity(SPEECH_FRAME_SAMPLES);
        let silence = SPEECH_FRAME_SAMPLES - sound.len();
        if silent_before {
            samples.resize(silence, 0);
            samples.extend(sound);
        } else {
            samples.extend(sound);
            samples.resize(SPEECH_FRAME_SAMPLES, 0);
        }
        AudioFrame { samples }
    }
}
