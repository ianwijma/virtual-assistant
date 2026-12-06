//! The binary message codec: one frame of sound per binary message.
//!
//! Both ways a message is the raw little-endian 16-bit samples of one 20 ms
//! frame (640 bytes) and nothing else. The layout is open question 22 and may
//! change, so it lives in this one file.

use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};

/// Bytes in one binary message.
pub const FRAME_BYTES: usize = FRAME_SAMPLES * 2;

/// A binary message that is not one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameError {
    /// How many bytes the message had.
    pub length: usize,
}

/// The frame a device's binary message holds.
pub fn decode_microphone(bytes: &[u8]) -> Result<AudioFrame, FrameError> {
    if bytes.len() != FRAME_BYTES {
        return Err(FrameError {
            length: bytes.len(),
        });
    }
    let samples = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair))
        .collect();
    Ok(AudioFrame { samples })
}

/// The binary message that carries a frame of speech to the device.
pub fn encode_speech(frame: &AudioFrame) -> Vec<u8> {
    frame
        .samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect()
}
