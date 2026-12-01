//! The audio frame: 20 ms of mono sound.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Samples per second.
pub const SAMPLE_RATE: u32 = 16_000;

/// Length of one frame in milliseconds.
pub const FRAME_MS: u32 = 20;

/// Samples in one frame.
pub const FRAME_SAMPLES: usize = 320;

/// 20 ms of mono 16-bit sound at 16 kHz.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AudioFrame {
    /// The samples. A full frame has `FRAME_SAMPLES` of them.
    pub samples: Vec<i16>,
}

impl AudioFrame {
    /// A frame of silence.
    pub fn silence() -> Self {
        Self {
            samples: vec![0; FRAME_SAMPLES],
        }
    }
}
