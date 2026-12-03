//! The typed conversation: a person types, the assistant answers, and the reply
//! streams back to the device as it grows.

mod output;
pub mod providers;
pub mod store;
#[cfg(test)]
mod tests;
mod turn;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::{Actor, Role};
use heem_modules::Gateway;
use heem_protocol::Envelope;
use heem_protocol::ids::{AssistantId, PersonId};
use heem_protocol::session::Capabilities;
use heem_protocol::voice::Typed;

pub use providers::{AiProviders, OPENROUTER_VAULT_SECRET_NAME};
use store::ConversationStore;

use crate::assistants::AssistantStore;
use crate::db::Database;

/// How long a conversation is remembered after its last entry. The setting for
/// this comes with a later package.
pub const CONVERSATION_MEMORY: Duration = Duration::from_secs(2 * 60);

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

/// Looks up what a person may do in the household, as it is right now.
pub trait PersonRoles: Send + Sync {
    /// The person's role, or `None` when the person is unknown or removed.
    fn role_of(&self, person: &PersonId) -> Result<Option<Role>, PortError>;
}

/// Where a turn's messages to the device go, as they happen.
pub trait ReplySink: Send + Sync {
    /// Send an envelope to the device. Its `id` is a placeholder: the connection
    /// numbers it when it writes it out. `re` is not set.
    fn send(&self, envelope: Envelope);

    /// Events were stored (for example a tool added a list item): the devices
    /// should be told. Does nothing by default.
    fn events_changed(&self) {}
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
    person_roles: Arc<dyn PersonRoles>,
    store: ConversationStore,
    locks: Mutex<HashMap<SpeakerKey, Arc<tokio::sync::Mutex<()>>>>,
}

impl Conversations {
    /// Conversations kept in `db`, with the time from `clock`.
    pub fn new(
        db: Database,
        clock: Arc<dyn Clock>,
        assistants: Arc<AssistantStore>,
        providers: AiProviders,
        gateway: Arc<Gateway>,
        person_roles: Arc<dyn PersonRoles>,
    ) -> Self {
        Self {
            assistants,
            providers,
            gateway,
            person_roles,
            store: ConversationStore::new(db, clock),
            locks: Mutex::new(HashMap::new()),
        }
    }

    /// The AI providers. A test puts a fake one in here.
    pub fn providers(&self) -> &AiProviders {
        &self.providers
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
}
