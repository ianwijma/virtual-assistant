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
pub mod store;

pub use book::{TimerBook, TimerError};
pub use model::{NewTimer, RingRecord, Timer, TimerEdit, TimerId, TimerKind, TimerState};
pub use port::Timers;
pub use records::TimerRecords;
pub use ring::{RingPlan, plan_ring};
pub use schedule::{first_due, next_repeat};
