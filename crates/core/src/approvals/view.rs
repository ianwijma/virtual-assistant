//! What an approval shows for a tool call without a read-back of its own: the
//! tool's description, its technical name, and one row per value of the call.
//! No JSON reaches a person: every value is plain text, and nothing is left out.

use heem_protocol::notifications::{ApprovalView, ApprovalViewRow};
use serde_json::Value;

use super::request::WaitingToolCall;

/// Joins the names of a nested value, as in "Address · City".
const NAME_JOIN: &str = " · ";

/// The view of a waiting call, when its tool has no read-back of its own.
pub fn approval_view(call: &WaitingToolCall) -> Option<ApprovalView> {
    let description = call.tool_description.as_ref()?;
    Some(ApprovalView {
        tool_name: call.tool_name.clone(),
        tool_description: description.clone(),
        rows: approval_rows(&call.arguments),
    })
}

/// One row per value of the arguments, in the order the model gave them.
///
/// A nested object gives one row per value, its label the names joined, as in
/// "Address · City". A list of plain values is one row with a value per line;
/// a list that holds objects or lists gives rows numbered from 1, as in
/// "Items 2 · Name".
pub fn approval_rows(arguments: &Value) -> Vec<ApprovalViewRow> {
    let mut rows = Vec::new();
    match arguments {
        Value::Null => {}
        Value::Object(values) => {
            for (name, value) in values {
                push_rows(&mut rows, readable_label(name), value);
            }
        }
        other => push_rows(&mut rows, "Value".to_owned(), other),
    }
    rows
}

/// The rows as plain lines, "To: Sam", for the text that is spoken or shown
/// where the view is not drawn.
pub fn plain_lines(rows: &[ApprovalViewRow]) -> String {
    rows.iter()
        .map(|row| format!("{}: {}", row.label, row.value))
        .collect::<Vec<_>>()
        .join("\n")
}

/// An argument's name as words: "send_at" and "sendAt" become "Send at".
pub fn readable_label(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut previous_lower = false;
    for character in name.chars() {
        if matches!(character, '_' | '-' | '.' | ' ') {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            previous_lower = false;
            continue;
        }
        if character.is_uppercase() && previous_lower && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        previous_lower = character.is_lowercase() || character.is_ascii_digit();
        word.extend(character.to_lowercase());
    }
    if !word.is_empty() {
        words.push(word);
    }
    let joined = words.join(" ");
    let mut characters = joined.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => "Value".to_owned(),
    }
}

fn push_rows(rows: &mut Vec<ApprovalViewRow>, label: String, value: &Value) {
    match value {
        Value::Object(values) if !values.is_empty() => {
            for (name, inner) in values {
                let inner_label = format!("{label}{NAME_JOIN}{}", readable_label(name));
                push_rows(rows, inner_label, inner);
            }
        }
        Value::Array(items) if items.iter().any(is_nested) => {
            for (index, item) in items.iter().enumerate() {
                push_rows(rows, format!("{label} {}", index + 1), item);
            }
        }
        _ => rows.push(ApprovalViewRow {
            label,
            value: plain_value(value),
        }),
    }
}

fn is_nested(value: &Value) -> bool {
    match value {
        Value::Object(values) => !values.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => false,
    }
}

fn plain_value(value: &Value) -> String {
    match value {
        Value::Null => "Not given".to_owned(),
        Value::Bool(true) => "Yes".to_owned(),
        Value::Bool(false) => "No".to_owned(),
        Value::Number(number) => number.to_string(),
        Value::String(text) if text.trim().is_empty() => "Empty".to_owned(),
        Value::String(text) => text.clone(),
        Value::Array(items) if items.is_empty() => "None".to_owned(),
        Value::Array(items) => items.iter().map(plain_value).collect::<Vec<_>>().join("\n"),
        Value::Object(_) => "None".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn row(label: &str, value: &str) -> ApprovalViewRow {
        ApprovalViewRow {
            label: label.to_owned(),
            value: value.to_owned(),
        }
    }

    #[test]
    fn every_value_becomes_a_readable_row_and_nothing_is_left_out() {
        let arguments = json!({
            "to_person": "Sam",
            "messageText": "Dinner is at 7.",
            "urgent": false,
            "send_at": null,
            "tags": ["home", "food"],
            "address": { "city": "Utrecht", "postcode": "3511" },
            "items": [{ "name": "Bread", "count": 2 }, { "name": "Bowl" }],
            "notes": [],
        });
        let rows = approval_rows(&arguments);
        assert_eq!(
            rows,
            vec![
                row("To person", "Sam"),
                row("Message text", "Dinner is at 7."),
                row("Urgent", "No"),
                row("Send at", "Not given"),
                row("Tags", "home\nfood"),
                row("Address · City", "Utrecht"),
                row("Address · Postcode", "3511"),
                row("Items 1 · Name", "Bread"),
                row("Items 1 · Count", "2"),
                row("Items 2 · Name", "Bowl"),
                row("Notes", "None"),
            ]
        );
        let lines = plain_lines(&rows);
        assert!(lines.starts_with("To person: Sam\nMessage text: Dinner is at 7.\n"));
        assert!(!lines.contains('{') && !lines.contains('"'));
    }
}
