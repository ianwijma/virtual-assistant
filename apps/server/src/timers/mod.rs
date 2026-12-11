//! Timers, alarms and reminders on the server: the service around the core's book.

mod service;
mod store;

#[cfg(test)]
mod tests;

pub use service::TimerService;
pub use store::SqliteTimerStore;
