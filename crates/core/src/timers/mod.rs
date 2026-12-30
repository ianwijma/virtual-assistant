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
pub mod rules;
pub mod schedule;
pub mod sync;

pub use book::{Acknowledged, DeviceRang, FINISHED_KEPT_MS, Forgotten, TimerBook, TimerError};
pub use device::{
    DeviceRing, DeviceSnooze, DeviceTimer, DeviceTimerStore, DeviceTimers, LocalCancel, LocalEdit,
    LocalRing, LocalStop, NewLocalTimer, SNOOZE_MS,
};
pub use events::{
    timer_changed_payload, timer_edit_from_changed, timer_extended_payload, timer_from_set,
    timer_key, timer_paused_payload, timer_restarted_payload, timer_resumed_payload,
    timer_set_payload,
};
pub use model::{
    DeviceRingRecord, DeviceSnoozeRecord, NewTimer, RingRecord, Timer, TimerEdit, TimerId,
    TimerKind, TimerState,
};
pub use port::Timers;
pub use records::TimerRecords;
pub use ring::{NoOwnCopies, OnSilence, REPORT_WAIT_MS, RingPlan, TimerCopyHolders, plan_ring};
pub use schedule::{first_due, next_repeat};
