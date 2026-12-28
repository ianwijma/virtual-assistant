//! The conversation loop: microphone frames in, speech frames out.
//!
//! No transport in here. The caller feeds [`LoopInput`] and reads
//! [`LoopOutput`]; the server joins them to a device's connection.

mod assistant;
mod clauses;
mod cut;
mod gate;
mod interruption;
mod own_words;
mod summon;
mod timeline;
mod voice_loop;
mod writer;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod writer_tests;

pub use assistant::{AnnouncementEnd, AnswerOutcome, AnswerStart, VoiceAssistant};
pub use clauses::ClauseSplitter;
pub use gate::{LoudnessGate, SpeechGate};
pub use interruption::{InterruptionEvent, InterruptionSettings, InterruptionTracker};
pub use summon::{KeptSpeech, SpeechOrigin, SummonCheck, SummonVerdict};
pub use timeline::{RequestTimeline, TimelineMark, TimelineStep};
pub use voice_loop::{LONGEST_SPEECH, LoopInput, LoopOutput, LoopState, MAX_UTTERANCE, VoiceLoop};
pub use writer::{RequestSound, RequestWriter, WrittenRequest, longest_wait};
