//! The interfaces the approvals use. The server and Notifications fill them in.

use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

use super::kinds::Settlement;
use super::request::{ApprovalRequest, SettledApproval};

/// The Notifications items of the approvals.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait ApprovalItems: SendOutsideWasm + SyncOutsideWasm {
    /// Post the item that needs an answer. `request.kind` is the kind the server uses.
    ///
    /// A step may run again after a crash, so posting the same approval id
    /// twice must be harmless.
    async fn post(&self, approval_id: &str, request: &ApprovalRequest) -> Result<(), PortError>;

    /// Move the item to settled. An expired one stays visible as expired.
    ///
    /// Settling the same approval id twice must be harmless.
    async fn settle(&self, approval_id: &str, settlement: &Settlement) -> Result<(), PortError>;
}

/// Starts the turn that follows a settled approval.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait ApprovalTurns: SendOutsideWasm + SyncOutsideWasm {
    /// The answer starts a new turn. When it was approved, the assistant runs
    /// the waiting tool in that turn.
    ///
    /// Starting the same approval id twice must be harmless.
    async fn start_turn(&self, settled: SettledApproval) -> Result<(), PortError>;
}
