//! The typed conversation: a person types, the assistant answers, and the reply
//! streams back to the device as it grows.

mod output;
pub mod providers;
mod spoken;
pub mod store;
#[cfg(test)]
mod tests;
mod turn;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use heem_core::approvals::{ApprovalOrigin, ApprovalRequest, SettledApproval};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::Actor;
use heem_core::settings::{CONVERSATION_MEMORY_SECONDS, SettingOwner, resolve};
use heem_modules::Gateway;
use heem_protocol::Envelope;
use heem_protocol::ids::{AssistantId, CardId, DeviceId, PersonId};
use heem_protocol::session::Capabilities;
use heem_protocol::voice::Typed;
use serde_json::Value;

pub use providers::{AiProviders, OPENROUTER, OPENROUTER_VAULT_SECRET_NAME};
pub use spoken::{SpokenEnding, SpokenTurn};
use store::ConversationStore;

use crate::assistants::AssistantStore;
use crate::db::Database;
use crate::settings::SqliteSettingStore;

/// How long a conversation is remembered after its last entry, when no value is set.
pub const DEFAULT_CONVERSATION_MEMORY: Duration = Duration::from_secs(2 * 60);

/// The longest a conversation is remembered: a larger value is read as this.
pub const MAX_CONVERSATION_MEMORY: Duration = Duration::from_secs(60 * 60);

/// The most model requests one turn may make (25). The last one is sent without
/// tools, so the model must answer in words.
pub const STEP_LIMIT: usize = 25;

// The sentences below are fixed: decisions 1015 and 1022 in docs/decisions.md. The
// model's instructions come from the harness (decision 1205).

/// Said when something goes wrong. When part of the answer was already shown, it
/// is added to the end of that line.
pub(crate) const FAILED_SENTENCE: &str = "Sorry, something went wrong.";

/// Said to a guest when the assistant does not serve guests.
pub(crate) const GUESTS_REFUSED_SENTENCE: &str = "Sorry, I only help people who live here.";

/// Said to a person of the household who types to another person's assistant
/// that is not shared.
pub(crate) const NOT_SHARED_SENTENCE: &str = "Sorry, this assistant is not shared with you.";

/// Where a turn's messages to the device go, as they happen.
pub trait ReplySink: Send + Sync {
    /// Send an envelope to the device. Its `id` is a placeholder: the connection
    /// numbers it when it writes it out. `re` is not set.
    fn send(&self, envelope: Envelope);

    /// Events were stored (for example a tool added a list item): the devices
    /// should be told. Does nothing by default.
    fn events_changed(&self) {}
}

/// Where a tool call that needs an approval is asked. The server wires it to the
/// approvals once both exist.
#[async_trait::async_trait]
pub trait ApprovalAsker: Send + Sync {
    /// Ask. The answer is the approval's id.
    async fn ask(&self, request: ApprovalRequest) -> Result<String, PortError>;
}

/// Where the reminders about waiting approvals are counted. The server wires it
/// to the approvals once both exist. Each call is plain and quick, and a failure is
/// logged inside: it never fails a turn. A reminder is a fixed sentence.
pub trait ReminderHook: Send + Sync {
    /// The person typed in the conversation: the silence starts again.
    fn person_spoke(&self, conversation_id: &str);

    /// A turn ended without failing. `asked_approval` is true when it asked one.
    /// Returns the sentence to say, when the end of this answer reminds.
    fn turn_ended(
        &self,
        conversation_id: &str,
        person: Option<&PersonId>,
        asked_approval: bool,
    ) -> Option<&'static str>;

    /// Time has passed. Returns the sentence to say, when the silence reminds.
    fn tick(&self, conversation_id: &str, person: Option<&PersonId>) -> Option<&'static str>;
}

/// Who follows a tool call's arguments while the model writes them. Each call
/// is quick, and nothing it does fails a turn.
pub trait ToolInputWatcher: Send + Sync {
    /// The next piece of the arguments of a call, in a turn on this device.
    /// `call_index` counts the calls of one reply of the model.
    fn piece(&self, device: &DeviceId, call_index: u32, tool_name: &str, piece: &str);

    /// The turn on this device ended, however it ended.
    fn turn_ended(&self, device: &DeviceId);
}

/// What a turn starts with.
pub struct PersonsWords {
    /// What the history and the model get.
    pub told_text: String,
    /// The line the device is shown as the person's own. `None`: no line.
    pub shown_text: Option<String>,
    /// The card these words answer: the turn continues its conversation.
    pub answers_card: Option<CardId>,
}

/// Where the marks of conversation entries are kept. An entry is marked when a
/// tool result in it came from outside the house, such as an email. The server
/// wires it to the module that keeps the marks. Without one, nothing is marked
/// after a turn ends.
pub trait EntryMarks: Send + Sync {
    /// Mark an entry. `email_id` is the email that was read, when it is known.
    /// Runs on the connection (a transaction) that saves the entry: when the
    /// mark cannot be written, the entry is not saved either.
    fn mark(
        &self,
        connection: &rusqlite::Connection,
        conversation_id: &str,
        entry_number: i64,
        email_id: Option<&str>,
    ) -> rusqlite::Result<()>;

