//! Timers, alarms and reminders on the server: the service around the core's book.
//!
//! This module is not hooked up yet. The later wiring pull request needs to:
//!
//! - build one [`TimerService`] in `AppState`, with the real clock, the same
//!   `Directory` and `LocalCalendar` as notifications, and the
//!   `NotificationService` as the sender;
//! - call [`TimerService::handle`] from the connection dispatch for every
//!   message from a signed-in device. It only watches `notifications.acted`, so
//!   call it as well as the notifications service;
//! - call `device_connected` and `device_disconnected` where notifications get
//!   them;
//! - call `tick` about once a second;
//! - give the assistants `heem_modules::timers::tools` with the service.

mod service;
mod store;

#[cfg(test)]
mod tests;

pub use service::TimerService;
pub use store::SqliteTimerStore;
