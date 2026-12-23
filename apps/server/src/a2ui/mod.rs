//! Cards an assistant composes: the model writes one in A2UI Express, the
//! server checks and compiles it, and the device that asked draws it.
//!
//! Text from a model is not trusted, and the text of a card and what a person
//! entered never reach a log.

mod address_check;
mod answer;
mod catalogue;
mod draft;
mod open_cards;
mod screen_text_reader;
mod show_tool;
mod text_limits;
mod type_check;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_core::ports::tool::{Tool, ToolContext};
use heem_protocol::a2ui::{CardAnswer, CardAnswerOutcome, ComposedCard};
use heem_protocol::ids::{CardId, DeviceId};
use heem_protocol::{Envelope, MessageId};

pub use answer::answer_text;
pub use draft::{CardDraft, CardMistake, CheckedCard};
pub use open_cards::{InMemoryOpenCards, OpenCard, OpenCardStore};

use crate::connection::Registry;
use crate::conversation::ToolInputWatcher;
use crate::conversation::store::ConversationStore;
use catalogue::Catalogues;
use open_cards::ConversationOpenCards;

/// How many cards of one device may be in the making at once.
const DRAFT_LIMIT: usize = 8;

/// The drafts of each device, by the index of the call that writes them.
type Drafts = HashMap<DeviceId, BTreeMap<u32, CardDraft>>;

/// The composed cards of the server.
pub struct CardService {
    catalogues: Arc<Catalogues>,
    drafts: Mutex<Drafts>,
    open_cards: Arc<dyn OpenCardStore>,
    registry: Arc<Registry>,
}

impl CardService {
    /// # Panics
    ///
    /// When the catalogue files built into the server cannot be read, which a
    /// test rules out.
    pub fn new(registry: Arc<Registry>, history: ConversationStore) -> Arc<Self> {
        let catalogues =
            Arc::new(Catalogues::load().expect("the built in catalogues can be read"));
        Arc::new(Self {
            open_cards: Arc::new(ConversationOpenCards::new(history, catalogues.clone())),
            catalogues,
            drafts: Mutex::default(),
            registry,
        })
    }

    /// The tool `screen.show`.
    pub fn tool(self: &Arc<Self>) -> Arc<dyn Tool> {
        Arc::new(show_tool::ShowTool {
            service: self.clone(),
        })
    }

    /// The text for the model of a person's answer, when the card and the
    /// answer hold. It takes nothing yet: see [`Self::take_answer`].
    pub fn answer(
        &self,
        actor: &Actor,
        answer: &CardAnswer,
    ) -> Result<String, CardAnswerOutcome> {
        let card = self
            .open_cards
            .open_card(&answer.card_id, &answer.assistant, actor.person.as_ref())
            .map_err(|error| {
                tracing::warn!(%error, "a card could not be looked up");
                CardAnswerOutcome::Busy
            })?;
        // Guests have no name to tell them apart: a guest's card is answered on
        // the device it was sent to.
        let card = card.filter(|card| card.person.is_some() || card.device == actor.device);
        answer_text(answer, actor.person.as_ref(), card.as_ref())
    }

    /// Take the card's one answer. False when it was taken already.
    pub fn take_answer(&self, card_id: &CardId) -> Result<bool, PortError> {
        self.open_cards.note_answered(card_id)
    }

    /// How many messages the cards in the making on a device hold back: what
    /// has compiled while the model is still writing.
    pub fn messages_in_drafts(&self, device: &DeviceId) -> usize {
        self.drafts()
            .get(device)
            .map_or(0, |of_device| {
                of_device.values().map(CardDraft::held_messages).sum()
            })
    }

    fn drafts(&self) -> MutexGuard<'_, Drafts> {
        self.drafts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Check a whole card text, without showing it.
    fn check(&self, screen_text: &str) -> Result<CheckedCard, CardMistake> {
        let mut draft = CardDraft::new(self.catalogues.clone());
        draft.push_text(screen_text);
        draft.finish()
    }

    /// The draft of this text: the one made while it streamed, or a new one
    /// when there is none, as with a model that gives its calls whole.
    fn take_draft(&self, device: &DeviceId, screen_text: &str) -> CardDraft {
        let streamed = self.drafts().get_mut(device).and_then(|of_device| {
            let call_index = *of_device
                .iter()
                .find(|(_, draft)| draft.screen_text() == screen_text)?
                .0;
            of_device.remove(&call_index)
        });
        streamed.unwrap_or_else(|| {
            let mut draft = CardDraft::new(self.catalogues.clone());
            draft.push_text(screen_text);
            draft
        })
    }

    /// Check a card, note it as open and send it to the device.
    fn show(&self, ctx: &ToolContext, screen_text: &str) -> Result<CardId, PortError> {
        let draft = self.take_draft(&ctx.actor.device, screen_text);
        let card_id = draft.card_id().clone();
        let card = draft
            .finish()
            .map_err(|mistake| PortError::refused(mistake.message))?;
        self.open_cards.note_open(OpenCard {
            card_id: card_id.clone(),
            assistant: ctx.assistant.clone(),
            person: ctx.actor.person.clone(),
            device: ctx.actor.device.clone(),
            action_names: card.action_names,
        })?;
        let envelope = Envelope::new(
            MessageId(0),
            &ComposedCard {
                card_id: card_id.clone(),
                assistant: ctx.assistant.clone(),
                a2ui_messages: card.a2ui_messages,
            },
        )
        .map_err(|_| PortError::other("the card could not be sent"))?;
        self.registry.send_to_device(&ctx.actor.device, envelope);
        Ok(card_id)
    }
}

impl ToolInputWatcher for CardService {
    fn piece(&self, device: &DeviceId, call_index: u32, tool_name: &str, piece: &str) {
        if tool_name != show_tool::SHOW_TOOL {
            return;
        }
        let mut drafts = self.drafts();
        let of_device = drafts.entry(device.clone()).or_default();
        // The next step of a turn counts its calls from the start again.
        if of_device.get(&call_index).is_some_and(CardDraft::is_closed) {
            of_device.remove(&call_index);
        }
        if of_device.len() >= DRAFT_LIMIT && !of_device.contains_key(&call_index) {
            return;
        }
        of_device
            .entry(call_index)
            .or_insert_with(|| CardDraft::new(self.catalogues.clone()))
            .push(piece);
    }

    fn turn_ended(&self, device: &DeviceId) {
        self.drafts().remove(device);
    }
}

#[cfg(test)]
mod tests;
