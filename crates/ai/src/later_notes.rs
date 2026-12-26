//! System messages that come after the first words, for models that take them
//! only at the start.

use heem_core::ports::ai::{ChatMessage, ChatRole};

/// The messages with every system message after the fixed start put into the
/// person's words that follow it, as a note.
///
/// Many models' own templates move a later system message to the top, which
/// changes the start in every turn. A note with no such words right after it
/// becomes a message of its own in the person's place.
pub(crate) fn fold_later_notes(messages: &[ChatMessage]) -> Vec<ChatMessage> {
    let start = messages
        .iter()
        .take_while(|message| message.role == ChatRole::System)
        .count();
    let mut folded = messages[..start].to_vec();
    let mut notes = String::new();
    for message in &messages[start..] {
        if message.role == ChatRole::System {
            // On the line of the words: a card's answer is one line, so that a
            // typed value cannot look like a line of the server's.
            notes.push_str(&format!("(Note: {}) ", message.text));
            continue;
        }
        let notes = std::mem::take(&mut notes);
        let mut message = message.clone();
        if message.role == ChatRole::User {
            message.text.insert_str(0, &notes);
        } else {
            push_notes(&mut folded, &notes);
        }
        folded.push(message);
    }
    push_notes(&mut folded, &notes);
    folded
}

/// The notes as a message in the person's place, if there are any.
fn push_notes(messages: &mut Vec<ChatMessage>, notes: &str) {
    if !notes.is_empty() {
        messages.push(ChatMessage {
            role: ChatRole::User,
            text: notes.trim_end().to_string(),
            tool_calls: Vec::new(),
            tool_call_id: None,
        });
    }
}
