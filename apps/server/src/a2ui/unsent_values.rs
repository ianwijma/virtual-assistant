//! What stands on open cards that were not sent. A person can tick something and
//! then just go on talking: the assistant hears it with their next words.

use std::sync::{Mutex, PoisonError};

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::a2ui::CardEntered;
use heem_protocol::ids::{CardId, DeviceId, PersonId};
use serde_json::json;

use super::CardService;
use super::answer::ANSWER_LIMIT;

/// How many cards are remembered. The oldest go first.
const CARD_LIMIT: usize = 64;

/// One open card with what was entered on it.
#[derive(Clone)]
struct UnsentCard {
    card_id: CardId,
    conversation_id: String,
    /// Whose card it is. No person is a guest.
    person: Option<PersonId>,
    /// Where it is shown.
    device: DeviceId,
    from_outside: bool,
    /// As JSON: no value can start a line of its own and read as anything else.
    entered: String,
}

impl UnsentCard {
    /// Whether it is this one's. Guests have no name to tell them apart, and share a
    /// conversation across devices: a guest's card is only that of its own device.
    fn is_of(&self, actor: &Actor) -> bool {
        self.person == actor.person && (self.person.is_some() || self.device == actor.device)
    }
}

/// Kept in memory, forgotten on restart: the card still holds it, and its button
/// sends it.
#[derive(Default)]
pub(super) struct UnsentValues(Mutex<Vec<UnsentCard>>);

impl UnsentValues {
    fn put(&self, card: UnsentCard) {
        let mut cards = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        cards.retain(|known| known.card_id != card.card_id);
        cards.push(card);
        let too_many = cards.len().saturating_sub(CARD_LIMIT);
        cards.drain(..too_many);
    }

    pub(super) fn forget(&self, card_id: &CardId) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|card| card.card_id != *card_id);
    }

    fn of(&self, conversation_id: &str, actor: &Actor) -> Vec<UnsentCard> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|card| card.conversation_id == conversation_id && card.is_of(actor))
            .cloned()
            .collect()
    }
}

/// What the model hears before the person's next words.
pub struct UnsentOnCards {
    pub told_text: String,
    /// One of the cards was made from content from outside the house.
    pub from_outside: bool,
}

impl CardService {
    /// A person entered something on a card and did not send it. Taken only from who
    /// may answer the card. Nothing is kept of a card with a password field, whatever
    /// the device sends. False when the card is not theirs.
    pub fn entered(&self, actor: &Actor, entered: &CardEntered) -> Result<bool, PortError> {
        let card = self
            .open_cards
            .open_card(&entered.card_id, &entered.assistant, actor.person.as_ref())?
            .filter(|card| card.person.is_some() || card.device == actor.device);
        let Some(card) = card else {
            return Ok(false);
        };
        let values = json!(entered.entered_values).to_string();
        if card.asks_password || values.len() > ANSWER_LIMIT {
            self.unsent_values.forget(&entered.card_id);
            return Ok(true);
        }
        self.unsent_values.put(UnsentCard {
            card_id: card.card_id,
            conversation_id: card.conversation_id,
            person: card.person,
            device: card.device,
            from_outside: card.from_outside,
            entered: values,
        });
        Ok(true)
    }

    /// What stands on the open cards of a conversation, for the next turn of `actor`.
    pub fn unsent_on_cards(&self, conversation_id: &str, actor: &Actor) -> Option<UnsentOnCards> {
        let mut lines = Vec::new();
        let mut from_outside = false;
        for card in self.unsent_values.of(conversation_id, actor) {
            // Asked now: the values can have come in while the card was being answered.
            let is_open = self
                .open_cards
                .shown_card(&card.card_id)
                .is_ok_and(|shown| shown.is_some_and(|shown| !shown.is_answered));
            if !is_open {
                self.unsent_values.forget(&card.card_id);
                continue;
            }
            from_outside |= card.from_outside;
            lines.push(format!(
                "On the card {} now stands, exactly as entered and not sent yet: {}",
                card.card_id.0, card.entered
            ));
        }
        (!lines.is_empty()).then(|| UnsentOnCards {
            told_text: lines.join("\n"),
            from_outside,
        })
    }
}
