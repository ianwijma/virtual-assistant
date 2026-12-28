//! What stands on open cards that were not sent. A person can tick something and
//! then just go on talking: the assistant hears it with their next words.

use std::sync::{Mutex, PoisonError};

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::a2ui::CardEntered;
use heem_protocol::ids::CardId;
use serde_json::json;

use super::CardService;
use super::answer::ANSWER_LIMIT;

/// How many cards are remembered. The oldest go first.
const CARD_LIMIT: usize = 64;

/// One open card with what was entered on it.
struct UnsentCard {
    card_id: CardId,
    conversation_id: String,
    from_outside: bool,
    /// As JSON: no value can start a line of its own and read as anything else.
    entered: String,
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
}

/// What the model hears before the person's next words.
pub struct UnsentOnCards {
    pub told_text: String,
    /// One of the cards was made from content from outside the house.
    pub from_outside: bool,
}

impl CardService {
    /// A person entered something on a card and did not send it. Taken only from who
    /// may answer the card, and only while it is open. False when it is not theirs.
    pub fn entered(&self, actor: &Actor, entered: &CardEntered) -> Result<bool, PortError> {
        let card = self
            .open_cards
            .open_card(&entered.card_id, &entered.assistant, actor.person.as_ref())?
            .filter(|card| card.person.is_some() || card.device == actor.device);
        let Some(card) = card else {
            return Ok(false);
        };
        let is_answered = self
            .open_cards
            .shown_card(&entered.card_id)?
            .is_none_or(|card| card.is_answered);
        let values = json!(entered.entered_values).to_string();
        if is_answered || values.len() > ANSWER_LIMIT {
            self.unsent_values.forget(&entered.card_id);
            return Ok(true);
        }
        self.unsent_values.put(UnsentCard {
            card_id: card.card_id,
            conversation_id: card.conversation_id,
            from_outside: card.from_outside,
            entered: values,
        });
        Ok(true)
    }

    /// What stands on the open cards of a conversation, for its next turn.
    pub fn unsent_on_cards(&self, conversation_id: &str) -> Option<UnsentOnCards> {
        let cards = self
            .unsent_values
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut lines = Vec::new();
        let mut from_outside = false;
        for card in cards
            .iter()
            .filter(|card| card.conversation_id == conversation_id)
        {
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
