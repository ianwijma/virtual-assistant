//! Saving conversations. A conversation is a list of entries that only grows.

use std::sync::Arc;
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::ai::{ChatMessage, ChatRole, ToolCall};
use heem_core::ports::clock::Clock;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use rusqlite::{OptionalExtension, params};
use serde_json::json;

use super::EntryMarks;
use crate::db::Database;
use crate::identity::secrets::new_id;

/// What is added to a conversation.
pub struct NewEntry {
    /// Who wrote it. Never the system role: the system prompt is not saved.
    pub role: ChatRole,
    /// The words, or for a tool the result as JSON text.
    pub text: String,
    /// The tool calls an assistant entry asks for.
    pub tool_calls: Vec<ToolCall>,
    /// For a tool entry: the call it answers.
    pub tool_call_id: Option<String>,
    /// The device the entry came from or went to.
    pub device: DeviceId,
    /// The words were typed, not said aloud.
    pub was_typed: bool,
}

/// A composed card as the history holds it.
pub struct CardInHistory {
    /// The arguments of the call that showed the card.
    pub tool_args: serde_json::Value,
    /// The device the card was sent to.
    pub device: DeviceId,
    /// Whether an entry with the card's answer is saved.
    pub answered: bool,
}

/// The saved conversations.
pub struct ConversationStore {
    db: Database,
    clock: Arc<dyn Clock>,
}

fn role_text(role: ChatRole) -> &'static str {
    match role {
        ChatRole::System => "system",
        ChatRole::User => "user",
        ChatRole::Assistant => "assistant",
        ChatRole::Tool => "tool",
    }
}

fn role_from_text(text: &str) -> ChatRole {
    match text {
        "user" => ChatRole::User,
        "tool" => ChatRole::Tool,
        _ => ChatRole::Assistant,
    }
}

fn calls_to_json(calls: &[ToolCall]) -> serde_json::Value {
    calls
        .iter()
        .map(|call| json!({ "id": call.id, "name": call.name, "args": call.args }))
        .collect()
}

fn calls_from_json(text: &str) -> Vec<ToolCall> {
    let Ok(serde_json::Value::Array(calls)) = serde_json::from_str(text) else {
        return Vec::new();
    };
    calls
        .into_iter()
        .map(|call| ToolCall {
            id: call["id"].as_str().unwrap_or_default().to_string(),
            name: call["name"].as_str().unwrap_or_default().to_string(),
            args: call["args"].clone(),
        })
        .collect()
}

