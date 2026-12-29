//! The modules that give the assistant its features, and the gateway every tool call passes.

use std::sync::Arc;

use heem_core::ports::lists::Lists;
use heem_core::ports::tool::Tool;

pub mod about_person;
pub mod add_list_item;
pub mod clipboard;
pub mod device;
pub mod feedback;
pub mod gateway;
pub mod help;
pub mod lists;
pub mod live_information;
pub mod media;
pub mod notifications;
pub mod timers;

pub use add_list_item::AddListItem;
pub use gateway::{AssistantModules, Caller, Gateway, ToolOutcome};

/// The tools of the first modules.
pub fn base_tools(lists: Arc<dyn Lists>) -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(AddListItem::new(lists))]
}
