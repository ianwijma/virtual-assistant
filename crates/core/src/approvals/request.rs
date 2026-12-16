//! What is asked: the request, where it came from and the tool that waits.

use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};

use super::kinds::{ApprovalForm, ApprovalKind, Settlement};

/// Where an approval was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApprovalOrigin {
    /// In a conversation, on the device the person talks to.
    Conversation {
        /// The conversation's id.
        conversation_id: String,
        /// The device the person talks to.
        device: DeviceId,
    },
    /// From background work, such as a scheduled task.
    Background,
}

/// The tool call that runs once the approval is given.
#[derive(Clone, Debug, PartialEq)]
pub struct WaitingToolCall {
    /// The model's id for the call.
    pub call_id: String,
    /// The tool's name.
    pub tool_name: String,
    /// The arguments the model gave.
    pub arguments: serde_json::Value,
    /// What the tool does, the heading of the approval's view. `None` when
    /// the tool reads the call back itself: then the prompt text says it all.
    pub tool_description: Option<String>,
    /// The name of the assistant that asked, as it was when it asked. Empty
    /// when it is not known: the view then says "The assistant asks".
    pub asking_assistant_name: String,
}

/// A request for an approval, or a question, from an assistant.
#[derive(Clone, Debug, PartialEq)]
pub struct ApprovalRequest {
    /// The kind the tool states. The server may make it stricter.
    pub kind: ApprovalKind,
    /// The request touches devices, people, roles or server settings.
    pub touches_admin_matters: bool,
    /// An approval or a question.
    pub form: ApprovalForm,
    /// The person the request is for.
    pub for_person: PersonId,
    /// The assistant that asks.
    pub asked_by_assistant: AssistantId,
    /// Where it was asked.
    pub origin: ApprovalOrigin,
    /// What is asked, in words.
    pub prompt_text: String,
    /// The time by which an answer is needed. None means it never expires.
    pub answer_needed_by: Option<Timestamp>,
    /// The tool that runs when approved. A plain question has none.
    pub waiting_tool_call: Option<WaitingToolCall>,
}

/// An approval that has ended, as the new turn is told.
#[derive(Clone, Debug, PartialEq)]
pub struct SettledApproval {
    /// The approval's id.
    pub approval_id: String,
    /// What was asked.
    pub request: ApprovalRequest,
    /// How it ended.
    pub settlement: Settlement,
}
