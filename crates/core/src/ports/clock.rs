//! The time. The platform fills it in; the core has no system clock.

use heem_protocol::ids::Timestamp;

use super::{SendOutsideWasm, SyncOutsideWasm};

/// The time, from the platform. It never blocks.
pub trait Clock: SendOutsideWasm + SyncOutsideWasm {
    /// Wall-clock time in UTC.
    fn now(&self) -> Timestamp;
    /// Milliseconds on a clock that never goes back. For durations.
    fn monotonic_ms(&self) -> u64;
}
