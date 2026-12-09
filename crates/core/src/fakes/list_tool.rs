use std::sync::{Arc, Mutex};

use serde_json::json;

use crate::ports::PortError;
use crate::ports::lists::Lists;
use crate::ports::permission::Risk;
use crate::ports::tool::{Tool, ToolContext, ToolSpec};

/// The tool `lists.add_item`, built on the [`Lists`] port.
///
/// It takes a list name and a text. It finds the list by name, ignoring upper and
/// lower case. When no list has that name, it gives an error the model can say.
pub struct ListTool {
    lists: Arc<dyn Lists>,
    calls: Mutex<Vec<serde_json::Value>>,
}

impl ListTool {
    /// A tool that adds items to these lists.
    pub fn new(lists: Arc<dyn Lists>) -> Self {
        Self {
            lists,
            calls: Mutex::new(Vec::new()),
        }
    }

    /// The arguments of every call so far.
    pub fn calls(&self) -> Vec<serde_json::Value> {
        self.calls.lock().unwrap().clone()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for ListTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "lists.add_item".to_string(),
            module: "lists".to_string(),
            description: "Add an item to a list, for example the shopping list.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "list": { "type": "string", "description": "The name of the list." },
                    "text": { "type": "string", "description": "The item to add." }
                },
                "required": ["list", "text"]
            }),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        self.calls.lock().unwrap().push(args.clone());
        let name = args["list"]
            .as_str()
            .ok_or_else(|| PortError::other("the argument `list` is missing"))?;
        let text = args["text"]
            .as_str()
            .ok_or_else(|| PortError::other("the argument `text` is missing"))?;
        let lists = self.lists.lists(&ctx.actor).await?;
        let list = lists
            .iter()
            .find(|list| list.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| PortError::not_found(format!("there is no list called {name}")))?;
        let item = self.lists.add_item(&ctx.actor, &list.id, text).await?;
        Ok(json!({ "list": list.name, "item": item.id, "text": item.text }))
    }
}
