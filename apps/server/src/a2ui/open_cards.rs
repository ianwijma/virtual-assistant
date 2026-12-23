//! The cards that are out on a device, waiting for a person to press a button.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use heem_core::ports::PortError;
use heem_protocol::ids::{AssistantId, CardId, DeviceId, PersonId};

use super::catalogue::Catalogues;
use super::draft::CardDraft;
use super::show_tool::{SHOW_TOOL, shown_result};
use crate::conversation::store::ConversationStore;

/// A card that was sent. It has no `Debug` form, as its action names are the
/// card's own text.
#[derive(Clone, PartialEq, Eq)]
pub struct OpenCard {
    pub card_id: CardId,
    pub assistant: AssistantId,
    /// No person is a guest.
    pub person: Option<PersonId>,
    pub device: DeviceId,
    /// The conversation the card was made in, where its answer goes.
    pub conversation_id: String,
    pub action_names: BTreeSet<String>,
}

/// Where open cards are noted.
pub trait OpenCardStore: Send + Sync {
    fn note_open(&self, card: OpenCard) -> Result<(), PortError>;
    /// The card with this id, when it is of this assistant and this person.
    /// Nobody else finds it. `device` is the one that asks.
    fn open_card(
        &self,
        card_id: &CardId,
        assistant: &AssistantId,
        person: Option<&PersonId>,
        device: &DeviceId,
    ) -> Result<Option<OpenCard>, PortError>;
    /// Whether the card's one answer was taken.
    fn is_answered(&self, card_id: &CardId) -> Result<bool, PortError>;
    /// Take the card's one answer. False when it was taken already. Of two calls
    /// at the same time only one gets true.
    fn note_answered(&self, card_id: &CardId) -> Result<bool, PortError>;
    /// A card that never reached its device.
    fn forget(&self, card_id: &CardId) -> Result<(), PortError>;
}

/// How many cards are kept. An older one is forgotten.
pub(super) const OPEN_LIMIT: usize = 1000;
/// How many taken answers are kept. Far more than the cards, so that a card
/// read back after it left memory is still answered.
const ANSWERED_LIMIT: usize = 10 * OPEN_LIMIT;

#[derive(Default)]
struct Cards {
    open: HashMap<CardId, OpenCard>,
    /// The ids in `open`, oldest first.
    open_order: VecDeque<CardId>,
    answered: HashSet<CardId>,
    answered_order: VecDeque<CardId>,
}

/// Open cards in memory: the newest ones, forgotten on restart.
#[derive(Default)]
pub struct InMemoryOpenCards {
    cards: Mutex<Cards>,
}

impl InMemoryOpenCards {
    fn cards(&self) -> std::sync::MutexGuard<'_, Cards> {
        self.cards.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The card, whoever asks.
    fn filtered(
        &self,
        card_id: &CardId,
        assistant: &AssistantId,
        person: Option<&PersonId>,
    ) -> Option<OpenCard> {
        self.cards()
            .open
            .get(card_id)
            .filter(|card| card.assistant == *assistant && card.person.as_ref() == person)
            .cloned()
    }
}

impl OpenCardStore for InMemoryOpenCards {
    fn note_open(&self, card: OpenCard) -> Result<(), PortError> {
        let mut cards = self.cards();
        let card_id = card.card_id.clone();
        if cards.open.insert(card_id.clone(), card).is_none() {
            cards.open_order.push_back(card_id);
        }
        while cards.open.len() > OPEN_LIMIT {
            let Some(oldest) = cards.open_order.pop_front() else {
                break;
            };
            cards.open.remove(&oldest);
        }
        Ok(())
    }

    fn open_card(
        &self,
        card_id: &CardId,
        assistant: &AssistantId,
        person: Option<&PersonId>,
        _device: &DeviceId,
    ) -> Result<Option<OpenCard>, PortError> {
        Ok(self.filtered(card_id, assistant, person))
    }

    fn is_answered(&self, card_id: &CardId) -> Result<bool, PortError> {
        Ok(self.cards().answered.contains(card_id))
    }

    fn note_answered(&self, card_id: &CardId) -> Result<bool, PortError> {
        let mut cards = self.cards();
        if !cards.answered.insert(card_id.clone()) {
            return Ok(false);
        }
        cards.answered_order.push_back(card_id.clone());
        if cards.answered_order.len() > ANSWERED_LIMIT
            && let Some(oldest) = cards.answered_order.pop_front()
        {
            cards.answered.remove(&oldest);
        }
        Ok(true)
    }

