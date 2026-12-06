use heem_protocol::audio::FRAME_MS;

/// Speech while the assistant speaks pauses it after this much speech.
pub const INTERRUPT_SPEECH_MS: u32 = 500;
/// A silence longer than this resets the speech count, so "mm-hm" never adds up.
pub const SPEECH_GAP_MS: u32 = 200;
/// After a pause, this much silence with no words heard means a false
/// interruption: the answer goes on.
pub const FALSE_INTERRUPTION_SILENCE_MS: u32 = 1000;

/// What the tracker decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterruptionEvent {
    /// Enough speech: stop the voice and listen.
    Pause,
    /// The pause was false: speak on.
    Resume,
    /// Words were heard: the answer is cut.
    Confirmed,
}

/// Counts microphone frames while the assistant speaks. No sound, no clock:
/// one call is one 20 ms frame.
#[derive(Debug, Default)]
pub struct InterruptionTracker {
    speech_frames: u32,
    gap_frames: u32,
    paused: bool,
    silence_frames: u32,
}

impl InterruptionTracker {
    /// A tracker for a new answer.
    pub fn new() -> Self {
        Self::default()
    }

    /// The next frame. Gives `Pause` or `Resume` when the count says so.
    pub fn push_frame(&mut self, is_speech: bool) -> Option<InterruptionEvent> {
        if self.paused {
            return self.push_paused_frame(is_speech);
        }
        if is_speech {
            self.speech_frames += 1;
            self.gap_frames = 0;
            if self.speech_frames * FRAME_MS >= INTERRUPT_SPEECH_MS {
                self.paused = true;
                self.speech_frames = 0;
                self.silence_frames = 0;
                return Some(InterruptionEvent::Pause);
            }
        } else {
            self.gap_frames += 1;
            if self.gap_frames * FRAME_MS > SPEECH_GAP_MS {
                self.speech_frames = 0;
            }
        }
        None
    }

    fn push_paused_frame(&mut self, is_speech: bool) -> Option<InterruptionEvent> {
        if is_speech {
            self.silence_frames = 0;
            return None;
        }
        self.silence_frames += 1;
        if self.silence_frames * FRAME_MS >= FALSE_INTERRUPTION_SILENCE_MS {
            *self = Self::default();
            return Some(InterruptionEvent::Resume);
        }
        None
    }

    /// Words were transcribed. Gives `Confirmed` when a pause was waiting.
    pub fn confirm(&mut self) -> Option<InterruptionEvent> {
        if !self.paused {
            return None;
        }
        *self = Self::default();
        Some(InterruptionEvent::Confirmed)
    }

    /// The voice is stopped and the tracker waits for words or silence.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Speech is being counted, so the frames are worth keeping.
    pub fn is_counting(&self) -> bool {
        self.speech_frames > 0
    }
}