    /// Whether any of these entries is marked.
    fn any_marked(&self, conversation_id: &str, entry_numbers: &[i64]) -> bool;
}

/// Who spoke, and from what device.
#[derive(Clone, Debug)]
pub struct TurnOrigin {
    /// Who is acting. No person means a guest.
    pub actor: Actor,
    /// What the device can do right now.
    pub capabilities: Capabilities,
}

/// Whose conversations are one after another: a person (or the guests) with an assistant.
type SpeakerKey = (AssistantId, Option<PersonId>);

/// Runs typed turns and saves the conversations.
pub struct Conversations {
    assistants: Arc<AssistantStore>,
    providers: AiProviders,
    gateway: Arc<Gateway>,
    store: ConversationStore,
    settings: SqliteSettingStore,
    locks: Mutex<HashMap<SpeakerKey, Arc<tokio::sync::Mutex<()>>>>,
    approval_asker: OnceLock<Arc<dyn ApprovalAsker>>,
    reminder_hook: OnceLock<Arc<dyn ReminderHook>>,
    entry_marks: OnceLock<Arc<dyn EntryMarks>>,
    tool_input_watcher: OnceLock<Arc<dyn ToolInputWatcher>>,
}

impl Conversations {
    /// Conversations kept in `db`, with the time from `clock`.
    pub fn new(
        db: Database,
        clock: Arc<dyn Clock>,
        assistants: Arc<AssistantStore>,
        providers: AiProviders,
        gateway: Arc<Gateway>,
    ) -> Self {
        Self {
            assistants,
            providers,
            gateway,
            settings: SqliteSettingStore::new(db.clone()),
            store: ConversationStore::new(db, clock),
            locks: Mutex::new(HashMap::new()),
            approval_asker: OnceLock::new(),
            reminder_hook: OnceLock::new(),
            entry_marks: OnceLock::new(),
            tool_input_watcher: OnceLock::new(),
        }
    }

    /// Who follows the arguments of tool calls as they arrive. Set once; a
    /// second call changes nothing.
    pub fn set_tool_input_watcher(&self, watcher: Arc<dyn ToolInputWatcher>) {
        let _ = self.tool_input_watcher.set(watcher);
    }

    /// Where the marks of entries are kept. Without one, nothing is marked.
    /// Set once; a second call changes nothing.
    pub fn set_entry_marks(&self, marks: Arc<dyn EntryMarks>) {
        let _ = self.entry_marks.set(marks);
    }

    /// Where the approval reminders are counted. Without one, nothing reminds.
    /// Set once; a second call changes nothing.
    pub fn set_reminder_hook(&self, hook: Arc<dyn ReminderHook>) {
        let _ = self.reminder_hook.set(hook);
    }

    /// The person (none for a guest) of a conversation and the device of its
    /// latest entry. None when the conversation is unknown or has no entry.
    pub fn speaker_and_last_device(
        &self,
        conversation_id: &str,
    ) -> Result<Option<(Option<PersonId>, DeviceId)>, PortError> {
        self.store.speaker_and_last_device(conversation_id)
    }

    /// Remind after silence, when the counters say so: a new assistant line, saved
    /// without moving the conversation's last-active time and sent to the device of
    /// the latest turn. Sending is best effort. When a turn of the same person and
    /// assistant is running, nothing happens: the next tick tries again.
    pub fn send_silence_reminder(&self, conversation_id: &str, sink: Arc<dyn ReplySink>) {
        let Some(hook) = self.reminder_hook.get() else {
            return;
        };
        let found = (|| {
            Ok::<_, PortError>((
                self.store.speaker(conversation_id)?,
                self.store.speaker_and_last_device(conversation_id)?,
            ))
        })();
        let (Some((assistant, person)), Some((_, device))) = (match found {
            Ok(pair) => pair,
            Err(error) => {
                tracing::warn!(%error, "cannot read the conversation to remind");
                return;
            }
        }) else {
            return;
        };
        let lock = self
            .locks
            .lock()
            .unwrap()
            .entry((assistant, person.clone()))
            .or_default()
            .clone();
        let Ok(_one_at_a_time) = lock.try_lock() else {
            return;
        };
        let Some(sentence) = hook.tick(conversation_id, person.as_ref()) else {
            return;
        };
        if let Some(line) = self.save_reminder(conversation_id, &device, sentence) {
            output::Output::new(sink).reminder_line(line, sentence);
        }
    }

    /// Save a reminder as the assistant's next line and return the line number.
    /// It is not saved as an active entry: see `ConversationStore::append_reminder`.
    fn save_reminder(
        &self,
        conversation_id: &str,
        device: &DeviceId,
        sentence: &str,
    ) -> Option<u32> {
        let line = match self.store.lines_used(conversation_id) {
            Ok(used) => used + 1,
            Err(error) => {
                tracing::warn!(%error, "cannot number a reminder");
                return None;
            }
        };
        let saved = self.store.append_reminder(
            conversation_id,
            store::NewEntry {
                role: heem_core::ports::ai::ChatRole::Assistant,
                text: sentence.to_string(),
                tool_calls: Vec::new(),
                tool_call_id: None,
                device: device.clone(),
                was_typed: true,
            },
        );
        match saved {
            Ok(()) => Some(line),
            Err(error) => {
                tracing::warn!(%error, "a reminder was not saved");
                None
            }
        }
    }

