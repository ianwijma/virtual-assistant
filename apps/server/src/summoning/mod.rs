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

pub use listen::identify_speaker;
pub use log::{MemorySummoningLog, SummoningLog, SummoningLogEntry, SummoningReason};
pub use machine::{Summoner, SummoningSettings};
pub use picker::{DevicePicker, HeardBest, WakeCandidate};
pub use state::{DeviceKind, FollowUpReason, GuestPolicy, RingKind, Speaker, SummoningState};

#[cfg(test)]
mod tests;
