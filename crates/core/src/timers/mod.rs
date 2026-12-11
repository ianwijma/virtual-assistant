//! Timers, alarms and reminders: the rules and the state, with no input or output.
//!
//! The server holds one [`TimerBook`], asks it what is due, decides where
//! each ring goes with [`plan_ring`], sends the notifications and tells the
//! book what rang. A ring is stopped by acknowledging its notification.

pub mod book;
pub mod device;
pub mod events;
pub mod model;
pub mod port;
pub mod records;
pub mod ring;
pub mod schedule;
pub mod sync;

pub use book::{Acknowledged, DeviceRang, TimerBook, TimerError};
pub use device::{DeviceTimer, DeviceTimerStore, DeviceTimers, LocalRing};
pub use events::{timer_from_set, timer_key, timer_set_payload};
pub use model::{DeviceRingRecord, NewTimer, RingRecord, Timer, TimerId, TimerKind, TimerState};
pub use port::Timers;
pub use records::TimerRecords;
pub use ring::{NoOwnCopies, RingPlan, TimerCopyHolders, plan_ring};
pub use schedule::{first_due, next_repeat};
