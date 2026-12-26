//! Which tools a turn used, for the advanced line of the chat. They are told
//! only to the device of a person who has the advanced mode on.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use heem_core::ports::permission::Actor;
use heem_modules::Gateway;
use heem_protocol::ids::AssistantId;
use heem_protocol::voice::ToolsUsed;

use super::Conversations;
use crate::a2ui::SHOW_TOOL;

/// Whether who acts may be told now which tools were used.
pub type ToolsToldCheck = Box<dyn Fn(&Actor) -> bool + Send + Sync>;

/// The tools a turn used so far.
#[derive(Default)]
pub(super) struct UsedTools {
    screen_composed: bool,
    /// Each module once, in the order of its first use.
    module_names: Vec<String>,
}

/// The same, noted while the turn runs.
pub(super) type SharedUsedTools = Arc<Mutex<UsedTools>>;

/// Note a tool that did its work.
pub(super) fn note_tool(used: &SharedUsedTools, gateway: &Gateway, tool_name: &str) {
    let mut used = used.lock().unwrap_or_else(PoisonError::into_inner);
    if tool_name == SHOW_TOOL {
        used.screen_composed = true;
    } else if let Some(module_name) = gateway.module_of(tool_name)
        && !used.module_names.contains(&module_name)
    {
        used.module_names.push(module_name);
    }
}

/// The turns a vendor's tool runs, by conversation. Their tools run in the
/// tool server, which knows only the conversation. In memory, forgotten on
/// restart: a turn does not outlive one.
#[derive(Default)]
pub(super) struct VendorUsedTools(Mutex<HashMap<String, Weak<Mutex<UsedTools>>>>);

impl VendorUsedTools {
    /// A vendor's turn of this conversation starts.
    pub(super) fn follow(&self, conversation: &str, used: &SharedUsedTools) {
        let mut turns = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        turns.retain(|_, turn| turn.strong_count() > 0);
        turns.insert(conversation.to_string(), Arc::downgrade(used));
    }

    fn of(&self, conversation: &str) -> Option<SharedUsedTools> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(conversation)?
            .upgrade()
    }
}

impl Conversations {
    /// Who may be told which tools were used. Without one, nobody is. Set once;
    /// a second call changes nothing.
    pub fn set_tools_told_check(&self, check: ToolsToldCheck) {
        let _ = self.tools_told_check.set(check);
    }

    /// A tool did its work in a vendor's turn of this conversation.
    pub(crate) fn note_vendor_tool(&self, conversation: &str, tool_name: &str) {
        if let Some(used) = self.vendor_used_tools.of(conversation) {
            note_tool(&used, &self.gateway, tool_name);
        }
    }

    /// What the device is told of a turn's tools. `None` when none was used, or
    /// when who acts is not to be told.
    pub(super) fn tools_used_message(
        &self,
        actor: &Actor,
        assistant: Option<&AssistantId>,
        used: &SharedUsedTools,
    ) -> Option<ToolsUsed> {
        let (screen_composed, tool_module_names) = {
            let used = used.lock().unwrap_or_else(PoisonError::into_inner);
            (used.screen_composed, used.module_names.clone())
        };
        if !screen_composed && tool_module_names.is_empty() {
            return None;
        }
        self.tools_told_check.get()?(actor).then(|| ToolsUsed {
            assistant: assistant.cloned(),
            screen_composed,
            tool_module_names,
        })
    }
}
