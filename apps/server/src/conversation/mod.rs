//! The typed conversation: a person types, the assistant answers, and the reply
//! streams back to the device as it grows.

mod kept;
#[cfg(test)]
mod kept_tests;
mod on_device;
mod output;
pub mod providers;
mod request_notes;
mod spoken;
pub mod store;
#[cfg(test)]
mod tests;
mod turn;
mod used_tools;
mod vendor_turn;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use heem_core::approvals::{ApprovalOrigin, ApprovalRequest, SettledApproval};
use heem_core::notifications::LocalCalendar;
use heem_core::ports::PortError;
use heem_core::ports::ai::ChatRole;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::Actor;
use heem_modules::Gateway;
use heem_protocol::Envelope;
use heem_protocol::conversations::ChosenConversation;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use heem_protocol::session::Capabilities;
use heem_protocol::voice::Typed;
use serde_json::Value;

pub use kept::NO_SUCH_CONVERSATION;
pub use providers::{AiProviders, OPENROUTER, OPENROUTER_VAULT_SECRET_NAME};
pub use spoken::{SpokenEnding, SpokenTurn};
use store::ConversationStore;
pub(crate) use used_tools::TimedOutTools;
pub use used_tools::{ToolsToldCheck, UsedTools};
pub use vendor_turn::{VendorTurn, VendorTurnStart, VendorTurns};

use crate::a2ui::UnsentOnCards;
use crate::assistants::AssistantStore;
use crate::db::Database;
use crate::harness::instructions::DeviceElsewhere;
use crate::harness::who_talks::WhoTalks;
use crate::voice::VoiceTimelines;

/// A conversation stops this long after its last entry: its unanswered approvals run out
/// (decision 1504), and a typed one is over. One that is open by voice goes on until that
/// closes.
pub const CONVERSATION_STOPS_AFTER: Duration = Duration::from_secs(2 * 60);

/// The most model requests one turn may make (25). The last one is sent without
/// tools, so the model must answer in words.
pub const STEP_LIMIT: usize = 25;

// The sentences below are fixed: decisions 1015 and 1022 in docs/decisions.md. The
// model's instructions come from the harness (decision 1205).

/// Said when something goes wrong. When part of the answer was already shown, it
/// is added to the end of that line.
pub(crate) const FAILED_SENTENCE: &str = "Sorry, something went wrong.";

/// Said in its place when the model took too long (decision 2440).
pub(crate) const TOOK_TOO_LONG_SENTENCE: &str = "Sorry, that took too long. Please try again.";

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

    /// Whether the person answers this one on a device of their own, and not on the one
    /// it is asked on. Refused when they have none: then nothing is to be asked. It is
    /// answered where it is asked by default.
    fn answered_on_own_device(&self, _request: &ApprovalRequest) -> Result<bool, PortError> {
        Ok(false)
    }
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
    /// A turn started to ask the model.
    fn turn_started(&self, turn: WatchedTurn);

    /// The model is asked again, or for the first time. What failed before
    /// this may be written again from now on.
    fn step_started(&self, turn_id: &str);

    /// The turn has read text from outside the house: what it calls from now
    /// on is made with it.
    fn turn_read_outside(&self, turn_id: &str);

    /// The same for a vendor's turn, which is known by its conversation when
    /// it reads.
    fn conversation_read_outside(&self, conversation_id: &str);

    /// The next piece of the arguments of a call. `call_index` counts the
    /// calls of one reply of the model.
    fn piece(&self, turn_id: &str, call_index: u32, tool_name: &str, piece: &str);

    /// A call came back without doing its work: refused, or failed.
    fn call_failed(&self, turn_id: &str, tool_name: &str);

    /// The turn ended, however it ended.
    fn turn_ended(&self, turn_id: &str);
}

/// A running turn, as a watcher knows it.
#[derive(Clone)]
pub struct WatchedTurn {
    /// Made when the turn starts, its own.
    pub turn_id: String,
    pub device: DeviceId,
    pub assistant: AssistantId,
    /// No person is a guest.
    pub person: Option<PersonId>,
    pub conversation_id: String,
    /// The conversation holds content from outside the house.
    pub read_outside: bool,
    /// The id of the voice request, for a spoken turn.
    pub request_id: Option<String>,
    /// The person did not speak, and the answer is read aloud: the reply to the button of a
    /// card from a spoken conversation.
    pub is_read_aloud: bool,
}

