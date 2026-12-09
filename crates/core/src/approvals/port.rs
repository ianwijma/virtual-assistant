//! The interfaces the approvals use. The server and Notifications fill them in.

use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

use super::kinds::{ApprovalKind, Settlement};
use super::request::{ApprovalRequest, SettledApproval};

/// The Notifications items of the approvals.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait ApprovalItems: SendOutsideWasm + SyncOutsideWasm {
    /// Post the item that needs an answer. `kind` is the kind the server uses.
    async fn post(
        &self,
        approval_id: &str,
        request: &ApprovalRequest,
        kind: ApprovalKind,
    ) -> Result<(), PortError>;

    /// Move the item to settled. An expired one stays visible as expired.
    async fn settle(&self, approval_id: &str, settlement: &Settlement) -> Result<(), PortError>;
}

/// Starts the turn that follows a settled approval.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait ApprovalTurns: SendOutsideWasm + SyncOutsideWasm {
    /// The answer starts a new turn. When it was approved, the assistant runs
    /// the waiting tool in that turn.
    async fn start_turn(&self, settled: SettledApproval) -> Result<(), PortError>;
}
