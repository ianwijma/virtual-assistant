//! What an approval shows for a tool call without a read-back of its own: the
//! assistant that asks, the tool's description, its technical name, and one
//! row per value of the call. No JSON reaches a person: every value is plain
//! text, and nothing is left out.
//!
//! Nothing may make two different calls look the same. A word for a value
//! without text ("Empty", "Not given") is marked as such, apart from a text
//! that reads the same; invisible and direction-changing characters are made
//! visible; and two names that read the same show their exact names.

use std::collections::HashMap;

use heem_protocol::notifications::{
    ApprovalValueKind, ApprovalView, ApprovalViewRow, ApprovalViewValue,
};
use serde_json::Value;

use super::request::WaitingToolCall;

/// Joins the names of a nested value, as in "Address · City".
const NAME_JOIN: &str = " · ";

/// The words that stand for a value without text.
const NOT_GIVEN: &str = "Not given";
const EMPTY: &str = "Empty";
const ONLY_SPACES: &str = "Only spaces";
const NONE: &str = "None";
const YES: &str = "Yes";
const NO: &str = "No";
const PLACEHOLDER_WORDS: [&str; 6] = [NOT_GIVEN, EMPTY, ONLY_SPACES, NONE, YES, NO];

/// The view of a waiting call, when its tool has no read-back of its own.
pub fn approval_view(call: &WaitingToolCall, assistant_name: &str) -> Option<ApprovalView> {
    let description = call.tool_description.as_ref()?;
    Some(ApprovalView {
        assistant_name: assistant_name.to_owned(),
        tool_name: call.tool_name.clone(),
        tool_description: description.clone(),
        rows: approval_rows(&call.arguments),
    })
}

/// One row per value of the arguments, in the order the model gave them.
///
/// A nested object gives one row per value, its label the names joined, as in
/// "Address · City". A list of plain values is one row with a value per item;
/// a list that holds objects or lists gives rows numbered from 1, as in
/// "Items 2 · Name". When two labels would read the same, apart from case and
/// invisible characters, those rows show their exact names, as in
/// "person" and "Person".
pub fn approval_rows(arguments: &Value) -> Vec<ApprovalViewRow> {
    let mut found = Vec::new();
    match arguments {
        Value::Null => {}
        Value::Object(values) => {
            for (name, value) in values {
                push_rows(&mut found, readable_label(name), name.clone(), value);
            }
        }
        other => push_rows(&mut found, "Value".to_owned(), "value".to_owned(), other),
    }
    let mut readings: HashMap<String, usize> = HashMap::new();
    for row in &found {
        *readings.entry(label_reading(&row.readable)).or_default() += 1;
    }
    found
        .into_iter()
        .map(|row| {
            let collides = readings[&label_reading(&row.readable)] > 1;
            ApprovalViewRow {
                label: if collides { row.exact } else { row.readable },
                label_is_exact_name: collides,
                values: row.values,
            }
        })
        .collect()
}

