//! The copy history, stored in SQLite and kept in step with the person's event log.
//!
//! Devices push `clipboard.*` events into the person's private log. The store writes each
//! event to the log and to the tables in one transaction. The service searches the
//! tables and reads and sets the retention. `ClipboardEventLog` sends the clipboard
//! events that devices push to the store.

mod event_log;
mod route;
mod search_port;
mod service;
mod store;

#[cfg(test)]
mod tests;

pub use event_log::ClipboardEventLog;
pub use route::{content_dir, get_content, put_content};
pub use service::ClipboardService;
pub use store::SqliteClipboardStore;
