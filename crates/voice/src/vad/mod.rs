//! Finding speech: a per-frame detector and the tracker that turns its
//! answers into the turn events.

mod silero;
mod turn_tracker;

pub use silero::SpeechDetector;
pub use turn_tracker::{TurnEvent, TurnTracker};
