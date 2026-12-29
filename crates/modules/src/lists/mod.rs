//! The module `lists`: tools that make, read and rename lists, tick, edit, remove and put
//! back their items, share a list with a person, and remember a note. Adding an item stays
//! with `lists.add_item` in the base tools.

use std::sync::Arc;

use heem_core::approvals::ApprovalKind;
use heem_core::lists::{ListEditor, SharePerson, kind_name, parse_kind};
use heem_core::ports::PortError;
use heem_core::ports::lists::{ListItem, ListKind, ListSummary};
use heem_core::ports::permission::{Owner, Risk};
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use serde_json::{Value, json};

/// The tools of the module.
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
        Arc::new(RemoveItem {
            lists: lists.clone(),
        }),
        Arc::new(PutBackItem {
            lists: lists.clone(),
        }),
        Arc::new(RenameList {
            lists: lists.clone(),
        }),
        Arc::new(ShareList {
            lists: lists.clone(),
        }),
        Arc::new(StopSharingList {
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

/// How a tool names a list or an item: by its id, or by its name or text. Never both,
/// and an id never matches a name.
enum Named<'a> {
    Id(&'a str),
    Text(&'a str),
}

/// Exactly one of the arguments `id_arg` and `text_arg_name` must be given.
fn named<'a>(args: &'a Value, id_arg: &str, text_arg_name: &str) -> Result<Named<'a>, PortError> {
    match (args[id_arg].as_str(), args[text_arg_name].as_str()) {
        (Some(id), None) => Ok(Named::Id(id)),
        (None, Some(text)) => Ok(Named::Text(text)),
        (Some(_), Some(_)) => Err(PortError::other(format!(
            "give either `{id_arg}` or `{text_arg_name}`, not both"
        ))),
        (None, None) => Err(PortError::other(format!(
            "give `{id_arg}` or `{text_arg_name}`"
        ))),
    }
}

/// Whether two names or texts are the same, ignoring case and the spaces around them.
fn same_text(one: &str, other: &str) -> bool {
    one.trim().to_lowercase() == other.trim().to_lowercase()
}

/// The list with this id, or the one with this name, ignoring case. The error names the
/// lists, for the model.
async fn find_list(
    lists: &Arc<dyn ListEditor>,
    ctx: &ToolContext,
    wanted: Named<'_>,
) -> Result<ListSummary, PortError> {
    let all = lists.lists(&ctx.actor).await?;
    let name = match wanted {
        Named::Id(id) => {
            return all
                .iter()
                .find(|list| list.id.0 == id)
                .cloned()
                .ok_or_else(|| {
                    let ids: Vec<&str> = all.iter().map(|list| list.id.0.as_str()).collect();
                    PortError::not_found(format!(
                        "there is no list with the id {id}; the ids are: {}",
                        ids.join(", ")
                    ))
                });
        }
        Named::Text(name) => name,
    };
    let matching: Vec<&ListSummary> = all
        .iter()
        .filter(|list| same_text(&list.name, name))
        .collect();
    match matching.as_slice() {
        [list] => Ok((*list).clone()),
        [_, _, ..] => {
            let candidates: Vec<String> = matching
                .iter()
                .map(|list| {
                    let owner = match &list.owner {
                        Owner::Household => "household",
                        Owner::Person(person) if ctx.actor.person.as_ref() == Some(person) => {
                            "private"
                        }
                        Owner::Person(_) => "shared by somebody else",
                    };
                    format!("{} ({}, {owner})", list.id.0, list.name)
                })
                .collect();
            Err(PortError::other(format!(
                "there are {} lists called {name}: {}; say which one with `list_id`",
                matching.len(),
                candidates.join(", ")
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

/// The item of `list` with this id, or the one with this text, ignoring case. The error
/// names the items, for the model.
fn find_item<'a>(
    list: &ListSummary,
    items: &'a [ListItem],
    wanted: Named<'_>,
) -> Result<&'a ListItem, PortError> {
    let wanted = match wanted {
        Named::Id(id) => {
            return items.iter().find(|item| item.id == id).ok_or_else(|| {
                let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
                PortError::not_found(format!(
                    "there is no item with the id {id} in {}; the ids are: {}",
                    list.name,
                    ids.join(", ")
                ))
            });
        }
        Named::Text(text) => text,
    };
    let by_text: Vec<&ListItem> = items
        .iter()
        .filter(|item| same_text(&item.text, wanted))
        .collect();
    match by_text.as_slice() {
        [item] => Ok(item),
        [_, _, ..] => {
            let candidates: Vec<String> = by_text
                .iter()
                .map(|item| {
                    let state = if item.done { "ticked" } else { "not ticked" };
                    format!("{} ({}, {state})", item.id, item.text)
                })
                .collect();
            Err(PortError::other(format!(
                "there are {} items called {wanted} in {}: {}; say which one with `item_id`",
                by_text.len(),
                list.name,
                candidates.join(", ")
            )))
        }
        [] => {
            let texts: Vec<&str> = items.iter().map(|item| item.text.as_str()).collect();
            Err(PortError::not_found(format!(
                "there is no item {wanted} in {}; the items are: {}",
                list.name,
                texts.join(", ")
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
        let private = args["private"].as_bool() == Some(true);
        let owner = match (&ctx.actor.person, private) {
            (Some(person), true) => Owner::Person(person.clone()),
            _ => Owner::Household,
        };
        let list = self
            .lists
            .create_list(&ctx.actor, name, kind, owner)
            .await?;
        let mut result = json!({
            "list_id": list.id.0, "list": list.name, "kind": kind_name(list.kind)
        });
        if private && ctx.actor.person.is_none() {
            result["notice"] = json!(
                "I made this as a household list that everyone sees, because I do not know who you are."
            );
        }
        Ok(result)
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
            "Read a list: its items and which are ticked. Name the list by `list_id` or by `list_name`, not both.",
            json!({
                "type": "object",
                "properties": {
                    "list_id": { "type": "string", "description": "The list's id." },
                    "list_name": { "type": "string", "description": "The list's name." }
                }
            }),
            Risk::Read,
        )
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let list = find_list(&self.lists, ctx, named(&args, "list_id", "list_name")?).await?;
        let items = self.lists.items(&ctx.actor, &list.id).await?;
        let items: Vec<Value> = items
            .iter()
            .map(|item| json!({ "text": item.text, "ticked": item.done }))
            .collect();
        Ok(json!({
            "list_id": list.id.0, "list": list.name, "kind": kind_name(list.kind), "items": items
        }))
    }
}

/// `lists.change_item`: tick, untick or reword an item, found by its id or its text.
struct ChangeItem {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for ChangeItem {
    fn spec(&self) -> ToolSpec {
        spec(
            "lists.change_item",
            "Tick or untick an item of a list, or change its text. Name the list by `list_id` or `list_name`, and the item by `item_id` or `item_text`, never both of a pair.",
            json!({
                "type": "object",
                "properties": {
                    "list_id": { "type": "string", "description": "The list's id." },
                    "list_name": { "type": "string", "description": "The list's name." },
                    "item_id": { "type": "string", "description": "The item's id." },
                    "item_text": { "type": "string", "description": "The item's text now." },
                    "ticked": { "type": "boolean" },
                    "new_text": { "type": "string", "description": "The new text of the item." }
                }
            }),
            Risk::Change,
        )
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let list = find_list(&self.lists, ctx, named(&args, "list_id", "list_name")?).await?;
        let wanted = named(&args, "item_id", "item_text")?;
        let items = self.lists.items(&ctx.actor, &list.id).await?;
        let item = find_item(&list, &items, wanted)?;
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
        Ok(json!({
            "list_id": list.id.0, "list": list.name, "text": changed.text, "ticked": changed.done
        }))
    }
}

/// Why nothing was removed, told so that the model asks the person and does not try the
/// next best item by itself.
fn nothing_removed(error: PortError) -> PortError {
    PortError::new(
        error.kind,
        format!(
            "nothing is removed: {}. Ask the person which one they mean, and remove nothing before they answer",
            error.message
        ),
    )
}

/// `lists.remove_item`: take an item off a list. Only the item's own text removes it;
/// anything else is asked about first.
struct RemoveItem {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for RemoveItem {
    fn spec(&self) -> ToolSpec {
        spec(
            "lists.remove_item",
            "Remove an item from a list. Pass the item as the person said it. When nothing is removed because no item or more than one fits, ask the person which one they mean before you try again. Afterwards say which item you removed; `lists.put_back_item` undoes it. Name the list by `list_id` or `list_name`, and the item by `item_id` or `item_text`, never both of a pair.",
            json!({
                "type": "object",
                "properties": {
                    "list_id": { "type": "string", "description": "The list's id." },
                    "list_name": { "type": "string", "description": "The list's name." },
                    "item_id": { "type": "string", "description": "The item's id." },
                    "item_text": { "type": "string", "description": "The item, as the person said it." }
                }
            }),
            Risk::Change,
        )
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let list = find_list(&self.lists, ctx, named(&args, "list_id", "list_name")?)
            .await
            .map_err(nothing_removed)?;
        let wanted = named(&args, "item_id", "item_text")?;
        let items = self.lists.items(&ctx.actor, &list.id).await?;
        let item = find_item(&list, &items, wanted).map_err(nothing_removed)?;
        let removed = self
            .lists
            .remove_item(&ctx.actor, &list.id, &item.id)
            .await?;
        let left = items
            .iter()
            .filter(|other| other.id != item.id && same_text(&other.text, &item.text))
            .count();
        Ok(json!({
            "list_id": list.id.0, "list": list.name,
            "removed_text": removed.text, "was_ticked": removed.done, "same_text_left": left
        }))
    }
}

/// `lists.put_back_item`: undo a removal. The item comes back at the end of the list, with
/// the tick it had. What it was stands in the result of the removal, in the conversation.
struct PutBackItem {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for PutBackItem {
    fn spec(&self) -> ToolSpec {
        spec(
            "lists.put_back_item",
            "Put back an item you removed in this conversation, when the person says it was wrong. Take the values from the result of `lists.remove_item`. The item comes back at the end of the list.",
            json!({
                "type": "object",
                "properties": {
                    "list_id": { "type": "string", "description": "The `list_id` of the removal." },
                    "removed_text": { "type": "string", "description": "The `removed_text` of the removal." },
                    "was_ticked": { "type": "boolean", "description": "The `was_ticked` of the removal." },
                    "same_text_left": { "type": "integer", "description": "The `same_text_left` of the removal." }
                },
                "required": ["list_id", "removed_text", "was_ticked", "same_text_left"]
            }),
            Risk::Change,
        )
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let list = find_list(&self.lists, ctx, Named::Id(text_arg(&args, "list_id")?)).await?;
        let text = text_arg(&args, "removed_text")?;
        // More of them than the removal left: it is back already.
        let left = args["same_text_left"].as_u64().unwrap_or(0);
        let items = self.lists.items(&ctx.actor, &list.id).await?;
        let now = items.iter().filter(|item| same_text(&item.text, text));
        if now.count() as u64 > left {
            return Ok(json!({
                "list_id": list.id.0, "list": list.name, "text": text,
                "notice": "It is on the list already, so nothing was added."
            }));
        }
        let item = self.lists.add_item(&ctx.actor, &list.id, text).await?;
        let mut result = json!({
            "list_id": list.id.0, "list": list.name, "text": item.text, "ticked": false
        });
        if args["was_ticked"].as_bool() == Some(true) {
            let ticked = self
                .lists
                .change_item(&ctx.actor, &list.id, &item.id, None, Some(true))
                .await;
            match ticked {
                Ok(_) => result["ticked"] = json!(true),
                Err(_) => result["notice"] = json!("It is put back, but without its tick."),
            }
        }
        Ok(result)
    }
}

/// `lists.rename_list`: give a list a new name.
struct RenameList {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for RenameList {
    fn spec(&self) -> ToolSpec {
        spec(
            "lists.rename_list",
            "Give a list a new name. Name the list by `list_id` or by `list_name`, not both.",
            json!({
                "type": "object",
                "properties": {
                    "list_id": { "type": "string", "description": "The list's id." },
                    "list_name": { "type": "string", "description": "The list's name now." },
                    "new_name": { "type": "string", "description": "The new name." }
                },
                "required": ["new_name"]
            }),
            Risk::Change,
        )
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let new_name = text_arg(&args, "new_name")?;
        let list = find_list(&self.lists, ctx, named(&args, "list_id", "list_name")?).await?;
        let renamed = self
            .lists
            .rename_list(&ctx.actor, &list.id, new_name)
            .await?;
        Ok(json!({
            "list_id": renamed.id.0, "old_name": list.name, "list": renamed.name
        }))
    }
}

/// The private list of the person asking with this name, and the person of the household
/// with the other name. A name that two share finds neither. `list_id` tells two lists
/// with one name apart; the name must be that list's all the same, since it is what the
/// person approved.
async fn list_and_person(
    lists: &Arc<dyn ListEditor>,
    ctx: &ToolContext,
    args: &Value,
) -> Result<(ListSummary, SharePerson), PortError> {
    let Some(speaker) = &ctx.actor.person else {
        return Err(PortError::refused(
            "only a person the assistant recognises may share a list",
        ));
    };
    let list_name = text_arg(args, "list_name")?;
    let own = Owner::Person(speaker.clone());
    let named: Vec<ListSummary> = lists
        .lists(&ctx.actor)
        .await?
        .into_iter()
        .filter(|list| same_text(&list.name, list_name))
        .filter(|list| args["list_id"].as_str().is_none_or(|id| list.id.0 == id))
        .collect();
    let mine: Vec<&ListSummary> = named.iter().filter(|list| list.owner == own).collect();
    let list = match mine.as_slice() {
        [list] => (*list).clone(),
        [_, _, ..] => {
            let ids: Vec<&str> = mine.iter().map(|list| list.id.0.as_str()).collect();
            return Err(PortError::other(format!(
                "the person has {} private lists called {list_name}: {}; ask which one, and \
                 name it with `list_id` as well",
                mine.len(),
                ids.join(", ")
            )));
        }
        [] if named.iter().any(|list| list.owner == Owner::Household) => {
            return Err(PortError::refused(format!(
                "{list_name} is a list of the household: everybody has it already"
            )));
        }
        [] if !named.is_empty() => {
            return Err(PortError::refused(format!(
                "{list_name} belongs to somebody else: only its owner may share it"
            )));
        }
        [] => {
            return Err(PortError::not_found(format!(
                "the person has no list called {list_name}"
            )));
        }
    };
    let person_name = text_arg(args, "person_name")?;
    let people = lists.share_people(&ctx.actor).await?;
    let mut matching = people
        .iter()
        .filter(|person| !person.name.is_empty() && same_text(&person.name, person_name));
    match (matching.next(), matching.next()) {
        (Some(person), None) => Ok((list, person.clone())),
        (Some(_), Some(_)) => Err(PortError::other(format!(
            "two people in the household are called {person_name}, so nothing is changed: \
             the person can choose the right one under Share in the menu of the list"
        ))),
        (None, _) => {
            let names: Vec<&str> = people
                .iter()
                .map(|person| person.name.as_str())
                .filter(|name| !name.is_empty())
                .collect();
            Err(PortError::not_found(format!(
                "nobody else in the household is called {person_name}; the others are: {}",
                names.join(", ")
            )))
        }
    }
}

/// `lists.share_list`: share a private list with one person, after an approval.
struct ShareList {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for ShareList {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            // It shows something private to another person: its owner says yes first.
            approval: Some(ApprovalKind::Personal),
            ..spec(
                "lists.share_list",
                "Share a private list of the person you are talking to with one other person of the household, or change what that person may do with it. The person is asked to approve it first.",
                json!({
                    "type": "object",
                    "properties": {
                        "list_name": { "type": "string", "description": "The list's name." },
                        "list_id": { "type": "string", "description": "The list's id. Only when the person has two lists with this name." },
                        "person_name": { "type": "string", "description": "The name of the person it is shared with." },
                        "person_id": { "type": "string", "description": "Leave this out: it is filled in from the name." },
                        "may_change": { "type": "boolean", "default": true, "description": "They may also change the items. False: they can only look." }
                    },
                    "required": ["list_name", "person_name"]
                }),
                Risk::Change,
            )
        }
    }

    fn means_the_speaker(&self, _args: &Value) -> bool {
        true
    }

    /// The names become the ids of the list and the person they mean now, so a name that
    /// changes hands before the answer shares nothing with somebody else.
    async fn settle_arguments(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let (list, person) = list_and_person(&self.lists, ctx, &args).await?;
        Ok(json!({
            "list_id": list.id.0, "list_name": list.name,
            "person_id": person.person.0, "person_name": person.name,
            "may_change": args["may_change"].as_bool().unwrap_or(true)
        }))
    }

    fn approval_read_back(&self, _ctx: &ToolContext, args: &Value) -> Option<String> {
        // On one line, so that no name can pass for a line of the approval.
        let name = |arg: &str| {
            let words: Vec<&str> = args[arg].as_str()?.split_whitespace().collect();
            Some(words.join(" "))
        };
        let (list, person) = (name("list_name")?, name("person_name")?);
        let may = if args["may_change"].as_bool() == Some(false) {
            "can look at it"
        } else {
            "can change what is on it"
        };
        Some(format!(
            "Share the list “{list}” with {person}. {person} {may}."
        ))
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        // By the approved ids alone, looked up again: the list may have moved, and the
        // person may have left, since the approval was asked.
        let (list_id, person_id) = (text_arg(&args, "list_id")?, text_arg(&args, "person_id")?);
        let list = self
            .lists
            .lists(&ctx.actor)
            .await?
            .into_iter()
            .find(|list| list.id.0 == list_id)
            .ok_or_else(|| PortError::not_found("the person does not have that list any more"))?;
        let person = self
            .lists
            .share_people(&ctx.actor)
            .await?
            .into_iter()
            .find(|person| person.person.0 == person_id)
            .ok_or_else(|| PortError::not_found("that person is not in the household any more"))?;
        let may_change = args["may_change"].as_bool().unwrap_or(true);
        self.lists
            .share_list(&ctx.actor, &list.id, &person.person, may_change)
            .await?;
        Ok(json!({
            "list_id": list.id.0, "list": list.name, "shared_with": person.name,
            "may_change": may_change
        }))
    }
}

/// `lists.stop_sharing_list`: take one person off a private list. It shows nobody
/// anything, so it needs no approval.
struct StopSharingList {
    lists: Arc<dyn ListEditor>,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for StopSharingList {
    fn spec(&self) -> ToolSpec {
        spec(
            "lists.stop_sharing_list",
            "Stop sharing a private list of the person you are talking to with one other person.",
            json!({
                "type": "object",
                "properties": {
                    "list_name": { "type": "string", "description": "The list's name." },
                    "list_id": { "type": "string", "description": "The list's id. Only when the person has two lists with this name." },
                    "person_name": { "type": "string", "description": "The name of the person it is shared with." }
                },
                "required": ["list_name", "person_name"]
            }),
            Risk::Change,
        )
    }

    fn means_the_speaker(&self, _args: &Value) -> bool {
        true
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let (list, person) = list_and_person(&self.lists, ctx, &args).await?;
        let ended = self
            .lists
            .end_list_share(&ctx.actor, &list.id, &person.person)
            .await?;
        let mut result = json!({
            "list_id": list.id.0, "list": list.name, "no_longer_shared_with": person.name
        });
        if !ended {
            result["notice"] = json!("It was not shared with them.");
        }
        Ok(result)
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
            "Remember something as a note of the person asking, for example a recipe or an idea. \
             Something about the person themselves goes to `about_person.remember`.",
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
        let mut result = json!({ "list_id": list.id.0, "note": list.name, "lines": lines });
        if ctx.actor.person.is_none() {
            result["notice"] = json!(
                "I made this as a household list that everyone sees, because I do not know who you are."
            );
        }
        Ok(result)
    }
}
