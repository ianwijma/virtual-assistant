//! Who calls a tool, and what comes of the call.

use std::collections::BTreeSet;

use heem_core::approvals::ApprovalKind;
use heem_core::ports::permission::Actor;
use heem_protocol::ids::AssistantId;
use heem_protocol::session::Capabilities;
use serde_json::json;

/// Which modules an assistant has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantModules {
    /// Every module.
    All,
    /// Only these modules.
    Named(BTreeSet<String>),
}

impl AssistantModules {
    /// The assistant has this module.
    pub fn contains(&self, module: &str) -> bool {
        match self {
            Self::All => true,
            Self::Named(names) => names.contains(module),
        }
    }
}

/// Who asks for a tool, and through which assistant.
#[derive(Clone, Debug, PartialEq)]
pub struct Caller {
    /// Who is acting. No person means a guest.
    pub actor: Actor,
    /// The assistant that asks.
    pub assistant: AssistantId,
    /// The modules the assistant has.
    pub assistant_modules: AssistantModules,
    /// The assistant's "guest" setting: it serves guests.
    pub guest_assistant: bool,
    /// What the device can do.
    pub capabilities: Capabilities,
    /// Whether the actor is certainly who spoke this turn. When not, a call that means
    /// the speaker, such as "my phone", does not run.
    pub speaker_is_known: bool,
    /// The turn has read text from outside the house, so it is marked.
    pub turn_read_outside: bool,
}

/// What came of a tool call.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolOutcome {
    /// The tool ran and gave this result.
    Done(serde_json::Value),
    /// A check said no.
    Refused {
        /// Why, in one line.
        reason: String,
    },
    /// The tool is unknown, or it gave an error.
    Failed {
        /// What went wrong, in one line.
        reason: String,
    },
    /// The tool ran longer than it may, and is no longer waited for.
    TimedOut {
        /// The tool does something that lasts: it can have happened.
        may_have_happened: bool,
    },
    /// The tool needs an approval of this kind first, and it did not run.
    NeedsApproval {
        /// The kind of approval the call needs.
        kind: ApprovalKind,
        /// Whether the tool touches admin matters, as its spec says.
        touches_admin_matters: bool,
        /// The arguments as the tool will use them, defaults written in: what
        /// the approval shows.
        arguments: serde_json::Value,
    },
}

impl ToolOutcome {
    /// What the model reads: the result, or `{"error": reason}`.
    pub fn for_model(&self) -> serde_json::Value {
        match self {
            Self::Done(value) => value.clone(),
            Self::Refused { reason } | Self::Failed { reason } => json!({ "error": reason }),
            Self::TimedOut {
                may_have_happened: true,
            } => json!({ "error": "the tool took too long. It may have happened, or not. Do not \
                do it again: say that it is not certain, so the person can check" }),
            Self::TimedOut {
                may_have_happened: false,
            } => {
                json!({ "error": "the tool took too long and was stopped: say so in a few words" })
            }
            Self::NeedsApproval { .. } => json!({ "approval": "asked" }),
        }
    }

    /// The outcome of a call to a tool that ran out of time earlier in the same turn. It is
    /// not started again: what it does may have happened, and the person waited already.
    pub fn not_started_again() -> Self {
        Self::Failed {
            reason: "not done: this tool took too long before in this turn, and is not tried \
                     again. Answer the person in words"
                .to_string(),
        }
    }
}
