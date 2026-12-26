use heem_protocol::audio::FRAME_MS;
use serde::{Deserialize, Serialize};

/// The numbers that decide when speech over the answer is an interruption.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterruptionSettings {
    /// Speech while the assistant speaks pauses it after this much speech.
    pub interrupt_speech_ms: u32,
    /// A silence longer than this resets the speech count, so "mm-hm" never
    /// adds up.
    pub speech_gap_ms: u32,
    /// Once paused, this much silence with no words heard means a false
    /// interruption: the answer goes on.
    pub false_interruption_silence_ms: u32,
}

impl Default for InterruptionSettings {
    fn default() -> Self {
        Self {
            interrupt_speech_ms: 2000,
            speech_gap_ms: 500,
            false_interruption_silence_ms: 4000,
        }
    }
}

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
#[derive(Debug)]
pub struct InterruptionTracker {
    settings: InterruptionSettings,
    speech_frames: u32,
    gap_frames: u32,
    paused: bool,
    silence_frames: u32,
}

impl InterruptionTracker {
    /// A tracker for a new answer.
    pub fn new(settings: InterruptionSettings) -> Self {
        Self {
            settings,
            speech_frames: 0,
            gap_frames: 0,
            paused: false,
            silence_frames: 0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new(self.settings);
    }

    /// The next frame. Gives `Pause` or `Resume` when the count says so.
    pub fn push_frame(&mut self, is_speech: bool) -> Option<InterruptionEvent> {
        if self.paused {
            return self.push_paused_frame(is_speech);
        }
        if is_speech {
            self.speech_frames += 1;
            self.gap_frames = 0;
            if self.speech_frames * FRAME_MS >= self.settings.interrupt_speech_ms {
                self.paused = true;
                self.speech_frames = 0;
                self.silence_frames = 0;
                return Some(InterruptionEvent::Pause);
            }
        } else {
            self.gap_frames += 1;
            if self.gap_frames * FRAME_MS > self.settings.speech_gap_ms {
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
        if self.silence_frames * FRAME_MS >= self.settings.false_interruption_silence_ms {
            self.reset();
            return Some(InterruptionEvent::Resume);
        }
        None
    }

    /// No frames come any more, so no silence can be counted: the microphone closed. A
    /// pause without words was false then too.
    pub fn frames_stopped(&mut self) -> Option<InterruptionEvent> {
        if !self.paused {
            return None;
        }
        self.reset();
        Some(InterruptionEvent::Resume)
    }

    /// Words were transcribed. Gives `Confirmed` when a pause was waiting.
    pub fn confirm(&mut self) -> Option<InterruptionEvent> {
        if !self.paused {
            return None;
        }
        self.reset();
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
