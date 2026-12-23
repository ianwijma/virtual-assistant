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

use heem_core::ports::permission::Actor;
use heem_core::ports::tool::{Tool, ToolContext};
use heem_core::ports::{PortError, PortErrorKind};
use heem_protocol::a2ui::{CardAnswer, CardAnswerOutcome, ComposedCard};
use heem_protocol::ids::{CardId, DeviceId};
use heem_protocol::{Envelope, MessageId};

pub use answer::answer_text;
pub use draft::{CardDraft, CardMistake, CheckedCard};
pub use open_cards::{InMemoryOpenCards, OpenCard, OpenCardStore};

use crate::connection::Registry;
use crate::conversation::store::ConversationStore;
use crate::conversation::{ToolInputWatcher, WatchedTurn};
use catalogue::Catalogues;
use open_cards::ConversationOpenCards;

/// How many cards of one turn may be in the making at once.
const DRAFT_LIMIT: usize = 8;

/// A turn that is running, with the cards it is writing.
struct RunningTurn {
    turn: WatchedTurn,
    /// By the index of the call that writes each.
    drafts: BTreeMap<u32, CardDraft>,
}

/// The running turns, by their ids.
type Turns = HashMap<String, RunningTurn>;

/// An answer that holds, not yet taken.
pub struct PressedCard {
    /// What the model gets.
    pub told_text: String,
    /// The card's conversation.
    pub conversation_id: String,
}

/// The composed cards of the server.
pub struct CardService {
    catalogues: Arc<Catalogues>,
    turns: Mutex<Turns>,
    open_cards: Arc<dyn OpenCardStore>,
    /// Held while an answer is saved and noted, so that only one can be.
    taking: Mutex<()>,
    registry: Arc<Registry>,
}

impl CardService {
    /// # Panics
    ///
    /// When the catalogue files built into the server cannot be read, which a
    /// test rules out.
    pub fn new(registry: Arc<Registry>, history: ConversationStore) -> Arc<Self> {
        let catalogues = Arc::new(Catalogues::load().expect("the built in catalogues can be read"));
        Arc::new(Self {
            open_cards: Arc::new(ConversationOpenCards::new(history, catalogues.clone())),
            catalogues,
            turns: Mutex::default(),
            taking: Mutex::default(),
            registry,
        })
    }

    /// The tool `screen.show`.
    pub fn tool(self: &Arc<Self>) -> Arc<dyn Tool> {
        Arc::new(show_tool::ShowTool {
            service: self.clone(),
        })
    }

    /// A person's answer, when the card and the answer hold. It takes nothing
    /// yet: see [`Self::take_answer`].
    pub fn answer(
        &self,
        actor: &Actor,
        answer: &CardAnswer,
    ) -> Result<PressedCard, CardAnswerOutcome> {
        let card = self
            .open_cards
            .open_card(
                &answer.card_id,
                &answer.assistant,
                actor.person.as_ref(),
                &actor.device,
            )
            .map_err(|error| {
                tracing::warn!(%error, "a card could not be looked up");
                CardAnswerOutcome::Busy
            })?;
        // Guests have no name to tell them apart: a guest's card is answered on
        // the device it was sent to.
        let card = card.filter(|card| card.person.is_some() || card.device == actor.device);
        let told_text = answer_text(answer, actor.person.as_ref(), card.as_ref())?;
        let card = card.ok_or(CardAnswerOutcome::CardUnknown)?;
        Ok(PressedCard {
            told_text,
            conversation_id: card.conversation_id,
        })
    }

    /// Take the card's one answer: `save` it, and only then note the card as
    /// answered. When saving fails the card stays open.
    pub fn take_answer(
        &self,
        card_id: &CardId,
        save: impl FnOnce() -> Result<(), PortError>,
    ) -> CardAnswerOutcome {
        let _one_at_a_time = self.taking.lock().unwrap_or_else(PoisonError::into_inner);
        let taken = (|| {
            if self.open_cards.is_answered(card_id)? {
                return Ok(CardAnswerOutcome::AlreadyAnswered);
            }
            save()?;
            self.open_cards.note_answered(card_id)?;
            Ok::<_, PortError>(CardAnswerOutcome::Accepted)
        })();
        taken.unwrap_or_else(|error| {
            tracing::warn!(%error, "a card's answer was not taken");
            match error.kind {
                PortErrorKind::NotFound => CardAnswerOutcome::CardUnknown,
                _ => CardAnswerOutcome::Busy,
            }
        })
    }

