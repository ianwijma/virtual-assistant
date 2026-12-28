//! Cards an assistant composes: the model writes one in A2UI Express, the
//! server checks and compiles it, and the device that asked draws it.
//!
//! Text from a model is not trusted, and the text of a card and what a person
//! entered never reach a log.

mod address_check;
mod answer;
mod catalogue;
mod draft;
mod fill;
mod new_values;
mod open_cards;
mod request_cards;
mod screen_text_reader;
mod show_tool;
mod text_limits;
mod type_check;
mod unsent_values;
mod update_tool;
mod way_to_send;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::permission::Actor;
use heem_core::ports::tool::{Tool, ToolContext};
use heem_protocol::a2ui::{CardAnswer, CardAnswerOutcome, ComposedCard};
use heem_protocol::ids::{AssistantId, CardId, DeviceId, PersonId};
use heem_protocol::notifications::NotificationId;
use heem_protocol::{Envelope, MessageId};
use rusqlite::Connection;
use serde_json::json;

pub use answer::answer_text;
pub use draft::{CardDraft, CardMistake, CheckedCard};
pub use open_cards::{KeptValues, OpenCard, OpenCardStore, ShownCard, StoredCard};
pub(crate) use show_tool::SHOW_TOOL;
pub use unsent_values::UnsentOnCards;
pub(crate) use update_tool::UPDATE_TOOL;

use crate::connection::Registry;
use crate::conversation::{ToolInputWatcher, WatchedTurn};
use crate::db::Database;
use crate::identity::Identity;
use crate::identity::secrets::new_id;
use crate::settings::SqliteSettingStore;
use crate::voice::{RequestScreen, RequestScreens};
use catalogue::Catalogues;
use fill::Choosable;
use new_values::{ChangingCards, WaitingUpdates};
use open_cards::TableOpenCards;
use request_cards::RequestCards;
use unsent_values::UnsentValues;

/// The id of our catalogue, as `catalogue/cards.json` has it.
const CARDS_CATALOGUE_ID: &str = "heem.local:cards/1";

/// How many cards of one turn may be in the making at once.
const DRAFT_LIMIT: usize = 8;

/// How long a request's timeline waits for the cards still being made. A
/// request that is over has its turn stopped, so this is a moment.
const SETTLE_WAIT: Duration = Duration::from_secs(2);

/// A turn that is running, with the cards it is writing.
struct RunningTurn {
    turn: WatchedTurn,
    /// By the index of the call that writes each.
    drafts: BTreeMap<u32, CardDraft>,
    rounds: CardRounds,
    /// How many cards are being checked and sent right now.
    showing: u32,
    /// The turn is over, and stays only until its last card is sent.
    ended: bool,
}

/// How often each card of a turn was written. The model does not say which
/// card it writes again, so they are taken in order.
#[derive(Default)]
struct CardRounds {
    /// How often each card that failed in an earlier step was written.
    to_write_again: VecDeque<u32>,
    /// The same for this step. The model has not heard of these yet, so another
    /// card of the same step is no new try of one.
    failed_in_step: Vec<u32>,
}

impl CardRounds {
    fn step_started(&mut self) {
        self.to_write_again.extend(self.failed_in_step.drain(..));
    }

    /// The round of a card written in this step.
    fn next_round(&mut self) -> u32 {
        self.to_write_again
            .pop_front()
            .unwrap_or(0)
            .saturating_add(1)
    }

    fn failed(&mut self) {
        let round = self.next_round();
        self.failed_in_step.push(round);
    }
}

/// The running turns, by their ids.
type Turns = HashMap<String, RunningTurn>;

/// An answer that holds, not yet taken.
pub struct PressedCard {
    /// What the model gets.
    pub told_text: String,
    /// The card's conversation.
    pub conversation_id: String,
    /// The card was made while content from outside was in that conversation.
    pub from_outside: bool,
    /// The card came from a spoken turn: the reply to its button is spoken too.
    pub made_in_spoken_turn: bool,
}

/// A card being checked and sent. Its turn stays known until this is dropped.
struct ShowingCard<'a> {
    service: &'a CardService,
    turn: WatchedTurn,
}

impl Drop for ShowingCard<'_> {
    fn drop(&mut self) {
        let mut turns = self.service.turns();
        if let Some(running) = turns.get_mut(&self.turn.turn_id) {
            running.showing = running.showing.saturating_sub(1);
            if running.ended && running.showing == 0 {
                turns.remove(&self.turn.turn_id);
            }
        }
        self.service.turn_settled.notify_all();
    }
}

