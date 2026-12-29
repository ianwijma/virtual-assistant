//! Audio helpers: WAV files, sample formats, resampling and frames.

#[cfg(feature = "device-sound")]
pub mod device;
pub mod frames;
pub mod resample;
#[cfg(any(test, feature = "device-sound"))]
mod speaker;
pub mod wav;
#[cfg(any(test, feature = "device-sound"))]
mod workers;

pub use frames::{join_frames, speech_as_heard, to_frames, to_speech_frames};
pub use resample::{LinearResampler, resample};
pub use wav::{WavAudio, read_wav, write_wav};

/// An `i16` sample as an `f32` in `-1.0..=1.0`.
pub fn i16_to_f32(samples: &[i16]) -> Vec<f32> {
    samples.iter().map(|&s| f32::from(s) / 32768.0).collect()
}

/// An `f32` sample as an `i16`, clipped to the `i16` range.
pub fn f32_to_i16(samples: &[f32]) -> Vec<i16> {
    samples
        .iter()
        .map(|&s| (s * 32768.0).round().clamp(-32768.0, 32767.0) as i16)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_formats_round_trip() {
        let original = vec![0, 1, -1, 12345, -32768, 32767];
        assert_eq!(f32_to_i16(&i16_to_f32(&original)), original);
    }
}
