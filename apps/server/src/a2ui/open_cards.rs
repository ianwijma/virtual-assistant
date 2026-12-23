//! The cards that are out on a device, waiting for a person to press a button.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::{Mutex, PoisonError};

use heem_core::ports::PortError;
use heem_protocol::ids::{AssistantId, CardId, DeviceId, PersonId};

/// A card that was sent. It has no `Debug` form, as its action names are the
/// card's own text.
#[derive(Clone, PartialEq, Eq)]
pub struct OpenCard {
    pub card_id: CardId,
    pub assistant: AssistantId,
    /// No person is a guest.
    pub person: Option<PersonId>,
    pub device: DeviceId,
    pub action_names: BTreeSet<String>,
}

/// Where open cards are noted.
pub trait OpenCardStore: Send + Sync {
    fn note_open(&self, card: OpenCard) -> Result<(), PortError>;
    fn open_card(&self, card_id: &CardId) -> Result<Option<OpenCard>, PortError>;
    /// False when it was answered already.
    fn note_answered(&self, card_id: &CardId) -> Result<bool, PortError>;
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

    fn open_card(&self, card_id: &CardId) -> Result<Option<OpenCard>, PortError> {
        Ok(self.cards().open.get(card_id).cloned())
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
}