    fn forget(&self, card_id: &CardId) -> Result<(), PortError> {
        let mut cards = self.cards();
        cards.open.remove(card_id);
        cards.open_order.retain(|open| open != card_id);
        Ok(())
    }
}

/// How many of a person's conversations with an assistant, the newest first, are
/// searched for a card that is not in memory.
const SEARCHED_CONVERSATIONS: u32 = 200;
/// How often one device can cause such a search within [`SEARCH_WINDOW`]. A
/// card id can be made up, and a search holds the database.
const SEARCH_LIMIT: usize = 10;
const SEARCH_WINDOW: Duration = Duration::from_secs(60);

/// Whether an id has the form the server gives: 128 bits as lowercase hex.
fn is_card_id(card_id: &CardId) -> bool {
    card_id.0.len() == 32
        && card_id
            .0
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Open cards in memory first, and then in the history, which holds them over a
/// restart. A guest's cards are in memory only, as the history does not tell one
/// guest from another.
pub(super) struct ConversationOpenCards {
    memory: InMemoryOpenCards,
    history: ConversationStore,
    catalogues: Arc<Catalogues>,
    /// When each device last caused a search of the history.
    searches: Mutex<HashMap<DeviceId, VecDeque<Instant>>>,
}

impl ConversationOpenCards {
    pub(super) fn new(history: ConversationStore, catalogues: Arc<Catalogues>) -> Self {
        Self {
            memory: InMemoryOpenCards::default(),
            history,
            catalogues,
            searches: Mutex::default(),
        }
    }

    /// Note a search of this device, unless it made too many lately.
    fn may_search(&self, device: &DeviceId) -> bool {
        let mut searches = self.searches.lock().unwrap_or_else(PoisonError::into_inner);
        let made = searches.entry(device.clone()).or_default();
        let now = Instant::now();
        while made
            .front()
            .is_some_and(|at| now.duration_since(*at) >= SEARCH_WINDOW)
        {
            made.pop_front();
        }
        if made.len() >= SEARCH_LIMIT {
            return false;
        }
        made.push_back(now);
        true
    }

    /// Bring a card back from the history into memory. Its actions are known
    /// by compiling its text again.
    fn restore(
        &self,
        card_id: &CardId,
        assistant: &AssistantId,
        person: &PersonId,
    ) -> Result<Option<OpenCard>, PortError> {
        let found = self.history.card_in_history(
            assistant,
            person,
            &card_id.0,
            SHOW_TOOL,
            &shown_result(card_id).to_string(),
            SEARCHED_CONVERSATIONS,
        )?;
        let Some(found) = found else {
            return Ok(None);
        };
        let Some(screen_text) = found.tool_args["screen_text"].as_str() else {
            return Ok(None);
        };
        let mut draft = CardDraft::with_card_id(self.catalogues.clone(), card_id.clone());
        draft.push_text(screen_text);
        let Ok(checked) = draft.finish() else {
            return Ok(None);
        };
        let card = OpenCard {
            card_id: card_id.clone(),
            assistant: assistant.clone(),
            person: Some(person.clone()),
            device: found.device,
            conversation_id: found.conversation_id,
            action_names: checked.action_names,
        };
        if found.answered {
            self.memory.note_answered(card_id)?;
        }
        self.memory.note_open(card.clone())?;
        Ok(Some(card))
    }
}

impl OpenCardStore for ConversationOpenCards {
    fn note_open(&self, card: OpenCard) -> Result<(), PortError> {
        self.memory.note_open(card)
    }

    fn open_card(
        &self,
        card_id: &CardId,
        assistant: &AssistantId,
        person: Option<&PersonId>,
        device: &DeviceId,
    ) -> Result<Option<OpenCard>, PortError> {
        if let Some(card) = self.memory.filtered(card_id, assistant, person) {
            return Ok(Some(card));
        }
        let Some(person) = person.filter(|_| is_card_id(card_id)) else {
            return Ok(None);
        };
        if !self.may_search(device) {
            return Err(PortError::refused("too many unknown cards from one device"));
        }
        self.restore(card_id, assistant, person)
    }

    fn is_answered(&self, card_id: &CardId) -> Result<bool, PortError> {
        self.memory.is_answered(card_id)
    }

    fn note_answered(&self, card_id: &CardId) -> Result<bool, PortError> {
        self.memory.note_answered(card_id)
    }

    fn forget(&self, card_id: &CardId) -> Result<(), PortError> {
        self.memory.forget(card_id)
    }
}