    /// Where calls that need an approval are asked. Without one, such a call
    /// is refused. Set once; a second call changes nothing.
    pub fn set_approval_asker(&self, asker: Arc<dyn ApprovalAsker>) {
        let _ = self.approval_asker.set(asker);
    }

    /// The AI providers. A test puts a fake one in here.
    pub fn providers(&self) -> &AiProviders {
        &self.providers
    }

    /// Whether the conversation has stopped: the assistant's memory of it has
    /// run out (the setting's time after its last entry, read now; see
    /// [`Self::memory_for`]). An unknown conversation counts as stopped.
    pub fn has_stopped(&self, conversation_id: &str) -> Result<bool, PortError> {
        let Some(person) = self.store.person_of(conversation_id)? else {
            return Ok(true);
        };
        let memory = self.memory_for(person.as_ref())?;
        self.store.has_stopped(conversation_id, memory)
    }

    /// How long a conversation is remembered for this person (none for a guest
    /// or a speaker who is not recognised: the household's value).
    ///
    /// The setting `conversation_memory_seconds` is read from the tables each
    /// time, so a change takes effect at once. The person's value is used, then
    /// the household's (a device has none; the order is in
    /// `heem_core::settings::resolve`). A value that is not a whole number of
    /// at least 1 (the column also holds 0) is ignored, and the next value in
    /// line is used; above an hour counts as an hour. With no
    /// usable value it is [`DEFAULT_CONVERSATION_MEMORY`]. Only a database
    /// error is returned as the error.
    fn memory_for(&self, person: Option<&PersonId>) -> Result<Duration, PortError> {
        let read = |owner: SettingOwner| -> Result<Option<Value>, PortError> {
            Ok(self
                .settings
                .value(&owner, CONVERSATION_MEMORY_SECONDS)?
                .filter(|value| value.as_u64().is_some_and(|seconds| seconds >= 1)))
        };
        let household = read(SettingOwner::Household)?;
        let person = match person {
            Some(person) => read(SettingOwner::Person(person.clone()))?,
            None => None,
        };
        Ok(resolve(
            CONVERSATION_MEMORY_SECONDS,
            household.as_ref(),
            None,
            person.as_ref(),
        )
        .and_then(|value| value.as_u64())
        .map_or(DEFAULT_CONVERSATION_MEMORY, |seconds| {
            Duration::from_secs(seconds).min(MAX_CONVERSATION_MEMORY)
        }))
    }

    /// Run one typed turn, from the person's words to the end of the answer.
    ///
    /// The envelopes go to `sink` as they happen. Turns of one conversation run one
    /// after another: a second message waits for the first turn to end.
    pub async fn typed(&self, from: TurnOrigin, typed: Typed, sink: Arc<dyn ReplySink>) {
        let words = PersonsWords {
            told_text: typed.text.clone(),
            shown_text: Some(typed.text),
            answers_card: None,
        };
        self.one_turn(from, typed.assistant, words, sink).await;
    }

    /// A turn that starts with a card's answer, in the card's conversation. The
    /// device is shown no line; the history and the model get `told_text`.
    pub async fn answered(
        &self,
        from: TurnOrigin,
        assistant: AssistantId,
        card_id: CardId,
        told_text: String,
        sink: Arc<dyn ReplySink>,
    ) {
        let words = PersonsWords {
            told_text,
            shown_text: None,
            answers_card: Some(card_id),
        };
        self.one_turn(from, assistant, words, sink).await;
    }

    async fn one_turn(
        &self,
        from: TurnOrigin,
        assistant: AssistantId,
        words: PersonsWords,
        sink: Arc<dyn ReplySink>,
    ) {
        let key = (assistant.clone(), from.actor.person.clone());
        let lock = self.locks.lock().unwrap().entry(key).or_default().clone();
        let _one_at_a_time = lock.lock().await;
        self.run_turn(&from, &assistant, &words, sink).await;
    }

    /// Run the turn that follows a settled approval, in the conversation the
    /// approval was asked in. There is no typed line. It waits for the turn of the
    /// same person and assistant that may still be running.
    pub async fn after_approval(
        &self,
        from: TurnOrigin,
        settled: SettledApproval,
        sink: Arc<dyn ReplySink>,
    ) {
        let ApprovalOrigin::Conversation {
            conversation_id, ..
        } = &settled.request.origin
        else {
            tracing::info!(
                "approval {} was asked in the background: no turn follows",
                settled.approval_id
            );
            return;
        };
        let key = (
            settled.request.asked_by_assistant.clone(),
            from.actor.person.clone(),
        );
        let lock = self.locks.lock().unwrap().entry(key).or_default().clone();
        let _one_at_a_time = lock.lock().await;
        self.run_approval_turn(&from, &settled, conversation_id, sink)
            .await;
    }
}
