//! The module `lists`: tools that make lists, read them, tick and edit their items, and
//! remember a note. Adding an item stays with `lists.add_item` in the base tools.

use std::sync::Arc;

use heem_core::lists::{ListEditor, kind_name, parse_kind};
use heem_core::ports::PortError;
use heem_core::ports::lists::{ListKind, ListSummary};
use heem_core::ports::permission::{Owner, Risk};
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use serde_json::{Value, json};

/// The tools of the module: make a list, read one, change an item, remember a note.
pub fn tools(lists: Arc<dyn ListEditor>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(CreateList {
            lists: lists.clone(),
        }),
        Arc::new(ReadList {
            lists: lists.clone(),
        }),
        Arc::new(ChangeItem {
            lists: lists.clone(),
        }),
        Arc::new(Remember { lists }),
    ]
}

fn spec(name: &str, description: &str, parameters: Value, risk: Risk) -> ToolSpec {
    ToolSpec {
        name: name.to_string(),
        module: "lists".to_string(),
        description: description.to_string(),
        parameters,
        risk,
        approval: None,
        touches_admin_matters: false,
    }
}

fn text_arg<'a>(args: &'a Value, name: &str) -> Result<&'a str, PortError> {
    args[name]
        .as_str()
        .ok_or_else(|| PortError::other(format!("the argument `{name}` is missing")))
}

/// The list with this name, ignoring case. The error names the lists, for the model.
async fn find_list(
    lists: &Arc<dyn ListEditor>,
    ctx: &ToolContext,
    name: &str,
) -> Result<ListSummary, PortError> {
    let all = lists.lists(&ctx.actor).await?;
    let matching: Vec<&ListSummary> = all
        .iter()
        .filter(|list| list.name.eq_ignore_ascii_case(name))
        .collect();
    match matching.as_slice() {
        [list] => Ok((*list).clone()),
        [_, _, ..] => {
            let owners: Vec<&str> = matching
                .iter()
                .map(|list| match list.owner {
                    Owner::Household => "household",
                    Owner::Person(_) => "private",
                })
                .collect();
            Err(PortError::other(format!(
                "there are {} lists called {name} ({}); say which one",
                matching.len(),
                owners.join(", ")
            )))
        }
        [] => {
            let names: Vec<&str> = all.iter().map(|list| list.name.as_str()).collect();
            Err(PortError::not_found(format!(
                "there is no list called {name}; the lists are: {}",
                names.join(", ")
            )))
        }
    }
}

/// `lists.create_list`: make a checklist or a note.
struct CreateList {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for CreateList {
    fn spec(&self) -> ToolSpec {
        spec(
            "lists.create_list",
            "Make a new list: a checklist (the default) or a note. A private list is only for the person asking.",
            json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "The name of the list." },
                    "kind": { "type": "string", "enum": ["checklist", "note"] },
                    "private": { "type": "boolean", "description": "Only for the person asking." }
                },
                "required": ["name"]
            }),
            Risk::Change,
        )
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let name = text_arg(&args, "name")?;
        let kind = match args["kind"].as_str() {
            None => ListKind::Checklist,
            Some(text) => parse_kind(text)
                .ok_or_else(|| PortError::other("the kind is `checklist` or `note`"))?,
        };
        let owner = match (&ctx.actor.person, args["private"].as_bool()) {
            (Some(person), Some(true)) => Owner::Person(person.clone()),
            (None, Some(true)) => {
                return Err(PortError::refused(
                    "I do not know who you are, so I cannot make a private list",
                ));
            }
            _ => Owner::Household,
        };
        let list = self
            .lists
            .create_list(&ctx.actor, name, kind, owner)
            .await?;
        Ok(json!({ "list": list.name, "kind": kind_name(list.kind) }))
    }
}

/// `lists.read_list`: the items of a list with their ticks.
struct ReadList {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for ReadList {
    fn spec(&self) -> ToolSpec {
        spec(
            "lists.read_list",
            "Read a list: its items and which are ticked.",
            json!({
                "type": "object",
                "properties": {
                    "list": { "type": "string", "description": "The name of the list." }
                },
                "required": ["list"]
            }),
            Risk::Read,
        )
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let list = find_list(&self.lists, ctx, text_arg(&args, "list")?).await?;
        let items = self.lists.items(&ctx.actor, &list.id).await?;
        let items: Vec<Value> = items
            .iter()
            .map(|item| json!({ "text": item.text, "ticked": item.done }))
            .collect();
        Ok(json!({ "list": list.name, "kind": kind_name(list.kind), "items": items }))
    }
}

/// `lists.change_item`: tick, untick or reword an item, found by its text.
struct ChangeItem {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for ChangeItem {
    fn spec(&self) -> ToolSpec {
        spec(
            "lists.change_item",
            "Tick or untick an item of a list, or change its text. The item is found by its text.",
            json!({
                "type": "object",
                "properties": {
                    "list": { "type": "string", "description": "The name of the list." },
                    "item_text": { "type": "string", "description": "The text of the item now." },
                    "ticked": { "type": "boolean" },
                    "new_text": { "type": "string", "description": "The new text of the item." }
                },
                "required": ["list", "item_text"]
            }),
            Risk::Change,
        )
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let list = find_list(&self.lists, ctx, text_arg(&args, "list")?).await?;
        let wanted = text_arg(&args, "item_text")?;
        let items = self.lists.items(&ctx.actor, &list.id).await?;
        let item = items
            .iter()
            .find(|item| item.text.eq_ignore_ascii_case(wanted))
            .ok_or_else(|| {
                let texts: Vec<&str> = items.iter().map(|item| item.text.as_str()).collect();
                PortError::not_found(format!(
                    "there is no item {wanted} in {}; the items are: {}",
                    list.name,
                    texts.join(", ")
                ))
            })?;
        let changed = self
            .lists
            .change_item(
                &ctx.actor,
                &list.id,
                &item.id,
                args["new_text"].as_str(),
                args["ticked"].as_bool(),
            )
            .await?;
        Ok(json!({ "list": list.name, "text": changed.text, "ticked": changed.done }))
    }
}

/// `lists.remember`: keep a text as a private note, one line per item.
struct Remember {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for Remember {
    fn spec(&self) -> ToolSpec {
        spec(
            "lists.remember",
            "Remember something as a note of the person asking, for example a recipe or an idea.",
            json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "The title of the note." },
                    "text": { "type": "string", "description": "What to remember, one line per item." }
                },
                "required": ["title", "text"]
            }),
            Risk::Change,
        )
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let title = text_arg(&args, "title")?;
        let text = text_arg(&args, "text")?;
        let owner = match &ctx.actor.person {
            Some(person) => Owner::Person(person.clone()),
            None => Owner::Household,
        };
        let list = self
            .lists
            .create_list(&ctx.actor, title, ListKind::Note, owner)
            .await?;
        let mut lines = 0;
        for line in text.lines() {
            self.lists.add_item(&ctx.actor, &list.id, line).await?;
            lines += 1;
        }
        Ok(json!({ "note": list.name, "lines": lines }))
    }
}
