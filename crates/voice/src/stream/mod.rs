//! The conversation loop: microphone frames in, speech frames out.
//!
//! No transport in here. The caller feeds [`LoopInput`] and reads
//! [`LoopOutput`]; the server joins them to a device's connection.

mod assistant;
mod clauses;
mod gate;
mod interruption;
mod timeline;
mod voice_loop;

#[cfg(test)]
mod tests;

pub use assistant::{AnswerOutcome, VoiceAssistant};
pub use clauses::ClauseSplitter;
pub use gate::{LoudnessGate, SpeechGate};
pub use interruption::{
    FALSE_INTERRUPTION_SILENCE_MS, INTERRUPT_SPEECH_MS, InterruptionEvent, InterruptionTracker,
    SPEECH_GAP_MS,
};
pub use timeline::{RequestTimeline, TimelineMark, TimelineStep};
pub use voice_loop::{LoopInput, LoopOutput, LoopState, VoiceLoop};