impl ConversationStore {
    /// Conversations on top of the database. `clock` stamps what is saved.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    /// The conversation to continue: the newest one of this person (or of the
    /// guests, for `None`) with this assistant, when it was active within
    /// `memory`. Otherwise a new conversation is started.
    pub fn continue_or_start(
        &self,
        assistant: &AssistantId,
        person: Option<&PersonId>,
        memory: Duration,
    ) -> Result<String, PortError> {
        let now = self.clock.now().0;
        let oldest = now.saturating_sub(i64::try_from(memory.as_millis()).unwrap_or(i64::MAX));
        let person = person.map(|person| &person.0);
        self.db.with(|connection| {
            let recent: Option<String> = connection
                .query_row(
                    "SELECT conversation_id FROM conversations
                     WHERE assistant_id = ?1 AND person_id IS ?2 AND last_active_at >= ?3
                     ORDER BY last_active_at DESC, started_at DESC LIMIT 1",
                    params![assistant.0, person, oldest],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(id) = recent {
                return Ok(id);
            }
            let id = new_id();
            connection.execute(
                "INSERT INTO conversations
                    (conversation_id, assistant_id, person_id, started_at, last_active_at)
                 VALUES (?1, ?2, ?3, ?4, ?4)",
                params![id, assistant.0, person, now],
            )?;
            Ok(id)
        })
    }

    /// Whether the conversation has stopped: its last entry is older than
    /// `memory`, so the next request would start a new one (the same rule as
    /// [`Self::continue_or_start`]). An unknown conversation counts as stopped.
    pub fn has_stopped(&self, conversation: &str, memory: Duration) -> Result<bool, PortError> {
        let now = self.clock.now().0;
        let oldest = now.saturating_sub(i64::try_from(memory.as_millis()).unwrap_or(i64::MAX));
        self.db.with(|connection| {
            let last_active_at: Option<i64> = connection
                .query_row(
                    "SELECT last_active_at FROM conversations WHERE conversation_id = ?1",
                    params![conversation],
                    |row| row.get(0),
                )
                .optional()?;
            Ok(last_active_at.is_none_or(|last| last < oldest))
        })
    }

    /// Ends the conversation: the next request starts a new one, whatever the memory.
    pub fn end(&self, conversation: &str) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "UPDATE conversations SET last_active_at = ?2 WHERE conversation_id = ?1",
                params![conversation, i64::MIN],
            )?;
            Ok(())
        })
    }

    /// Who spoke in the conversation (no person means a guest). None when the
    /// conversation is unknown.
    pub fn person_of(&self, conversation: &str) -> Result<Option<Option<PersonId>>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT person_id FROM conversations WHERE conversation_id = ?1",
                    params![conversation],
                    |row| {
                        let person: Option<String> = row.get(0)?;
                        Ok(person.map(PersonId))
                    },
                )
                .optional()
        })
    }

    /// The saved entries of a conversation, as chat messages, oldest first.
    pub fn messages(&self, conversation: &str) -> Result<Vec<ChatMessage>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT role, entry_text, tool_calls_json, tool_call_id
                 FROM conversation_entries WHERE conversation_id = ?1 ORDER BY entry_number",
            )?;
            let rows = statement.query_map([conversation], |row| {
                let calls: Option<String> = row.get(2)?;
                Ok(ChatMessage {
                    role: role_from_text(&row.get::<_, String>(0)?),
                    text: row.get(1)?,
                    tool_calls: calls.as_deref().map(calls_from_json).unwrap_or_default(),
                    tool_call_id: row.get(3)?,
                })
            })?;
            let saved: Vec<ChatMessage> = rows.collect::<Result<_, _>>()?;
            // A plain assistant entry right after another one (an answer and a
            // reminder) is one message to the model, so the roles keep alternating.
            let mut merged: Vec<ChatMessage> = Vec::with_capacity(saved.len());
            for message in saved {
                let plain = message.role == ChatRole::Assistant && message.tool_calls.is_empty();
                match merged.last_mut() {
                    Some(last)
                        if plain
                            && last.role == ChatRole::Assistant
                            && last.tool_calls.is_empty() =>
                    {
                        last.text = format!("{} {}", last.text, message.text);
                    }
                    _ => merged.push(message),
                }
            }
            Ok(merged)
        })
    }

    /// Who spoke in the conversation (no person means a guest) and the device of
    /// its latest entry. None when the conversation is unknown or has no entry.
    /// Used to send a reminder to the device of the latest turn, not for the
    /// memory setting (a device has no value for it).
    pub fn speaker_and_last_device(
        &self,
        conversation: &str,
    ) -> Result<Option<(Option<PersonId>, DeviceId)>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT conversations.person_id, conversation_entries.device_id
                     FROM conversations
                     JOIN conversation_entries
                       ON conversation_entries.conversation_id = conversations.conversation_id
                     WHERE conversations.conversation_id = ?1
                     ORDER BY conversation_entries.entry_number DESC LIMIT 1",
                    params![conversation],
                    |row| {
                        let person: Option<String> = row.get(0)?;
                        let device: String = row.get(1)?;
                        Ok((person.map(PersonId), DeviceId(device)))
                    },
                )
                .optional()
        })
    }

    /// The assistant and the person (none for a guest) of a conversation. None
    /// when the conversation is unknown.
    pub fn speaker(
        &self,
        conversation: &str,
    ) -> Result<Option<(AssistantId, Option<PersonId>)>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT assistant_id, person_id FROM conversations WHERE conversation_id = ?1",
                    params![conversation],
                    |row| {
                        let assistant: String = row.get(0)?;
                        let person: Option<String> = row.get(1)?;
                        Ok((AssistantId(assistant), person.map(PersonId)))
                    },
                )
                .optional()
        })
    }

    /// The card with this id in the conversations of one person with one
    /// assistant: the result of the call `tool_name` names it, and an answer is
    /// an entry of the person that starts with `answer_opening`.
    pub fn card_in_history(
        &self,
        assistant: &AssistantId,
        person: &PersonId,
        card_id: &str,
        tool_name: &str,
        answer_opening: &str,
    ) -> Result<Option<CardInHistory>, PortError> {
        self.db.with(|connection| {
            let result = card_result(connection, assistant, Some(person), card_id)?;
            let Some(CardResult {
                conversation,
                number,
                call_id,
                device,
            }) = result
            else {
                return Ok(None);
            };
            let calls: Option<String> = connection
                .query_row(
                    "SELECT tool_calls_json FROM conversation_entries
                     WHERE conversation_id = ?1 AND entry_number < ?2
                       AND tool_calls_json IS NOT NULL
                     ORDER BY entry_number DESC LIMIT 1",
                    params![conversation, number],
                    |row| row.get(0),
                )
                .optional()?;
            let call = calls
                .as_deref()
                .map(calls_from_json)
                .unwrap_or_default()
                .into_iter()
                .find(|call| Some(&call.id) == call_id.as_ref() && call.name == tool_name);
            let Some(call) = call else {
                return Ok(None);
            };
            let answered: bool = connection.query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM conversation_entries AS entries
                     JOIN conversations
                       ON conversations.conversation_id = entries.conversation_id
                     WHERE conversations.assistant_id = ?1 AND conversations.person_id = ?2
                       AND entries.role = 'user' AND instr(entries.entry_text, ?3) = 1)",
                params![assistant.0, person.0, answer_opening],
                |row| row.get(0),
            )?;
            Ok(Some(CardInHistory {
                tool_args: call.args,
                device: DeviceId(device),
                answered,
            }))
        })
    }

    /// The conversation of one person (or of the guests) with one assistant
    /// that showed the card with this id.
    pub fn card_conversation(
        &self,
        assistant: &AssistantId,
        person: Option<&PersonId>,
        card_id: &str,
    ) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            Ok(card_result(connection, assistant, person, card_id)?.map(|card| card.conversation))
        })
    }

    /// The conversation of this person with this assistant that was active
    /// last, however long ago.
    pub fn latest_conversation(
        &self,
        assistant: &AssistantId,
        person: Option<&PersonId>,
    ) -> Result<Option<String>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT conversation_id FROM conversations
                     WHERE assistant_id = ?1 AND person_id IS ?2
                     ORDER BY last_active_at DESC, started_at DESC LIMIT 1",
                    params![assistant.0, person.map(|person| &person.0)],
                    |row| row.get(0),
                )
                .optional()
        })
    }

    /// How many lines the device shows for a conversation: one for each thing the
    /// person typed, and one for each answer of the assistant (an entry with tool
    /// calls is a step, not a line).
    pub fn lines_used(&self, conversation: &str) -> Result<u32, PortError> {
        self.db.with(|connection| {
            connection.query_row(
                "SELECT count(*) FROM conversation_entries
                 WHERE conversation_id = ?1
                   AND (role = 'user' OR (role = 'assistant' AND tool_calls_json IS NULL))",
                [conversation],
                |row| row.get(0),
            )
        })
    }

    /// Add an entry at the end, and mark the conversation as active now.
    pub fn append(&self, conversation: &str, entry: NewEntry) -> Result<(), PortError> {
        self.append_all(conversation, vec![entry]).map(|_| ())
    }

    /// Add several entries at the end, in order, in one transaction: all or none.
    /// Returns their entry numbers, in order.
    pub fn append_all(
        &self,
        conversation: &str,
        entries: Vec<NewEntry>,
    ) -> Result<Vec<i64>, PortError> {
        self.append_marked(conversation, entries, None, &[])
    }

    /// Like [`Self::append_all`], and in the same transaction marks the entries
    /// at `marked` (their place in `entries`, and the email they hold). When a
    /// mark cannot be written, or there is a mark and nowhere to write it, no
    /// entry is saved. Returns the entry numbers.
    pub fn append_marked(
        &self,
        conversation: &str,
        entries: Vec<NewEntry>,
        marks: Option<&dyn EntryMarks>,
        marked: &[(usize, Option<String>)],
    ) -> Result<Vec<i64>, PortError> {
        if marks.is_none() && !marked.is_empty() {
            return Err(PortError::other(
                "text from outside was not saved: there is nowhere to keep its mark",
            ));
        }
        let now = self.clock.now().0;
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let mut numbers = Vec::with_capacity(entries.len());
            for entry in &entries {
                numbers.push(insert_entry(&transaction, conversation, entry, now)?);
            }
            if let Some(marks) = marks {
                for (index, email_id) in marked {
                    marks.mark(
                        &transaction,
                        conversation,
                        numbers[*index],
                        email_id.as_deref(),
                    )?;
                }
            }
            transaction.execute(
                "UPDATE conversations SET last_active_at = ?2 WHERE conversation_id = ?1",
                params![conversation, now],
            )?;
            transaction.commit()?;
            Ok(numbers)
        })
    }

    /// The numbers of every entry of a conversation, oldest first.
    pub fn entry_numbers(&self, conversation: &str) -> Result<Vec<i64>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT entry_number FROM conversation_entries
                 WHERE conversation_id = ?1 ORDER BY entry_number",
            )?;
            statement
                .query_map([conversation], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// Add a reminder at the end. Unlike [`Self::append`] it does not move the
    /// conversation's last-active time, so a reminder never keeps it alive.
    pub fn append_reminder(&self, conversation: &str, entry: NewEntry) -> Result<(), PortError> {
        let now = self.clock.now().0;
        self.db
            .with(|connection| insert_entry(connection, conversation, &entry, now).map(|_| ()))
    }
}

