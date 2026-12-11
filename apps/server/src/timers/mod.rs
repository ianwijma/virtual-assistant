//! Timers, alarms and reminders on the server: the service around the core's book.
//!
//! Every change to a timer is a `timer.*` event, written to the log and to the tables in
//! one transaction. The service is what the assistant's tools and the tick use.
//! `TimersEventLog` sends the timer events that devices push to the same path.

mod event_log;
mod service;
mod store;

#[cfg(test)]
mod tests;

pub use event_log::TimersEventLog;
pub use service::TimerService;
pub use store::SqliteTimerStore;
