//! The cards that are out on a device, waiting for a person to press a button.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use heem_core::ports::PortError;
use heem_protocol::ids::{AssistantId, CardId, DeviceId, PersonId};

use super::answer::answer_opening;
use super::catalogue::Catalogues;
use super::draft::CardDraft;
use super::show_tool::SHOW_TOOL;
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
    pub action_names: BTreeSet<String>,
}

/// Where open cards are noted.
pub trait OpenCardStore: Send + Sync {
    fn note_open(&self, card: OpenCard) -> Result<(), PortError>;
    /// The card with this id, when it is of this assistant and this person.
    /// Nobody else finds it.
    fn open_card(
        &self,
        card_id: &CardId,
        assistant: &AssistantId,
        person: Option<&PersonId>,
    ) -> Result<Option<OpenCard>, PortError>;
    /// Take the card's one answer. False when it was taken already. Of two calls
    /// at the same time only one gets true.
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

    fn open_card(
        &self,
        card_id: &CardId,
        assistant: &AssistantId,
        person: Option<&PersonId>,
    ) -> Result<Option<OpenCard>, PortError> {
        Ok(self
            .cards()
            .open
            .get(card_id)
            .filter(|card| card.assistant == *assistant && card.person.as_ref() == person)
            .cloned())
    }

    fn note_answered(&self, card_id: &CardId) -> Result<bool, PortError> {
        Ok(self.cards().answered.insert(card_id.clone()))
    }
}

/// Open cards in memory first, and then in the history, which holds them over a
/// restart. A guest's cards are in memory only, as the history does not tell one
/// guest from another.
pub(super) struct ConversationOpenCards {
    memory: InMemoryOpenCards,
    history: ConversationStore,
    catalogues: Arc<Catalogues>,
}

impl ConversationOpenCards {
    pub(super) fn new(history: ConversationStore, catalogues: Arc<Catalogues>) -> Self {
        Self {
            memory: InMemoryOpenCards::default(),
            history,
            catalogues,
        }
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
            &answer_opening(card_id),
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
    ) -> Result<Option<OpenCard>, PortError> {
        match (self.memory.open_card(card_id, assistant, person)?, person) {
            (None, Some(person)) => self.restore(card_id, assistant, person),
            (card, _) => Ok(card),
        }
    }

    fn note_answered(&self, card_id: &CardId) -> Result<bool, PortError> {
        self.memory.note_answered(card_id)
    }
}
