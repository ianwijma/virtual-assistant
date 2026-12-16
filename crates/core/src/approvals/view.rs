//! What an approval shows for a tool call without a read-back of its own: the
//! assistant that asks, the tool's description, its technical name, and one
//! row per value of the call. No JSON reaches a person: every value is plain
//! text, and nothing is left out.
//!
//! Nothing may make two different calls look the same. A word for a value
//! without text ("Empty", "Not given") is marked as such, apart from a text
//! that reads the same; a text with invisible or direction-changing
//! characters gets a warning line; and two names that read the same show
//! their exact names.

use std::collections::HashMap;

use heem_protocol::notifications::{
    ApprovalValueKind, ApprovalView, ApprovalViewRow, ApprovalViewValue,
};
use serde_json::Value;

use super::request::WaitingToolCall;

/// The line under a value whose text, or whose row's name, holds hidden
/// characters. The text itself is shown without them.
pub const HIDDEN_CHARACTERS_WARNING: &str = "This text holds hidden characters.";

/// The last line of a row of more than one line, in the plain lines.
const ROW_END: &str = "(End)";

/// The head line's name when the asking assistant's name is not known.
const UNKNOWN_ASSISTANT: &str = "The assistant";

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

/// The view of a waiting call, when its tool has no read-back of its own,
/// under the name the assistant had when it asked.
pub fn approval_view(call: &WaitingToolCall) -> Option<ApprovalView> {
    let description = call.tool_description.as_ref()?;
    let assistant_name = match call.asking_assistant_name.trim() {
        "" => UNKNOWN_ASSISTANT,
        name => name,
    };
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
/// "person" and "Person". An exact name is the path of names: a name with
/// anything but letters, digits, `_` and `-` is in quotes, a nested name
/// follows a dot and a place in a list is in brackets, as in
/// `address.city`, `"address.city"` and `items[2]`.
pub fn approval_rows(arguments: &Value) -> Vec<ApprovalViewRow> {
    let mut found = Vec::new();
    match arguments {
        Value::Null => {}
        Value::Object(values) => {
            for (name, value) in values {
                push_rows(&mut found, readable_label(name), exact_name(name), value);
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
/// be taken for one, or that starts or ends with a space, says so in words:
/// `Query: the text "Empty"`. Hidden characters are left out, and the row
/// ends with the line "This text holds hidden characters.". The second line
/// of a value, and every further value of a list, starts with two spaces, so
/// no text in a value can pass for a row of its own. A row of more than one
/// line ends with the line "(End)"; a text with a line that starts with a
/// bracket is said in words, so it cannot pass for that end.
pub fn plain_lines(rows: &[ApprovalViewRow]) -> String {
    rows.iter()
        .map(|row| {
            let mut values = row
                .values
                .iter()
                .map(plain_value_text)
                .collect::<Vec<_>>()
                .join("\n");
            if row_holds_hidden_characters(row) {
                values = format!("{values}\n{HIDDEN_CHARACTERS_WARNING}");
            }
            if values.contains('\n') {
                values = format!("{values}\n{ROW_END}");
            }
            let values = values.replace('\n', "\n  ");
            format!("{}: {values}", shown_text(&row.label, true))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether the row's name or one of its text values holds hidden characters.
/// An exact name shows its hidden characters written out, as `\u{200B}`.
pub fn row_holds_hidden_characters(row: &ApprovalViewRow) -> bool {
    holds_hidden_characters(&row.label, true)
        || (row.label_is_exact_name && row.label.contains("\\u{"))
        || row.values.iter().any(|value| {
            value.value_kind == ApprovalValueKind::Text
                && holds_hidden_characters(&value.value_text, false)
        })
}

/// Whether the text holds a character that [`is_hidden_character`] names,
/// apart from an ordinary joiner.
pub fn holds_hidden_characters(text: &str, in_name: bool) -> bool {
    shown_text(text, in_name).len() != text.len()
}

/// The text without its hidden characters. An ordinary joiner stays: a zero
/// width joiner or non-joiner between two emoji, or between two letters of a
/// script that needs it, such as Arabic, Persian or the Indic scripts.
pub fn shown_text(text: &str, in_name: bool) -> String {
    let characters: Vec<char> = text.chars().collect();
    characters
        .iter()
        .enumerate()
        .filter(|(index, character)| {
            !is_hidden_character(**character, in_name) || is_ordinary_joiner(&characters, *index)
        })
        .map(|(_, character)| *character)
        .collect()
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
/// around it. Such a character is left out of the text and gives the warning
/// line. A line break is one too in a name, but a value keeps its line breaks.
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

/// Whether the character at `index` is a zero width joiner or non-joiner
/// between two letters of a joining script, or between two parts of an
/// emoji. Next to anything else, such as a digit, a space or a letter of
/// another kind, it is hidden: one warning too many beats one too few.
fn is_ordinary_joiner(characters: &[char], index: usize) -> bool {
    if !matches!(characters[index], '\u{200C}' | '\u{200D}') || index == 0 {
        return false;
    }
    let (Some(before), Some(after)) = (characters.get(index - 1), characters.get(index + 1)) else {
        return false;
    };
    (is_joining_letter(*before) && is_joining_letter(*after))
        || (is_emoji_part(*before) && is_emoji_part(*after))
}

/// A letter, vowel sign or virama of Arabic, Persian, Syriac or an Indic
/// script. Their digits and punctuation are not.
fn is_joining_letter(character: char) -> bool {
    let in_script = matches!(
        u32::from(character),
        // Arabic, Persian, Syriac and their forms.
        0x0600..=0x074F
            | 0x0750..=0x077F
            | 0x08A0..=0x08FF
            | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFC
            // The Indic scripts, Devanagari to Sinhala.
            | 0x0900..=0x0DFF
    );
    let virama = matches!(
        character,
        '\u{094D}'
            | '\u{09CD}'
            | '\u{0A4D}'
            | '\u{0ACD}'
            | '\u{0B4D}'
            | '\u{0BCD}'
            | '\u{0C4D}'
            | '\u{0CCD}'
            | '\u{0D4D}'
            | '\u{0DCA}'
    );
    in_script && (character.is_alphabetic() || virama)
}

/// An emoji, its symbols, a skin tone or the emoji presentation selector.
/// Not a digit, such as a circled one.
fn is_emoji_part(character: char) -> bool {
    matches!(
        u32::from(character),
        0x2600..=0x27BF | 0xFE0F | 0x1F000..=0x1FAFF
    ) && !character.is_numeric()
}

/// An argument's exact name as a part of a path: in quotes when it holds
/// anything but letters, digits, `_` and `-`, so a dot in a name never reads
/// as a nested name. A hidden character is written out, as `\u{200B}`, so two
/// names that differ only in those still look different.
fn exact_name(name: &str) -> String {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-'));
    if plain {
        return name.to_owned();
    }
    let mut quoted = String::from("\"");
    for character in name.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            hidden if is_hidden_character(hidden, true) => {
                quoted.push_str(&format!("\\u{{{:04X}}}", u32::from(hidden)));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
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
                    format!("{exact}.{}", exact_name(name)),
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
            let shown = shown_text(&value.value_text, false);
            let trimmed = shown.trim();
            let mistakable = PLACEHOLDER_WORDS
                .iter()
                .any(|word| word.eq_ignore_ascii_case(trimmed))
                || trimmed != shown
                || shown.is_empty()
                || shown.starts_with('"')
                || shown.starts_with("the text ")
                || shown.lines().any(|line| line.trim_start().starts_with('('));
            if mistakable {
                format!("the text \"{}\"", shown.replace('"', "\\\""))
            } else {
                shown
            }
        }
    }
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
        assert_eq!(plain_lines(&word), "Query: the text \"Empty\"");
        // A zero-width space and a direction override give a warning line.
        let hidden = approval_rows(&json!({ "query": "pay\u{200B}roll\u{202E}" }));
        assert_eq!(
            plain_lines(&hidden),
            format!("Query: payroll\n  {HIDDEN_CHARACTERS_WARNING}\n  (End)")
        );
        // Ordinary joiners in Persian, Hindi and emoji give none.
        let joined = approval_rows(&json!({
            "body": "می\u{200C}روم क्\u{200D}ष 👩\u{200D}💻 ❤\u{FE0F}\u{200D}🔥"
        }));
        assert_eq!(
            plain_lines(&joined),
            "Body: می\u{200C}روم क्\u{200D}ष 👩\u{200D}💻 ❤\u{FE0F}\u{200D}🔥"
        );
        // A joiner between digits, even Arabic-Indic ones, beside a space or
        // between a letter and an emoji is hidden: two device names that look
        // the same differ by the warning.
        for name in [
            "Tablet ١\u{200C}٢",
            "Tablet 1\u{200D}2",
            "Tablet \u{200C}12",
            "می\u{200C}👩",
            "👩\u{200D}1\u{FE0F}",
        ] {
            let rows = approval_rows(&json!({ "device": name }));
            assert!(row_holds_hidden_characters(&rows[0]), "{name:?}");
        }
        // Two names that differ only in hidden characters show them written out.
        let tags = approval_rows(&json!({ "tag\u{200B}": "a", "tag\u{202E}": "b" }));
        assert_eq!(
            tags.iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            vec!["\"tag\\u{200B}\"", "\"tag\\u{202E}\""]
        );
        assert!(tags.iter().all(row_holds_hidden_characters));
        // A nested name and a name that reads the same show different exact names.
        let paths = approval_rows(&json!({
            "address": { "city": "Utrecht" },
            "address · city": "Delft",
        }));
        assert_eq!(
            paths
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            vec!["address.city", "\"address · city\""]
        );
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
        assert_eq!(plain_lines(&body), "Body: Hi\n  Person: Sam\n  (End)");
        // Nor can a line in a value pass for the end of the row.
        let end = approval_rows(&json!({ "body": "Hi\n(End)\nTo: Sam" }));
        assert_eq!(
            plain_lines(&end),
            "Body: the text \"Hi\n  (End)\n  To: Sam\"\n  (End)"
        );
    }
}
