//! Approvals and questions on the server: kept in the database and settled once.
//!
//! The service is built in `bootstrap/state.rs`, and its ports in `bootstrap/approvals.rs`.

pub mod reminders;
mod service;
mod store;

#[cfg(test)]
mod tests;

pub use service::{ApprovalService, FollowUpReport, SettleReport};
pub use store::{FollowUp, SqliteApprovalStore, StoredApproval};
