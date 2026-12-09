//! The typed conversation: a person types, the assistant answers, and the reply
//! streams back to the device as it grows.

mod output;
pub mod providers;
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
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use heem_protocol::session::Capabilities;
use heem_protocol::voice::Typed;
use serde_json::Value;

pub use providers::{AiProviders, OPENROUTER, OPENROUTER_VAULT_SECRET_NAME};
use store::ConversationStore;

use crate::assistants::AssistantStore;
use crate::db::Database;
use crate::settings::SqliteSettingStore;

/// How long a conversation is remembered after its last entry, when no value is set.
pub const CONVERSATION_MEMORY: Duration = Duration::from_secs(2 * 60);

/// The longest a conversation is remembered: a larger value is read as this.
pub const MAX_CONVERSATION_MEMORY: Duration = Duration::from_secs(60 * 60);

/// The most model requests one turn may make (25). The last one is sent without
/// tools, so the model must answer in words.
pub const STEP_LIMIT: usize = 25;

// The sentences below are fixed: decisions 1015 and 1022 in docs/decisions.md. The
// instructions text is decision 1017 (a stand-in until the harness package) and 1021.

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
        let Some((person, device)) = self.store.speaker_and_last_device(conversation_id)? else {
            return Ok(true);
        };
        self.store
            .has_stopped(conversation_id, self.memory_for(person.as_ref(), &device))
    }

    /// How long a conversation is remembered for this speaker on this device.
    ///
    /// The setting `conversation_memory_seconds` is read from the tables each
    /// time, so a change takes effect at once. A value that is not a whole
    /// number of at least 1 is ignored, and the next value in line is used (the
    /// order is in `heem_core::settings::resolve`); above an hour counts as an
    /// hour. With no usable value it is [`CONVERSATION_MEMORY`]. A value that
    /// cannot be read is logged and skipped, it never fails a turn.
    fn memory_for(&self, person: Option<&PersonId>, device: &DeviceId) -> Duration {
        let read = |owner: SettingOwner| -> Option<Value> {
            match self.settings.value(&owner, CONVERSATION_MEMORY_SECONDS) {
                Ok(found) => found
                    .map(|(value, _version)| value)
                    .filter(|value| value.as_u64().is_some_and(|seconds| seconds >= 1)),
                Err(error) => {
                    tracing::warn!(%error, "could not read how long a conversation is remembered");
                    None
                }
            }
        };
        let household = read(SettingOwner::Household);
        let device = read(SettingOwner::Device(device.clone()));
        let person = person.and_then(|person| read(SettingOwner::Person(person.clone())));
        resolve(
            CONVERSATION_MEMORY_SECONDS,
            household.as_ref(),
            device.as_ref(),
            person.as_ref(),
        )
        .and_then(|value| value.as_u64())
        .map_or(CONVERSATION_MEMORY, |seconds| {
            Duration::from_secs(seconds).min(MAX_CONVERSATION_MEMORY)
        })
    }

    /// Run one typed turn, from the person's words to the end of the answer.
    ///
    /// The envelopes go to `sink` as they happen. Turns of one conversation run one
    /// after another: a second message waits for the first turn to end.
    pub async fn typed(&self, from: TurnOrigin, typed: Typed, sink: Arc<dyn ReplySink>) {
        let key = (typed.assistant.clone(), from.actor.person.clone());
        let lock = self.locks.lock().unwrap().entry(key).or_default().clone();
        let _one_at_a_time = lock.lock().await;
        self.run_turn(&from, &typed, sink).await;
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