/// The composed cards of the server.
pub struct CardService {
    catalogues: Arc<Catalogues>,
    turns: Mutex<Turns>,
    /// Told when a turn is over and when a card is sent.
    turn_settled: Condvar,
    open_cards: Arc<dyn OpenCardStore>,
    registry: Arc<Registry>,
    clock: Arc<dyn Clock>,
    request_cards: RequestCards,
    waiting_updates: WaitingUpdates,
    changing_cards: ChangingCards,
    unsent_values: UnsentValues,
    choosable: Choosable,
    /// Without one, a person's card goes to any device.
    person_check: OnceLock<PersonCheck>,
}

/// Whether a device may be sent what belongs to a person now.
type PersonCheck = Box<dyn Fn(&DeviceId, &PersonId) -> bool + Send + Sync>;

impl CardService {
    /// # Panics
    ///
    /// When the catalogue files built into the server cannot be read, which a
    /// test rules out.
    pub fn new(registry: Arc<Registry>, database: Database, clock: Arc<dyn Clock>) -> Arc<Self> {
        let catalogues = Arc::new(Catalogues::load().expect("the built in catalogues can be read"));
        Arc::new(Self {
            choosable: Choosable {
                identity: Identity::new(database.clone(), clock.clone()),
                settings: SqliteSettingStore::new(database.clone()),
            },
            open_cards: Arc::new(TableOpenCards::new(
                database,
                clock.clone(),
                catalogues.clone(),
            )),
            catalogues,
            turns: Mutex::default(),
            turn_settled: Condvar::new(),
            registry,
            clock,
            request_cards: RequestCards::default(),
            waiting_updates: WaitingUpdates::default(),
            changing_cards: ChangingCards::default(),
            unsent_values: UnsentValues::default(),
            person_check: OnceLock::new(),
        })
    }

    /// Who says whether a device may be sent a person's card. Set once; a second call
    /// changes nothing.
    pub fn set_person_check(&self, check: PersonCheck) {
        let _ = self.person_check.set(check);
    }

    /// The tool `screen.show`.
    pub fn tool(self: &Arc<Self>) -> Arc<dyn Tool> {
        Arc::new(show_tool::ShowTool {
            service: self.clone(),
        })
    }

    /// The tool `screen.update`.
    pub fn update_tool(self: &Arc<Self>) -> Arc<dyn Tool> {
        Arc::new(update_tool::UpdateTool {
            service: self.clone(),
        })
    }

    /// Whether the device may still be sent what belongs to who acts.
    fn may_be_sent(&self, actor: &Actor) -> bool {
        match (self.person_check.get(), &actor.person) {
            (Some(check), Some(person)) => check(&actor.device, person),
            _ => true,
        }
    }

    /// A person's answer, when the card and the answer hold. It takes nothing
    /// yet: see [`Self::note_answered`].
    pub fn answer(
        &self,
        actor: &Actor,
        answer: &CardAnswer,
    ) -> Result<PressedCard, CardAnswerOutcome> {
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
        let told_text = answer_text(answer, actor.person.as_ref(), card.as_ref())?;
        let card = card.ok_or(CardAnswerOutcome::CardUnknown)?;
        Ok(PressedCard {
            told_text,
            conversation_id: card.conversation_id,
            from_outside: card.from_outside,
            made_in_spoken_turn: card.made_in_spoken_turn,
        })
    }

