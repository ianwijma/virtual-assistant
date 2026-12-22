//! The app's own sounds (a notification, a listening tone) on a second
//! speaker.
//!
//! They must not go through the reply's speaker: its position becomes the
//! `Played` reports, so a tone there would count as heard speech, and a stop
//! of the reply would cut the tone. Their samples still go into the echo
//! reference, or the microphone would hear them as the person.

use std::sync::Arc;

use heem_core::ports::sound::SoundOut;
use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};

use super::far_end::FarEnd;

pub struct OwnSpeaker {
    out: Arc<dyn SoundOut>,
    far_end: FarEnd,
}

impl OwnSpeaker {
    pub fn new(out: Arc<dyn SoundOut>) -> Self {
        Self {
            out,
            far_end: FarEnd::default(),
        }
    }

    /// Play a sound after what already plays. The last frame is padded with
    /// silence.
    pub async fn play(&mut self, mut samples: Vec<i16>) {
        samples.resize(samples.len().next_multiple_of(FRAME_SAMPLES), 0);
        let frames = samples
            .chunks(FRAME_SAMPLES)
            .map(|chunk| AudioFrame {
                samples: chunk.to_vec(),
            })
            .collect();
        match self.out.play(frames).await {
            Ok(()) => self.far_end.queued(&samples),
            Err(error) => eprintln!("heem: could not play a sound: {error}"),
        }
    }

    /// One frame of what this speaker played, for a microphone frame.
    pub fn far_end_frame(&mut self) -> AudioFrame {
        self.far_end.frame(self.out.position().samples_played)
    }
}

/// Two far-end frames as one, sample by sample, clipped.
pub fn mixed(reply: AudioFrame, own: &AudioFrame) -> AudioFrame {
    let samples = reply
        .samples
        .iter()
        .zip(&own.samples)
        .map(|(&reply, &own)| reply.saturating_add(own))
        .collect();
    AudioFrame { samples }
}