/// The entry with the result of the call that showed a card.
struct CardResult {
    conversation: String,
    number: i64,
    call_id: Option<String>,
    device: String,
}

/// The result that names this card, in the conversations of this person (or of
/// the guests) with this assistant only.
fn card_result(
    connection: &rusqlite::Connection,
    assistant: &AssistantId,
    person: Option<&PersonId>,
    card_id: &str,
) -> rusqlite::Result<Option<CardResult>> {
    connection
        .query_row(
            "SELECT entries.conversation_id, entries.entry_number,
                    entries.tool_call_id, entries.device_id
             FROM conversation_entries AS entries
             JOIN conversations
               ON conversations.conversation_id = entries.conversation_id
             WHERE conversations.assistant_id = ?1 AND conversations.person_id IS ?2
               AND entries.role = 'tool'
               AND CASE WHEN json_valid(entries.entry_text)
                        THEN json_extract(entries.entry_text, '$.card_id') END = ?3
             LIMIT 1",
            params![assistant.0, person.map(|person| &person.0), card_id],
            |row| {
                Ok(CardResult {
                    conversation: row.get(0)?,
                    number: row.get(1)?,
                    call_id: row.get(2)?,
                    device: row.get(3)?,
                })
            },
        )
        .optional()
}

/// Insert one entry as the next of its conversation. Returns its entry number.
fn insert_entry(
    connection: &rusqlite::Connection,
    conversation: &str,
    entry: &NewEntry,
    now: i64,
) -> rusqlite::Result<i64> {
    let calls = (!entry.tool_calls.is_empty()).then(|| calls_to_json(&entry.tool_calls));
    connection.query_row(
        "INSERT INTO conversation_entries
            (conversation_id, entry_number, role, entry_text, tool_calls_json,
             tool_call_id, device_id, was_typed, created_at)
         VALUES (?1,
            (SELECT COALESCE(MAX(entry_number), 0) + 1
             FROM conversation_entries WHERE conversation_id = ?1),
            ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         RETURNING entry_number",
        params![
            conversation,
            role_text(entry.role),
            entry.text,
            calls.map(|calls| calls.to_string()),
            entry.tool_call_id,
            entry.device.0,
            entry.was_typed,
            now,
        ],
        |row| row.get(0),
    )
}
