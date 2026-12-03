//! Cutting samples into frames and joining them back.

use heem_protocol::audio::{AudioFrame, FRAME_SAMPLES};

/// Cut 16 kHz samples into frames. The last frame is padded with silence.
pub fn to_frames(samples: &[i16]) -> Vec<AudioFrame> {
    samples
        .chunks(FRAME_SAMPLES)
        .map(|chunk| {
            let mut padded = chunk.to_vec();
            padded.resize(FRAME_SAMPLES, 0);
            AudioFrame { samples: padded }
        })
        .collect()
}

/// Join frames back into one run of samples.
pub fn join_frames(frames: &[AudioFrame]) -> Vec<i16> {
    frames
        .iter()
        .flat_map(|frame| frame.samples.iter().copied())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip() {
        let original: Vec<i16> = (0..1000).map(|n| n as i16).collect();
        let frames = to_frames(&original);
        assert_eq!(frames.len(), 4);
        assert!(frames.iter().all(|f| f.samples.len() == FRAME_SAMPLES));
        let joined = join_frames(&frames);
        assert_eq!(&joined[..1000], &original[..]);
        assert!(joined[1000..].iter().all(|&s| s == 0));
    }
}