    /// Note the entry that holds a card's one answer, in the transaction that
    /// saves it: see [`OpenCardStore::note_answered`].
    pub fn note_answered(
        &self,
        connection: &Connection,
        card_id: &CardId,
        entry_number: i64,
    ) -> rusqlite::Result<bool> {
        // The answer says it all.
        self.unsent_values.forget(card_id);
        self.open_cards
            .note_answered(connection, card_id, entry_number)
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
    fn calling_turn(&self, ctx: &ToolContext) -> Option<ShowingCard<'_>> {
        let mut turns = self.turns();
        let running = turns.values_mut().find(|running| {
            !running.ended
                && running.turn.device == ctx.actor.device
                && running.turn.assistant == ctx.assistant
                && running.turn.person == ctx.actor.person
        })?;
        running.showing += 1;
        Some(ShowingCard {
            service: self,
            turn: running.turn.clone(),
        })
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

    /// Send the approval prompt of a notification to the device the approval
    /// was asked on. The server writes it, and it holds only the id: the device
    /// shows what the notification says. It takes no `a2ui.answer`; its buttons
    /// act on the notification.
    pub fn show_approval(
        &self,
        device: &DeviceId,
        assistant: &AssistantId,
        notification_id: &NotificationId,
    ) {
        let card_id = CardId(new_id());
        let envelope = Envelope::new(
            MessageId(0),
            &ComposedCard {
                card_id: card_id.clone(),
                assistant: assistant.clone(),
                a2ui_messages: vec![json!({
                    "version": "1.0",
                    "createSurface": {
                        "surfaceId": card_id.0,
                        "components": [{
                            "id": "root",
                            "component": "ApprovalPrompt",
                            "@catalogId": CARDS_CATALOGUE_ID,
                            "notification_id": notification_id,
                        }],
                        "dataModel": {},
                    },
                })],
            },
        );
        match envelope {
            Ok(envelope) => self.registry.send_to_device(device, envelope),
            Err(error) => tracing::warn!(%error, "an approval prompt could not be made"),
        }
    }

    /// Check a card, note it as open and send it to the device.
    fn show(&self, ctx: &ToolContext, screen_text: &str) -> Result<CardId, PortError> {
        // Held to the end: the request's timeline waits for the card.
        let Some(showing) = self.calling_turn(ctx) else {
            return Err(PortError::refused(
                "the card was not shown: there is no conversation to answer it in",
            ));
        };
        let turn = &showing.turn;
        if !self.may_be_sent(&ctx.actor) {
            return Err(PortError::refused(
                "the card was not shown: the person is no longer at this device",
            ));
        }
        let draft = self.take_draft(&turn.turn_id, screen_text);
        let card_id = draft.card_id().clone();
        let mut card = draft
            .finish()
            .map_err(|mistake| PortError::refused(mistake.message))?;
        self.choosable.fill(&mut card.a2ui_messages, &ctx.actor)?;
        let envelope = Envelope::new(
            MessageId(0),
            &ComposedCard {
                card_id: card_id.clone(),
                assistant: ctx.assistant.clone(),
                a2ui_messages: card.a2ui_messages,
            },
        )
        .map_err(|_| PortError::other("the card was not shown"))?;
        // Saved first: the answer can come before the send returns.
        self.open_cards.note_open(&ShownCard {
            card_id: card_id.clone(),
            conversation_id: turn.conversation_id.clone(),
            device: ctx.actor.device.clone(),
            card_text: card.screen_text,
            from_outside: turn.read_outside,
            made_in_spoken_turn: turn.request_id.is_some() || turn.is_read_aloud,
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
        let rounds_needed = self
            .turns()
            .get_mut(&turn.turn_id)
            .map_or(1, |running| running.rounds.next_round());
        // Only a spoken request has a timeline to note the card on.
        if let Some(request_id) = turn.request_id.clone() {
            self.request_cards.add(
                &ctx.actor.device,
                RequestScreen {
                    request_id,
                    rounds_needed,
                    shown_monotonic_ms: self.clock.monotonic_ms(),
                },
            );
        }
        Ok(card_id)
    }
}

impl RequestScreens for CardService {
    // A request can end while its turn still makes a card, when speech fails:
    // that card is on the device, so it belongs in the record.
    fn take(&self, device: &DeviceId, request_id: &str) -> Vec<RequestScreen> {
        drop(
            self.turn_settled
                .wait_timeout_while(self.turns(), SETTLE_WAIT, |turns| {
                    turns
                        .values()
                        .any(|running| running.turn.request_id.as_deref() == Some(request_id))
                })
                .unwrap_or_else(PoisonError::into_inner),
        );
        self.request_cards.take(device, request_id)
    }
}

impl ToolInputWatcher for CardService {
    fn turn_started(&self, turn: WatchedTurn) {
        self.turns().insert(
            turn.turn_id.clone(),
            RunningTurn {
                turn,
                drafts: BTreeMap::new(),
                rounds: CardRounds::default(),
                showing: 0,
                ended: false,
            },
        );
    }

    fn step_started(&self, turn_id: &str) {
        if let Some(running) = self.turns().get_mut(turn_id) {
            running.rounds.step_started();
        }
    }

    // The tool itself does not see every attempt: the gateway refuses some,
    // such as a card with an address after content from outside.
    fn call_failed(&self, turn_id: &str, tool_name: &str) {
        if tool_name == show_tool::SHOW_TOOL
            && let Some(running) = self.turns().get_mut(turn_id)
        {
            running.rounds.failed();
        }
    }

    fn turn_read_outside(&self, turn_id: &str) {
        if let Some(running) = self.turns().get_mut(turn_id) {
            running.turn.read_outside = true;
        }
    }

    fn conversation_read_outside(&self, conversation_id: &str) {
        for running in self.turns().values_mut() {
            if running.turn.conversation_id == conversation_id {
                running.turn.read_outside = true;
            }
        }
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
        let mut turns = self.turns();
        if let Some(running) = turns.get_mut(turn_id) {
            running.ended = true;
            running.drafts.clear();
            if running.showing == 0 {
                turns.remove(turn_id);
            }
        }
        self.turn_settled.notify_all();
    }
}

#[cfg(test)]
mod tests;
