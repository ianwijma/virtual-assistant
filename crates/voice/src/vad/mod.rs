//! Finding speech: a per-frame detector and the tracker that turns its
//! answers into the turn events.

mod silero;
mod take;
mod turn_tracker;

pub use silero::SpeechDetector;
pub use take::{
    LEVEL_EVERY_FRAMES, PRE_ROLL_MS, SENTENCE_LIMIT_MS, SPEECH_END_SILENCE_MS, Take, TakeKind,
    TakeRecorder, TakeSettings, TakeStep, VERY_QUIET_DBFS, WAKE_WORD_LIMIT_MS, level_dbfs,
};
pub use turn_tracker::{TurnEvent, TurnTracker};
