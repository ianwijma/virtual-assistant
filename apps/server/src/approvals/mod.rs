//! Approvals and questions on the server: kept in the database and settled once.
//!
//! This module is not hooked up yet. The later wiring pull request needs to:
//!
//! - build one [`ApprovalService`] in `AppState`, with the real clock, an
//!   [`ApprovalItems`](heem_core::approvals::ApprovalItems) over the
//!   notification hub and an
//!   [`ApprovalTurns`](heem_core::approvals::ApprovalTurns) over the turn loop;
//! - call `ask` from the turn loop when a tool needs an approval, and end the turn;
//! - call `answer` when a person answers, from a card or from Notifications;
//! - call `complete_owed_follow_ups` at start-up and from a timer;
//! - call `settle_expired` from a timer;
//! - call `conversation_stopped` when a conversation stops.

mod service;
mod store;

#[cfg(test)]
mod tests;

pub use service::{ApprovalService, FollowUpReport, SettleReport};
pub use store::{FollowUp, SqliteApprovalStore, StoredApproval};
