//! What a card may load or open.
//!
//! An address must be `http` or `https`: checked here for what is written and
//! for the first value of a binding, and again by the client when it draws,
//! since a bound value can change. `openUrl` runs only as the function call of
//! an action; anywhere else it would run while the card is drawn.
//!
//! Whether a card uses addresses goes by the component and the function, never
//! by the value, so a turn that read outside text can refuse it.

use serde_json::Value;

use super::type_check::{CheckedComponents, Data, binding_path};

const OPEN_URL: &str = "openUrl";

const NOT_HERE: &str = "openUrl is allowed only as the action of a button.";

/// The properties of a component that hold an address.
fn address_properties(component: &str) -> &'static [&'static str] {
    match component {
        "Image" | "AudioPlayer" => &["url"],
        "Video" => &["url", "posterUrl"],
        _ => &[],
    }
}

/// Check one component as it is drawn with `data`.
pub(super) fn check_component(
    component: &Value,
    data: Data<'_>,
    checked: &mut CheckedComponents,
) -> Result<(), String> {
    let name = component["component"].as_str().unwrap_or_default();
    let properties = address_properties(name);
    checked.uses_addresses |= !properties.is_empty();
    for property in properties {
        check_address(&component[*property], data)?;
    }
    let Some(map) = component.as_object() else {
        return Ok(());
    };
    for (property, value) in map {
        let call = &value["functionCall"];
        if property == "action" && call["@call"] == OPEN_URL {
            checked.uses_addresses = true;
            check_address(&call["args"]["url"], data)?;
            refuse_open_url(&call["args"], checked)?;
        } else {
            refuse_open_url(value, checked)?;
        }
    }
    Ok(())
}

/// The data model holds values only, never a call.
pub(super) fn check_data(model: &Value, checked: &mut CheckedComponents) -> Result<(), String> {
    refuse_open_url(model, checked)
}

fn check_address(value: &Value, data: Data<'_>) -> Result<(), String> {
    let written = match binding_path(value) {
        Some(path) => data.first_value(path),
        None => Some(value),
    };
    let Some(address) = written.and_then(Value::as_str) else {
        return Ok(());
    };
    let start = address
        .get(..address.len().min(8))
        .unwrap_or(address)
        .to_ascii_lowercase();
    if start.starts_with("http://") || start.starts_with("https://") {
        Ok(())
    } else {
        Err("An address must start with http:// or https://.".to_string())
    }
}

/// Whether everything a `formatString` can run is known from what is written:
/// its value is a literal, and every `${...}` in it holds a plain path.
///
/// This rests on `@a2ui/web_core` 0.18.0: `formatString` is the one function of
/// the basic catalogue whose text is evaluated again
/// (`executeFormatString`, the only user of `ExpressionParser`). The parser
/// reads calls and quoted strings, with their escapes and nested `${...}`,
/// only inside `${...}`, and `\${` outside one is a literal. A path is made of
/// letters, digits, `_`, `/`, `.` and `-`, so it can call nothing, and what it
/// reads is put in as text. No spelling is searched for.
fn formats_only_paths(value: &Value) -> bool {
    let Some(text) = value.as_str() else {
        // A binding or a call: what it gives can hold `${...}` of its own.
        return false;
    };
    text.match_indices("${")
        .filter(|(at, _)| !text[..*at].ends_with('\\'))
        .all(|(at, _)| {
            text[at + 2..].split_once('}').is_some_and(|(held, _)| {
                held.trim()
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '/' | '.' | '-'))
            })
        })
}

/// Refuse a call of `openUrl` anywhere in a value, also one written inside a
/// text that is formatted while drawing, as in `${openUrl(url:'...')}`. A
/// `formatString` whose calls cannot all be told from here counts as using
/// addresses.
fn refuse_open_url(value: &Value, checked: &mut CheckedComponents) -> Result<(), String> {
    let found = match value {
        Value::String(text) => text.contains("${") && text.contains(OPEN_URL),
        Value::Array(list) => {
            return list
                .iter()
                .try_for_each(|entry| refuse_open_url(entry, checked));
        }
        Value::Object(map) => {
            if map.get("@call").is_some_and(|call| call == "formatString") {
                checked.uses_addresses |= !formats_only_paths(&value["args"]["value"]);
            }
            if map.get("@call").is_none_or(|call| call != OPEN_URL) {
                return map
                    .values()
                    .try_for_each(|entry| refuse_open_url(entry, checked));
            }
            true
        }
        _ => false,
    };
    if found {
        checked.uses_addresses = true;
        return Err(NOT_HERE.to_string());
    }
    Ok(())
}
