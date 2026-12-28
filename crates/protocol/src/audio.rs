//! The audio frame: 20 ms of mono sound.
//!
//! The microphone and the speech have rates of their own. What a microphone hears goes to
//! speech models, which work at 16 kHz. What the assistant says is for people, who hear the
//! difference: at 16 kHz a voice loses everything above 8 kHz and sounds dull.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Samples per second of the microphone's sound.
pub const SAMPLE_RATE: u32 = 16_000;

/// Samples per second of the assistant's speech.
pub const SPEECH_SAMPLE_RATE: u32 = 24_000;

/// Length of one frame in milliseconds.
pub const FRAME_MS: u32 = 20;

/// Samples in one frame of the microphone's sound.
pub const FRAME_SAMPLES: usize = 320;

/// Samples in one frame of the assistant's speech.
pub const SPEECH_FRAME_SAMPLES: usize = 480;

/// 20 ms of mono 16-bit sound: at 16 kHz from a microphone, at 24 kHz when it is the
/// assistant's speech.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AudioFrame {
    /// The samples. A full frame has `FRAME_SAMPLES` of them, or `SPEECH_FRAME_SAMPLES`
    /// when it is speech.
    pub samples: Vec<i16>,
}

impl AudioFrame {
    /// A microphone frame of silence.
    pub fn silence() -> Self {
        Self {
            samples: vec![0; FRAME_SAMPLES],
        }
    }

    /// A frame of silence in the assistant's speech.
    pub fn speech_silence() -> Self {
        Self {
            samples: vec![0; SPEECH_FRAME_SAMPLES],
        }
    }
}