/// The rows as plain lines, "To: Sam", for the text that is spoken or shown
/// where the view is not drawn.
///
/// A placeholder word is in brackets, "Query: (Empty)", and a text that could
/// be taken for one, or that starts or ends with a space, is in quotes:
/// `Query: "Empty"`. Hidden characters are named, as in "⟨U+200B⟩". The
/// second line of a value, and every further value of a list, starts with two
/// spaces, so no text in a value can pass for a row of its own.
pub fn plain_lines(rows: &[ApprovalViewRow]) -> String {
    rows.iter()
        .map(|row| {
            let values = row
                .values
                .iter()
                .map(plain_value_text)
                .collect::<Vec<_>>()
                .join("\n")
                .replace('\n', "\n  ");
            format!("{}: {values}", visible_text(&row.label, true))
        })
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

/// Whether a character is invisible or changes the direction of the text
/// around it. Such a character is shown by its code, as in "U+200B". A line
/// break is one too in a name, but a value keeps its line breaks.
pub fn is_hidden_character(character: char, in_name: bool) -> bool {
    if character == '\n' {
        return in_name;
    }
    character.is_control()
        || matches!(
            character,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{061C}'
                | '\u{115F}'
                | '\u{1160}'
                | '\u{17B4}'
                | '\u{17B5}'
                | '\u{180B}'..='\u{180F}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{3164}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{E0000}'..='\u{E007F}'
        )
}

/// A row before the labels are checked for names that read the same.
struct FoundRow {
    readable: String,
    exact: String,
    values: Vec<ApprovalViewValue>,
}

fn push_rows(rows: &mut Vec<FoundRow>, readable: String, exact: String, value: &Value) {
    match value {
        Value::Object(values) if !values.is_empty() => {
            for (name, inner) in values {
                push_rows(
                    rows,
                    format!("{readable}{NAME_JOIN}{}", readable_label(name)),
                    format!("{exact}.{name}"),
                    inner,
                );
            }
        }
        Value::Array(items) if items.iter().any(is_nested) => {
            for (index, item) in items.iter().enumerate() {
                push_rows(
                    rows,
                    format!("{readable} {}", index + 1),
                    format!("{exact}[{}]", index + 1),
                    item,
                );
            }
        }
        Value::Array(items) if !items.is_empty() => rows.push(FoundRow {
            readable,
            exact,
            values: items.iter().map(row_value).collect(),
        }),
        _ => rows.push(FoundRow {
            readable,
            exact,
            values: vec![row_value(value)],
        }),
    }
}

/// How a label reads on the screen, where labels are drawn in capitals.
fn label_reading(label: &str) -> String {
    label
        .chars()
        .filter(|character| !is_hidden_character(*character, true))
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_nested(value: &Value) -> bool {
    match value {
        Value::Object(values) => !values.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => false,
    }
}

fn row_value(value: &Value) -> ApprovalViewValue {
    let placeholder = |word: &str| ApprovalViewValue {
        value_kind: ApprovalValueKind::Placeholder,
        value_text: word.to_owned(),
    };
    let text = |text: String| ApprovalViewValue {
        value_kind: ApprovalValueKind::Text,
        value_text: text,
    };
    match value {
        Value::Null => placeholder(NOT_GIVEN),
        Value::Bool(true) => placeholder(YES),
        Value::Bool(false) => placeholder(NO),
        Value::Number(number) => text(number.to_string()),
        Value::String(value_text) if value_text.is_empty() => placeholder(EMPTY),
        Value::String(value_text) if value_text.chars().all(char::is_whitespace) => {
            placeholder(ONLY_SPACES)
        }
        Value::String(value_text) => text(value_text.clone()),
        // An empty list or object; a nested one is split into rows before.
        Value::Array(_) | Value::Object(_) => placeholder(NONE),
    }
}

fn plain_value_text(value: &ApprovalViewValue) -> String {
    match value.value_kind {
        ApprovalValueKind::Placeholder => format!("({})", value.value_text),
        ApprovalValueKind::Text => {
            let text = &value.value_text;
            let trimmed = text.trim();
            let mistakable = PLACEHOLDER_WORDS
                .iter()
                .any(|word| word.eq_ignore_ascii_case(trimmed))
                || trimmed != text
                || text.starts_with(['(', '"'])
                || text.contains('⟨');
            let visible = visible_text(text, false);
            if mistakable {
                format!("\"{}\"", visible.replace('"', "\\\""))
            } else {
                visible
            }
        }
    }
}

/// The text with every hidden character named, as in "⟨U+200B⟩".
fn visible_text(text: &str, in_name: bool) -> String {
    let mut visible = String::with_capacity(text.len());
    for character in text.chars() {
        if is_hidden_character(character, in_name) {
            visible.push_str(&format!("⟨U+{:04X}⟩", u32::from(character)));
        } else {
            visible.push(character);
        }
    }
    visible
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn row(label: &str, values: &[(&str, ApprovalValueKind)]) -> ApprovalViewRow {
        ApprovalViewRow {
            label: label.to_owned(),
            label_is_exact_name: false,
            values: values
                .iter()
                .map(|(text, kind)| ApprovalViewValue {
                    value_kind: *kind,
                    value_text: (*text).to_owned(),
                })
                .collect(),
        }
    }

    const TEXT: ApprovalValueKind = ApprovalValueKind::Text;
    const WORD: ApprovalValueKind = ApprovalValueKind::Placeholder;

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
                row("To person", &[("Sam", TEXT)]),
                row("Message text", &[("Dinner is at 7.", TEXT)]),
                row("Urgent", &[("No", WORD)]),
                row("Send at", &[("Not given", WORD)]),
                row("Tags", &[("home", TEXT), ("food", TEXT)]),
                row("Address · City", &[("Utrecht", TEXT)]),
                row("Address · Postcode", &[("3511", TEXT)]),
                row("Items 1 · Name", &[("Bread", TEXT)]),
                row("Items 1 · Count", &[("2", TEXT)]),
                row("Items 2 · Name", &[("Bowl", TEXT)]),
                row("Notes", &[("None", WORD)]),
            ]
        );
        let lines = plain_lines(&rows);
        assert!(lines.starts_with("To person: Sam\nMessage text: Dinner is at 7.\n"));
        assert!(!lines.contains('{'));
    }

    #[test]
    fn calls_that_differ_never_look_the_same() {
        // An empty query and the word "Empty" as the query.
        let empty = approval_rows(&json!({ "query": "" }));
        let word = approval_rows(&json!({ "query": "Empty" }));
        assert_ne!(empty, word);
        assert_eq!(plain_lines(&empty), "Query: (Empty)");
        assert_eq!(plain_lines(&word), "Query: \"Empty\"");
        // A zero-width space and a direction override are named.
        let hidden = approval_rows(&json!({ "query": "pay\u{200B}roll\u{202E}" }));
        assert_eq!(plain_lines(&hidden), "Query: pay⟨U+200B⟩roll⟨U+202E⟩");
        // Two names that read the same show their exact names.
        let names = approval_rows(&json!({ "person": "Alex", "Person": "Sam" }));
        assert_eq!(
            names
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            vec!["person", "Person"]
        );
        assert!(names.iter().all(|row| row.label_is_exact_name));
        // A line in a value cannot pass for a row of its own.
        let body = approval_rows(&json!({ "body": "Hi\nPerson: Sam" }));
        assert_eq!(plain_lines(&body), "Body: Hi\n  Person: Sam");
    }
}
