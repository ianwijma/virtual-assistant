//! A card on which a person can choose or enter something always has a button that
//! sends it. When the model leaves the button out, the server adds one: "Done".

use std::collections::HashSet;

use serde_json::{Value, json};

use super::type_check::binding_path;

/// What the added button says, and the name of its action.
const DONE_WORD: &str = "Done";
pub(super) const DONE_ACTION: &str = "done";

const BASIC_CATALOGUE_ID: &str = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

/// The properties in which an input keeps what a person chooses or enters.
const ENTERED_PROPERTIES: [&str; 2] = ["value", "choice"];

/// Whether a person can enter something in it. An input that is not bound to the
/// card's data is switched off on the device.
fn takes_entry(component: &Value) -> bool {
    ENTERED_PROPERTIES
        .iter()
        .any(|property| binding_path(&component[property]).is_some())
}

fn sends_answer(component: &Value) -> bool {
    component["action"]["event"]["name"].is_string()
}

/// The components a component draws, without the trigger of a modal: whatever button is
/// in that opens the modal, and sends nothing.
fn drawn_outside_triggers(component: &Value) -> Vec<&str> {
    let children = &component["children"];
    let tabs = component["tabs"].as_array().into_iter().flatten();
    children
        .as_array()
        .into_iter()
        .flatten()
        .chain([
            &children["componentId"],
            &component["child"],
            &component["content"],
        ])
        .chain(tabs.map(|tab| &tab["child"]))
        .filter_map(Value::as_str)
        .collect()
}

/// Whether a button on the card sends what is entered.
fn has_way_to_send(components: &[Value]) -> bool {
    let mut seen = HashSet::new();
    let mut to_see = vec!["root"];
    while let Some(id) = to_see.pop() {
        if !seen.insert(id) {
            continue;
        }
        let Some(component) = components.iter().find(|component| component["id"] == id) else {
            continue;
        };
        if sends_answer(component) {
            return true;
        }
        to_see.extend(drawn_outside_triggers(component));
    }
    false
}

/// An id that no component has yet.
fn free_id(components: &[Value], wanted: &str) -> String {
    let mut id = wanted.to_string();
    while components.iter().any(|component| component["id"] == *id) {
        id.push('_');
    }
    id
}

/// Put a Done button under the card's content when a person can enter something on
/// it and nothing on it sends that. `message` creates the card, and its tree is whole.
pub(super) fn add_way_to_send(message: &mut Value) {
    let Some(components) = message["createSurface"]["components"].as_array_mut() else {
        return;
    };
    if !components.iter().any(takes_entry) || has_way_to_send(components) {
        return;
    }
    let button_id = free_id(components, "done_button");
    let word_id = free_id(components, "done_word");
    let content_id = free_id(components, "content");
    let Some(root) = components
        .iter_mut()
        .find(|component| component["id"] == "root")
    else {
        return;
    };
    // The root keeps its place: nothing else names it. What it was goes under a
    // column, with the button below it.
    let mut content = std::mem::replace(
        root,
        json!({
            "id": "root",
            "component": "Column",
            "@catalogId": BASIC_CATALOGUE_ID,
            "children": [content_id, button_id],
        }),
    );
    // A `Card` as the root is the card itself. Under the column it would be drawn as
    // a box in the card, so its child takes its place.
    let inner = (content["component"] == "Card")
        .then(|| content["child"].as_str().map(str::to_string))
        .flatten();
    match inner {
        Some(child) => root["children"][0] = json!(child),
        None => {
            content["id"] = json!(content_id);
            components.push(content);
        }
    }
    components.push(json!({
        "id": button_id,
        "component": "Button",
        "@catalogId": BASIC_CATALOGUE_ID,
        "child": word_id,
        "variant": "primary",
        "action": { "event": { "name": DONE_ACTION } },
    }));
    components.push(json!({
        "id": word_id,
        "component": "Text",
        "@catalogId": BASIC_CATALOGUE_ID,
        "text": DONE_WORD,
    }));
}
