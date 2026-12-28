//! Which tools a turn used, for the advanced line of the chat. They are told
//! only to the device of a person who has the advanced mode on.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use heem_core::ports::permission::Actor;
use heem_modules::ToolOutcome;
use heem_protocol::ids::AssistantId;
use heem_protocol::voice::ToolsUsed;

use super::Conversations;
use super::request_notes::TurnNotes;
use crate::a2ui::SHOW_TOOL;

/// Whether who acts may be told now which tools were used.
pub type ToolsToldCheck = Box<dyn Fn(&Actor) -> bool + Send + Sync>;

/// The tools one turn used, noted while it runs. A tool that did its work is
/// noted, also when the answer then failed.
#[derive(Default)]
pub struct UsedTools {
    names: Mutex<Names>,
    /// Where the calls are timed, for a turn that is in the request list.
    notes: Option<Arc<TurnNotes>>,
}

#[derive(Default)]
struct Names {
    screen_composed: bool,
    /// Each tool once, in the order of its first use.
    tool_names: Vec<String>,
}

impl UsedTools {
    /// The tools of a turn that is in the request list.
    pub(super) fn timed(notes: Arc<TurnNotes>) -> Arc<Self> {
        Arc::new(Self {
            names: Mutex::default(),
            notes: Some(notes),
        })
    }

    /// Run a call, and time it.
    pub(crate) async fn time(
        &self,
        tool_name: &str,
        call: impl Future<Output = ToolOutcome>,
    ) -> ToolOutcome {
        let Some(notes) = &self.notes else {
            return call.await;
        };
        let place = notes.call_started(tool_name);
        let outcome = call.await;
        notes.call_ended(place, &outcome);
        outcome
    }

    /// Note a tool that did its work.
    pub(crate) fn note(&self, tool_name: &str) {
        let mut names = self.names.lock().unwrap_or_else(PoisonError::into_inner);
        if tool_name == SHOW_TOOL {
            names.screen_composed = true;
        } else if !names.tool_names.iter().any(|name| name == tool_name) {
            names.tool_names.push(tool_name.to_string());
        }
    }

    /// What a device is told of them. `None` when none was used.
    pub(crate) fn message(&self, assistant: Option<&AssistantId>) -> Option<ToolsUsed> {
        let names = self.names.lock().unwrap_or_else(PoisonError::into_inner);
        (names.screen_composed || !names.tool_names.is_empty()).then(|| ToolsUsed {
            assistant: assistant.cloned(),
            screen_composed: names.screen_composed,
            tool_names: names.tool_names.clone(),
        })
    }
}

/// The tools that ran out of time in one turn. None of them is started again in it: what
/// it does may have happened, and a model that keeps trying would never come to an answer.
#[derive(Default)]
pub struct TimedOutTools(Mutex<BTreeSet<String>>);

impl TimedOutTools {
    /// Note how a call ended.
    pub(crate) fn note(&self, tool_name: &str, outcome: &ToolOutcome) {
        if matches!(outcome, ToolOutcome::TimedOut { .. }) {
            let mut names = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            names.insert(tool_name.to_string());
        }
    }

    /// The outcome of a call that is not to start. `None`: it may.
    pub(crate) fn refusal(&self, tool_name: &str) -> Option<ToolOutcome> {
        let names = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        names
            .contains(tool_name)
            .then(ToolOutcome::not_started_again)
    }
}

/// The turns a vendor's tool runs, by conversation: their tools run in the tool
/// server. In memory, forgotten on restart: a turn does not outlive one.
#[derive(Default)]
pub(super) struct VendorUsedTools(Mutex<HashMap<String, Weak<UsedTools>>>);

impl VendorUsedTools {
    /// A vendor's turn of this conversation starts.
    pub(super) fn follow(&self, conversation: &str, used: &Arc<UsedTools>) {
        let mut turns = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        turns.retain(|_, turn| turn.strong_count() > 0);
        turns.insert(conversation.to_string(), Arc::downgrade(used));
    }
}

impl Conversations {
    /// Who may be told which tools were used. Without one, nobody is. Set once;
    /// a second call changes nothing.
    pub fn set_tools_told_check(&self, check: ToolsToldCheck) {
        let _ = self.tools_told_check.set(check);
    }

    /// Whether who acts may be told now which tools were used.
    pub fn may_be_told_tools(&self, actor: &Actor) -> bool {
        self.tools_told_check
            .get()
            .is_some_and(|check| check(actor))
    }

    /// Where the tools of the vendor's turn that just started are noted. The
    /// tool server asks once for each turn, so that a call which ends after its
    /// turn is never named under the next answer.
    pub(crate) fn used_tools_of_vendor_turn(&self, conversation: &str) -> Option<Arc<UsedTools>> {
        self.vendor_used_tools
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(conversation)?
            .upgrade()
    }
}
