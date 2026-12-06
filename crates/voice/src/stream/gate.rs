use crate::vad::SpeechDetector;

/// Says per frame whether someone is speaking.
pub trait SpeechGate: Send {
    /// Feed the next frame's samples. True while speech is going on.
    fn is_speech(&mut self, samples: &[i16]) -> bool;
}

impl SpeechGate for SpeechDetector {
    fn is_speech(&mut self, samples: &[i16]) -> bool {
        SpeechDetector::is_speech(self, samples)
    }
}

/// A gate that calls any frame with a loud sample speech. For tests, and for
/// tests in other crates: it needs no model.
#[derive(Clone, Copy, Debug, Default)]
pub struct LoudnessGate;

/// A sample louder than this counts as speech.
const LOUD_SAMPLE: i16 = 500;

impl SpeechGate for LoudnessGate {
    fn is_speech(&mut self, samples: &[i16]) -> bool {
        samples
            .iter()
            .any(|sample| sample.unsigned_abs() > LOUD_SAMPLE as u16)
    }
}
