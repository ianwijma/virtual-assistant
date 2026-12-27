//! A tool an assistant can call. Each module of the server (S3 and later) fills in its own.

use std::time::Duration;

use heem_protocol::ids::AssistantId;
use heem_protocol::session::Capabilities;

use crate::approvals::ApprovalKind;

use super::permission::{Actor, Risk};
use super::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// What the model is told about a tool.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    /// The tool's name, for example `lists.add_item`.
    pub name: String,
    /// The module the tool belongs to, for example `lists`.
    pub module: String,
    /// What the tool does, for the model.
    pub description: String,
    /// The arguments, as a JSON Schema.
    pub parameters: serde_json::Value,
    /// How risky the tool is. `Read` tools may run early.
    pub risk: Risk,
    /// Whether a call needs an approval first, and of which kind. The server may make the kind stricter.
    pub approval: Option<ApprovalKind>,
    /// Whether the tool touches admin matters: devices, people, roles or server settings.
    pub touches_admin_matters: bool,
}

/// Who calls a tool and from where.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolContext {
    /// Who is acting.
    pub actor: Actor,
    /// The assistant that calls the tool.
    pub assistant: AssistantId,
    /// What the device can do.
    pub capabilities: Capabilities,
}

/// What a tool refuses in a turn that has read text from outside the house.
pub trait MarkedTurnRule {
    /// Why a call with these arguments is refused. `None`: it may run.
    fn refusal(&self, args: &serde_json::Value) -> Option<String>;
}

/// How long a tool may run when it does not say otherwise (decision 2436).
pub const TOOL_TIME_LIMIT: Duration = Duration::from_secs(30);

/// A tool that does one thing.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Tool: SendOutsideWasm + SyncOutsideWasm {
    /// What the model is told about the tool.
    fn spec(&self) -> ToolSpec;
    /// Run with the model's arguments. The result goes back to the model as JSON.
    async fn call(
        &self,
        ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError>;

    /// How long a call may run before the assistant goes on without it. A tool that is
    /// known to be slow gives its own. The wait for an approval does not count.
    fn time_limit(&self) -> Duration {
        TOOL_TIME_LIMIT
    }

    /// Whether the tool is offered to a device with these capabilities. A tool
    /// that does not fit is not listed for the model, and a call to it is refused.
    fn fits_device(&self, _capabilities: &Capabilities) -> bool {
        true
    }

    /// Settle what a call is about before its approval is asked: a name becomes the id of
    /// what it means now. The approval shows and keeps the settled arguments, and they are
    /// what runs. An error is told to the model, and nothing is asked.
    async fn settle_arguments(
        &self,
        _ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        Ok(args)
    }

    /// The final text of a call, to read back in the approval prompt, for a tool
    /// that sends something out. `None`: the prompt only names the tool.
    fn approval_read_back(&self, _ctx: &ToolContext, _args: &serde_json::Value) -> Option<String> {
        None
    }

    /// Whether these arguments mean who is speaking, such as "my phone". Such a call runs
    /// only when it is certain who spoke.
    fn means_the_speaker(&self, _args: &serde_json::Value) -> bool {
        false
    }

    /// The tool runs as for a guest while it is not certain who spoke, such as another
    /// voice in a member's conversation. For a tool that gives a member more than a guest.
    fn runs_as_guest_when_unsure(&self) -> bool {
        false
    }

    /// The result holds text from outside the house, such as an email or copied
    /// text. Reading it marks the turn.
    fn result_comes_from_outside(&self) -> bool {
        false
    }

    /// The tool's rule for a turn that has read text from outside the house.
    /// `None`: the tool has none. A turn holds a call to a tool with a rule
    /// until it knows whether the calls of the same batch read outside text.
    fn marked_turn_rule(&self) -> Option<&dyn MarkedTurnRule> {
        None
    }

    /// The tool belongs to the system, not to a module: every assistant has it.
    fn belongs_to_system(&self) -> bool {
        false
    }
}
