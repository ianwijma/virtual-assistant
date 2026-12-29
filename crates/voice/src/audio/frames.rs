//! Cutting samples into frames and joining them back.

use heem_protocol::audio::{
    AudioFrame, FRAME_SAMPLES, SAMPLE_RATE, SPEECH_FRAME_SAMPLES, SPEECH_SAMPLE_RATE,
};

use super::{f32_to_i16, i16_to_f32, resample};

/// Cut the sound of a microphone (16 kHz) into frames. The last frame is padded with silence.
pub fn to_frames(samples: &[i16]) -> Vec<AudioFrame> {
    cut(samples, FRAME_SAMPLES)
}

/// Cut the assistant's speech (24 kHz) into frames. The last frame is padded with silence.
pub fn to_speech_frames(samples: &[i16]) -> Vec<AudioFrame> {
    cut(samples, SPEECH_FRAME_SAMPLES)
}

fn cut(samples: &[i16], frame_samples: usize) -> Vec<AudioFrame> {
    samples
        .chunks(frame_samples)
        .map(|chunk| {
            let mut padded = chunk.to_vec();
            padded.resize(frame_samples, 0);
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

/// The assistant's speech as a microphone would hear it, for a recogniser.
pub fn speech_as_heard(frames: &[AudioFrame]) -> Vec<AudioFrame> {
    let speech = i16_to_f32(&join_frames(frames));
    to_frames(&f32_to_i16(&resample(
        &speech,
        SPEECH_SAMPLE_RATE,
        SAMPLE_RATE,
    )))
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

    #[test]
    fn heard_speech_lasts_as_long_and_has_microphone_frames() {
        let heard = speech_as_heard(&vec![AudioFrame::speech_silence(); 7]);
        assert_eq!(heard, vec![AudioFrame::silence(); 7]);
    }
}
