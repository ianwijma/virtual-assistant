//! Summoning: the state machine that decides whether an assistant answers,
//! for whom, and on which device. See `docs/design/technical/voice/summoning.md`.
//!
//! The core is synchronous and driven by a clock: the caller feeds events and
//! calls `Summoner::tick`.

mod listen;
mod log;
mod machine;
mod picker;
mod state;
mod store;

pub use listen::identify_speaker;
pub use log::{DecisionScore, SummoningLog, SummoningLogEntry, SummoningReason};
pub use machine::{Summoner, SummoningSettings};
pub use picker::{DevicePicker, HeardBest, WakeCandidate};
pub use state::{
    ConversationMode, ConversationRules, FollowUpReason, GuestPolicy, RingKind, Speaker,
    SummoningState,
};
pub use store::{HEARD_WORDS_KEPT_MS, SqliteSummoningLog, StoredDecision};

#[cfg(test)]
mod tests;
