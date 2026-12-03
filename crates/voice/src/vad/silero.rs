//! Silero VAD through sherpa-onnx: is this frame speech?

use std::path::Path;

use heem_core::ports::PortError;
use sherpa_onnx::{SileroVadModelConfig, VadModelConfig, VoiceActivityDetector};

use crate::audio::i16_to_f32;

/// Says per frame whether someone is speaking. One per audio stream: it
/// remembers what it heard.
pub struct SpeechDetector {
    detector: VoiceActivityDetector,
}

impl SpeechDetector {
    /// Load the Silero model file.
    pub fn new(silero_model: &Path) -> Result<Self, PortError> {
        let config = VadModelConfig {
            silero_vad: SileroVadModelConfig {
                model: Some(silero_model.to_string_lossy().into_owned()),
                threshold: 0.5,
                min_silence_duration: 0.1,
                min_speech_duration: 0.05,
                window_size: 512,
                max_speech_duration: 60.0,
            },
            sample_rate: 16_000,
            num_threads: 1,
            ..VadModelConfig::default()
        };
        let detector = VoiceActivityDetector::create(&config, 30.0).ok_or_else(|| {
            PortError::unavailable(format!(
                "cannot load the voice activity model {}",
                silero_model.display()
            ))
        })?;
        Ok(Self { detector })
    }

    /// Feed the next 16 kHz samples. True while speech is going on.
    pub fn is_speech(&mut self, samples: &[i16]) -> bool {
        self.detector.accept_waveform(&i16_to_f32(samples));
        // Finished segments are not used, only the live state. Drop them.
        while !self.detector.is_empty() {
            self.detector.pop();
        }
        self.detector.detected()
    }
}
