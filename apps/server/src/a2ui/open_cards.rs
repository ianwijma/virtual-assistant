//! The cards that are out on a device, waiting for a person to press a button.

use std::collections::{BTreeSet, HashMap, HashSet};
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

#[derive(Default)]
struct Cards {
    open: HashMap<CardId, OpenCard>,
    answered: HashSet<CardId>,
}

/// Open cards in memory: they are forgotten on restart.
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
        self.cards().open.insert(card.card_id.clone(), card);
        Ok(())
    }

    fn open_card(&self, card_id: &CardId) -> Result<Option<OpenCard>, PortError> {
        Ok(self.cards().open.get(card_id).cloned())
    }

    fn note_answered(&self, card_id: &CardId) -> Result<bool, PortError> {
        Ok(self.cards().answered.insert(card_id.clone()))
    }
}
