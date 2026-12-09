//! In-memory versions of the approval ports, for tests.

use std::sync::{Arc, Mutex};

use heem_protocol::ids::DeviceId;
use heem_protocol::session::Capabilities;

use crate::ports::PortError;
use crate::ports::permission::Actor;
use crate::ports::tool::{Tool, ToolContext};

use super::kinds::Settlement;
use super::port::{ApprovalItems, ApprovalTurns};
use super::request::{ApprovalOrigin, ApprovalRequest, SettledApproval};

/// A future that is pending once, then ready.
struct YieldOnce(bool);

impl std::future::Future for YieldOnce {
    type Output = ();

    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        if self.0 {
            std::task::Poll::Ready(())
        } else {
            self.0 = true;
            cx.waker().wake_by_ref();
            std::task::Poll::Pending
        }
    }
}

/// A posted item: the approval id and the request, with the kind the server used.
pub type PostedItem = (String, ApprovalRequest);

/// An [`ApprovalItems`] that records what was posted and settled.
#[derive(Default)]
pub struct FakeApprovalItems {
    posted: Mutex<Vec<PostedItem>>,
    settled: Mutex<Vec<(String, Settlement)>>,
}

impl FakeApprovalItems {
    /// An empty fake.
    pub fn new() -> Self {
        Self::default()
    }

    /// Every item posted so far.
    pub fn posted(&self) -> Vec<PostedItem> {
        self.posted.lock().unwrap().clone()
    }

    /// Every item settled so far, with its settlement.
    pub fn settled(&self) -> Vec<(String, Settlement)> {
        self.settled.lock().unwrap().clone()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl ApprovalItems for FakeApprovalItems {
    async fn post(&self, approval_id: &str, request: &ApprovalRequest) -> Result<(), PortError> {
        self.posted
            .lock()
            .unwrap()
            .push((approval_id.to_string(), request.clone()));
        Ok(())
    }

    async fn settle(&self, approval_id: &str, settlement: &Settlement) -> Result<(), PortError> {
        self.settled
            .lock()
            .unwrap()
            .push((approval_id.to_string(), settlement.clone()));
        Ok(())
    }
}

/// An [`ApprovalTurns`] that records the settled approvals.
///
/// When tools are given, it stands in for the new turn: an approved approval
/// runs its waiting tool with the stored arguments.
#[derive(Default)]
pub struct FakeApprovalTurns {
    tools: Vec<Arc<dyn Tool>>,
    started: Mutex<Vec<SettledApproval>>,
    fail_next_call: Mutex<bool>,
}

impl FakeApprovalTurns {
    /// A fake that only records.
    pub fn new() -> Self {
        Self::default()
    }

    /// A fake that also runs the waiting tool, found by name among `tools`.
    pub fn with_tools(tools: Vec<Arc<dyn Tool>>) -> Self {
        Self {
            tools,
            started: Mutex::new(Vec::new()),
            fail_next_call: Mutex::new(false),
        }
    }

    /// Make the next `start_turn` fail once, without recording or running anything.
    pub fn fail_next_call(&self) {
        *self.fail_next_call.lock().unwrap() = true;
    }

    /// Every settled approval a turn was started for.
    pub fn started(&self) -> Vec<SettledApproval> {
        self.started.lock().unwrap().clone()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl ApprovalTurns for FakeApprovalTurns {
    async fn start_turn(&self, settled: SettledApproval) -> Result<(), PortError> {
        if std::mem::take(&mut *self.fail_next_call.lock().unwrap()) {
            return Err(PortError::unavailable("the turn could not be started"));
        }
        // Give other tasks a turn before this one records and runs the tool.
        YieldOnce(false).await;
        self.started.lock().unwrap().push(settled.clone());
        if settled.settlement.runs_tool()
            && let Some(call) = &settled.request.waiting_tool_call
            && let Some(tool) = self
                .tools
                .iter()
                .find(|tool| tool.spec().name == call.tool_name)
        {
            let device = match &settled.request.origin {
                ApprovalOrigin::Conversation { device, .. } => device.clone(),
                ApprovalOrigin::Background => DeviceId(String::new()),
            };
            let ctx = ToolContext {
                actor: Actor {
                    device,
                    person: Some(settled.request.for_person.clone()),
                    role: None,
                },
                assistant: settled.request.asked_by_assistant.clone(),
                capabilities: Capabilities::default(),
            };
            tool.call(&ctx, call.arguments.clone()).await?;
        }
        Ok(())
    }
}
