//! Timers, alarms and reminders on the server: the service around the core's book.
//!
//! `bootstrap` builds the one [`TimerService`] and calls its `tick`, and the
//! connection hands it the devices' messages.

mod commands;
mod copies;
mod edits;
mod event_log;
mod running_items;
mod service;
mod store;

#[cfg(test)]
mod tests;

pub use copies::{RingSettler, TableCopyHolders};
pub use event_log::TimersEventLog;
pub use running_items::RunningTimerItems;
pub use service::{RESTART_WAIT_MS, TimerService};
pub use store::SqliteTimerStore;
