//! The lists, stored in SQLite and kept in step with the event log.
//!
//! The store writes a list event to the log and to the tables in one transaction. The
//! service is what the assistant's tools use. `ListsEventLog` sends the list events that
//! devices push to the store.

mod event_log;
mod send;
mod service;
mod store;

#[cfg(test)]
mod tests;

pub use event_log::ListsEventLog;
pub use send::{send_list, send_targets};
pub use service::ListService;
pub use store::SqliteListStore;