    /// How many messages the cards in the making on a device hold back: what
    /// has compiled while the model is still writing.
    pub fn messages_in_drafts(&self, device: &DeviceId) -> usize {
        self.turns()
            .values()
            .filter(|running| running.turn.device == *device)
            .flat_map(|running| running.drafts.values())
            .map(CardDraft::held_messages)
            .sum()
    }

    fn turns(&self) -> MutexGuard<'_, Turns> {
        self.turns.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Check a whole card text, without showing it.
    fn check(&self, screen_text: &str) -> Result<CheckedCard, CardMistake> {
        let mut draft = CardDraft::new(self.catalogues.clone());
        draft.push_text(screen_text);
        draft.finish()
    }

    /// The turn that makes a call. A person has one turn at a time with an
    /// assistant, so the three name it.
    fn calling_turn(&self, ctx: &ToolContext) -> Option<WatchedTurn> {
        self.turns()
            .values()
            .map(|running| &running.turn)
            .find(|turn| {
                turn.device == ctx.actor.device
                    && turn.assistant == ctx.assistant
                    && turn.person == ctx.actor.person
            })
            .cloned()
    }

    /// The draft of this text: the one the turn made while it streamed, or a
    /// new one when there is none, as with a model that gives its calls whole.
    fn take_draft(&self, turn_id: &str, screen_text: &str) -> CardDraft {
        let streamed = self.turns().get_mut(turn_id).and_then(|running| {
            let call_index = *running
                .drafts
                .iter()
                .find(|(_, draft)| draft.screen_text() == screen_text)?
                .0;
            running.drafts.remove(&call_index)
        });
        streamed.unwrap_or_else(|| {
            let mut draft = CardDraft::new(self.catalogues.clone());
            draft.push_text(screen_text);
            draft
        })
    }

    /// Check a card, note it as open and send it to the device.
    fn show(&self, ctx: &ToolContext, screen_text: &str) -> Result<CardId, PortError> {
        let Some(turn) = self.calling_turn(ctx) else {
            return Err(PortError::refused(
                "the card was not shown: there is no conversation to answer it in",
            ));
        };
        let draft = self.take_draft(&turn.turn_id, screen_text);
        let card_id = draft.card_id().clone();
        let card = draft
            .finish()
            .map_err(|mistake| PortError::refused(mistake.message))?;
        let envelope = Envelope::new(
            MessageId(0),
            &ComposedCard {
                card_id: card_id.clone(),
                assistant: ctx.assistant.clone(),
                a2ui_messages: card.a2ui_messages,
            },
        )
        .map_err(|_| PortError::other("the card was not shown"))?;
        // Noted first: the answer can come before the send returns.
        self.open_cards.note_open(OpenCard {
            card_id: card_id.clone(),
            assistant: ctx.assistant.clone(),
            person: ctx.actor.person.clone(),
            device: ctx.actor.device.clone(),
            conversation_id: turn.conversation_id,
            action_names: card.action_names,
        })?;
        if !self
            .registry
            .send_to_connected_device(&ctx.actor.device, envelope)
        {
            self.open_cards.forget(&card_id)?;
            return Err(PortError::unavailable(
                "the card was not shown: the device is not connected",
            ));
        }
        Ok(card_id)
    }
}

impl ToolInputWatcher for CardService {
    fn turn_started(&self, turn: WatchedTurn) {
        self.turns().insert(
            turn.turn_id.clone(),
            RunningTurn {
                turn,
                drafts: BTreeMap::new(),
            },
        );
    }

    fn piece(&self, turn_id: &str, call_index: u32, tool_name: &str, piece: &str) {
        if tool_name != show_tool::SHOW_TOOL {
            return;
        }
        let mut turns = self.turns();
        let Some(running) = turns.get_mut(turn_id) else {
            return;
        };
        let drafts = &mut running.drafts;
        // The next step of a turn counts its calls from the start again.
        if drafts.get(&call_index).is_some_and(CardDraft::is_closed) {
            drafts.remove(&call_index);
        }
        if drafts.len() >= DRAFT_LIMIT && !drafts.contains_key(&call_index) {
            return;
        }
        drafts
            .entry(call_index)
            .or_insert_with(|| CardDraft::new(self.catalogues.clone()))
            .push(piece);
    }

    fn turn_ended(&self, turn_id: &str) {
        self.turns().remove(turn_id);
    }
}

#[cfg(test)]
mod tests;