/// What a turn starts with.
pub struct PersonsWords {
    /// What the history and the model get.
    pub told_text: String,
    /// The line the device is shown as the person's own. `None`: no line.
    pub shown_text: Option<String>,
    /// The email the words point at, read into the turn.
    pub opened_email: Option<OpenedEmail>,
    /// The conversation they chose. `None`: the one that goes on, or a new one.
    pub conversation: Option<ChosenConversation>,
}

/// An email the person pointed at. The turn holds it as a reading by
/// `email_read`: it is text from outside the house.
pub struct OpenedEmail {
    /// The email's id.
    pub email_id: String,
    /// What the reading gives the model.
    pub read_result: Value,
    /// What the server tells the model to do with it, in this turn only.
    pub server_note: Option<&'static str>,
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
    /// False when the actor only started the conversation and another voice may have
    /// spoken this turn: then "me" and "my phone" are nobody's.
    pub speaker_is_known: bool,
}

/// Whose conversations are one after another: a person (or the guests) with an assistant.
type SpeakerKey = (AssistantId, Option<PersonId>);

/// The one turn a person has with an assistant at a time, while it is held.
pub struct SpeakerTurn(#[allow(dead_code)] tokio::sync::OwnedMutexGuard<()>);

/// A card's answer that is in the history, and whose turn is still to run.
pub struct SavedAnswer {
    assistant: AssistantId,
    conversation: String,
    /// Whether the card's conversation was the latest when the answer came.
    was_latest: bool,
    /// When the newest entry before the answer was saved.
    earlier_saved_until: Option<i64>,
    is_read_aloud: bool,
}

impl SavedAnswer {
    /// The caller reads the reply aloud: the model words it so.
    pub fn read_aloud(mut self) -> Self {
        self.is_read_aloud = true;
        self
    }
}

/// Where a device is, when it is in another time zone than home. `None` too when the
/// device did not say.
pub type FindDeviceElsewhere = Box<dyn Fn(&DeviceId) -> Option<DeviceElsewhere> + Send + Sync>;

/// How the household wants its assistants to talk. `None` when it chose nothing.
pub type HouseholdWayOfTalking = Box<dyn Fn() -> Option<String> + Send + Sync>;

/// What the server knows of who a turn is from.
pub type FindWhoTalks = Box<dyn Fn(&TurnOrigin) -> WhoTalks + Send + Sync>;

/// What stands on the open cards of a conversation that was not sent, by its id and who
/// speaks in it now.
pub type FindUnsentOnCards = Box<dyn Fn(&str, &Actor) -> Option<UnsentOnCards> + Send + Sync>;

/// Runs typed turns and saves the conversations.
pub struct Conversations {
    assistants: Arc<AssistantStore>,
    providers: AiProviders,
    gateway: Arc<Gateway>,
    store: ConversationStore,
    clock: Arc<dyn Clock>,
    calendar: OnceLock<Arc<dyn LocalCalendar>>,
    device_elsewhere: OnceLock<FindDeviceElsewhere>,
    household_way_of_talking: OnceLock<HouseholdWayOfTalking>,
    who_talks: OnceLock<FindWhoTalks>,
    unsent_on_cards: OnceLock<FindUnsentOnCards>,
    on_devices: on_device::DeviceConversations,
    locks: Mutex<HashMap<SpeakerKey, Arc<tokio::sync::Mutex<()>>>>,
    approval_asker: OnceLock<Arc<dyn ApprovalAsker>>,
    reminder_hook: OnceLock<Arc<dyn ReminderHook>>,
    entry_marks: OnceLock<Arc<dyn EntryMarks>>,
    vendor_turns: OnceLock<Arc<dyn VendorTurns>>,
    tool_input_watcher: OnceLock<Arc<dyn ToolInputWatcher>>,
    tools_told_check: OnceLock<ToolsToldCheck>,
    vendor_used_tools: used_tools::VendorUsedTools,
    /// Where a typed request is kept for the request list. The voice loop keeps
    /// the spoken ones.
    timelines: VoiceTimelines,
    waiting_notes: request_notes::WaitingNotes,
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
            store: ConversationStore::new(db.clone(), clock.clone()),
            timelines: VoiceTimelines::new(db, clock.clone()),
            waiting_notes: request_notes::WaitingNotes::default(),
            clock,
            calendar: OnceLock::new(),
            device_elsewhere: OnceLock::new(),
            household_way_of_talking: OnceLock::new(),
            who_talks: OnceLock::new(),
            unsent_on_cards: OnceLock::new(),
            on_devices: on_device::DeviceConversations::default(),
            locks: Mutex::new(HashMap::new()),
            approval_asker: OnceLock::new(),
            reminder_hook: OnceLock::new(),
            entry_marks: OnceLock::new(),
            vendor_turns: OnceLock::new(),
            tool_input_watcher: OnceLock::new(),
            tools_told_check: OnceLock::new(),
            vendor_used_tools: used_tools::VendorUsedTools::default(),
        }
    }

    /// The household's calendar: each turn tells the model the day and the time
    /// there. Without one the model is not told. Set once; a second call changes
    /// nothing.
    pub fn set_calendar(&self, calendar: Arc<dyn LocalCalendar>) {
        let _ = self.calendar.set(calendar);
    }

    /// Who knows which devices are in another time zone than home. A turn also tells the
    /// model the zone and the time there. Set once; a second call changes nothing.
    pub fn set_device_elsewhere(&self, find: FindDeviceElsewhere) {
        let _ = self.device_elsewhere.set(find);
    }

    /// Who knows what stands on the open cards of a conversation: its next turn hears
    /// it. Set once; a second call changes nothing.
    pub fn set_unsent_on_cards(&self, find: FindUnsentOnCards) {
        let _ = self.unsent_on_cards.set(find);
    }

    /// How the household wants its assistants to talk, read for every turn. Set once; a
    /// second call changes nothing.
    pub fn set_household_way_of_talking(&self, read: HouseholdWayOfTalking) {
        let _ = self.household_way_of_talking.set(read);
    }

    /// Who knows who a turn is from: every turn tells the model. Set once; a second call
    /// changes nothing.
    pub fn set_who_talks(&self, find: FindWhoTalks) {
        let _ = self.who_talks.set(find);
    }

    /// Where the turns of an assistant whose provider is a vendor's tool (Claude
    /// Code, Codex) run. Without one, such a turn fails as for a provider that is
    /// not set up. Set once; a second call changes nothing.
    pub fn set_vendor_turns(&self, turns: Arc<dyn VendorTurns>) {
        let _ = self.vendor_turns.set(turns);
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
    /// assistant is running, nothing happens: the next tick tries again. A conversation
    /// that was ended is not reminded in: the device shows it no more.
    pub fn send_silence_reminder(&self, conversation_id: &str, sink: Arc<dyn ReplySink>) {
        let Some(hook) = self.reminder_hook.get() else {
            return;
        };
        match self.store.was_ended(conversation_id) {
            Ok(false) => {}
            Ok(true) => return,
            Err(error) => {
                tracing::warn!(%error, "cannot read the conversation to remind");
                return;
            }
        }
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
            .entry((assistant.clone(), person.clone()))
            .or_default()
            .clone();
        let Ok(_one_at_a_time) = lock.try_lock() else {
            return;
        };
        let Some(sentence) = hook.tick(conversation_id, person.as_ref()) else {
            return;
        };
        if let Some(line) = self.save_reminder(conversation_id, &device, sentence) {
            output::Output::new(sink)
                .with_assistant(&assistant)
                .reminder_line(line, sentence);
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
                shown_text: None,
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

    /// Whether the conversation has stopped: [`CONVERSATION_STOPS_AFTER`] after its last
    /// entry. An unknown conversation counts as stopped.
    pub fn has_stopped(&self, conversation_id: &str) -> Result<bool, PortError> {
        self.store.has_stopped(conversation_id)
    }

    /// Run one typed turn, from the person's words to the end of the answer.
    ///
    /// The envelopes go to `sink` as they happen. Turns of one conversation run one
    /// after another: a second message waits for the first turn to end.
    pub async fn typed(&self, from: TurnOrigin, typed: Typed, sink: Arc<dyn ReplySink>) {
        let words = PersonsWords {
            told_text: typed.text.clone(),
            shown_text: Some(typed.text),
            opened_email: None,
            conversation: typed.conversation,
        };
        let speaker = self
            .speaker_turn(&typed.assistant, from.actor.person.as_ref())
            .await;
        self.started_with(speaker, from, &typed.assistant, words, sink)
            .await;
    }

    /// Run one turn that starts with these words, typed or made by the server,
    /// once the speaker's turn is held.
    pub async fn started_with(
        &self,
        speaker: SpeakerTurn,
        from: TurnOrigin,
        assistant: &AssistantId,
        words: PersonsWords,
        sink: Arc<dyn ReplySink>,
    ) {
        let _speaker = speaker;
        self.run_turn(&from, assistant, &words, sink).await;
    }

    /// Wait until no turn of this person with this assistant runs, and keep it
    /// that way while the answer is held.
    pub async fn speaker_turn(
        &self,
        assistant: &AssistantId,
        person: Option<&PersonId>,
    ) -> SpeakerTurn {
        let key = (assistant.clone(), person.cloned());
        let lock = self.locks.lock().unwrap().entry(key).or_default().clone();
        SpeakerTurn(lock.lock_owned().await)
    }

    /// Save a card's answer as the person's entry in the card's conversation,
    /// before it is said to be accepted. `speaker` keeps it after the turn that
    /// made the card. `note` writes down the entry in the same transaction and
    /// says no when the card has an answer: `None`, and nothing is saved. An
    /// answer to a card made from outside content gets its mark. The device is
    /// shown no line.
    #[allow(clippy::too_many_arguments)]
    pub fn save_answer(
        &self,
        _speaker: &SpeakerTurn,
        from: &TurnOrigin,
        assistant: &AssistantId,
        conversation: &str,
        told_text: &str,
        from_outside: bool,
        note: &dyn Fn(&rusqlite::Connection, i64) -> rusqlite::Result<bool>,
    ) -> Result<Option<SavedAnswer>, PortError> {
        let person = from.actor.person.as_ref();
        let speaker = self.store.speaker(conversation)?;
        if speaker != Some((assistant.clone(), person.cloned())) {
            return Err(PortError::not_found("the card's conversation is not found"));
        }
        let found = self
            .assistants
            .get(assistant)?
            .ok_or_else(|| PortError::refused("the assistant does not exist"))?;
        if turn::refusal(&from.actor, &found).is_some() {
            return Err(PortError::refused(
                "the assistant does not serve this answer",
            ));
        }
        let was_latest = self
            .store
            .latest_conversation(assistant, person)?
            .as_deref()
            == Some(conversation);
        let marks = match self.entry_marks.get() {
            _ if !from_outside => None,
            Some(marks) => Some(marks.as_ref()),
            None => {
                return Err(PortError::other(
                    "text from outside was not saved: there is nowhere to keep its mark",
                ));
            }
        };
        let earlier_saved_until = self.store.last_entry_at(conversation)?;
        let saved = self.store.append_answer(
            conversation,
            store::NewEntry {
                // A press shows no line.
                shown_text: Some(String::new()),
                ..turn::entry(from, ChatRole::User, told_text.to_string())
            },
            marks,
            note,
        )?;
        Ok(saved.then(|| SavedAnswer {
            assistant: assistant.clone(),
            conversation: conversation.to_string(),
            was_latest,
            earlier_saved_until,
            is_read_aloud: false,
        }))
    }

    /// The turn that follows a saved answer.
    pub async fn answered(
        &self,
        speaker: SpeakerTurn,
        from: TurnOrigin,
        saved: SavedAnswer,
        sink: Arc<dyn ReplySink>,
    ) {
        let _speaker = speaker;
        self.run_answer_turn(&from, saved, sink).await;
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
