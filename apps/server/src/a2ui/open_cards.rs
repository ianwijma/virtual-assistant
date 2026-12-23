//! The cards that are out on a device, waiting for a person to press a button,
//! kept in the `composed_cards` table.

use std::collections::BTreeSet;
use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::ids::{AssistantId, CardId, DeviceId, PersonId};
use rusqlite::{Connection, OptionalExtension, params};

use super::catalogue::Catalogues;
use super::draft::CardDraft;
use crate::db::Database;

/// A card as it is shown. It has no `Debug` form, as it holds the card's text.
#[derive(Clone, PartialEq, Eq)]
pub struct ShownCard {
    pub card_id: CardId,
    /// The conversation the card was made in.
    pub conversation_id: String,
    pub device: DeviceId,
    pub card_text: String,
    /// The conversation held content from outside the house.
    pub from_outside: bool,
}

/// A card that can be answered. It has no `Debug` form, as its action names are
/// the card's own text.
#[derive(Clone, PartialEq, Eq)]
pub struct OpenCard {
    pub card_id: CardId,
    pub assistant: AssistantId,
    /// No person is a guest.
    pub person: Option<PersonId>,
    pub device: DeviceId,
    pub conversation_id: String,
    pub from_outside: bool,
    pub action_names: BTreeSet<String>,
}

/// Where shown cards are noted.
pub trait OpenCardStore: Send + Sync {
    fn note_open(&self, card: &ShownCard) -> Result<(), PortError>;
    /// The card with this id, when its conversation is of this assistant and
    /// this person. Nobody else finds it. An answered card is found too.
    fn open_card(
        &self,
        card_id: &CardId,
        assistant: &AssistantId,
        person: Option<&PersonId>,
    ) -> Result<Option<OpenCard>, PortError>;
    /// Note the entry that holds the card's one answer, in the transaction that
    /// saves it. False when the card was answered already: the transaction is
    /// then to be rolled back.
    fn note_answered(
        &self,
        connection: &Connection,
        card_id: &CardId,
        entry_number: i64,
    ) -> rusqlite::Result<bool>;
    /// A card that never reached its device.
    fn forget(&self, card_id: &CardId) -> Result<(), PortError>;
}

pub(super) struct TableOpenCards {
    database: Database,
    clock: Arc<dyn Clock>,
    catalogues: Arc<Catalogues>,
}

impl TableOpenCards {
    pub(super) fn new(
        database: Database,
        clock: Arc<dyn Clock>,
        catalogues: Arc<Catalogues>,
    ) -> Self {
        Self {
            database,
            clock,
            catalogues,
        }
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

impl OpenCardStore for TableOpenCards {
    fn note_open(&self, card: &ShownCard) -> Result<(), PortError> {
        let shown_at = self.clock.now().0;
        self.database.with(|connection| {
            connection.execute(
                "INSERT INTO composed_cards
                    (card_id, conversation_id, device_id, card_text, from_outside, shown_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    card.card_id.0,
                    card.conversation_id,
                    card.device.0,
                    card.card_text,
                    card.from_outside,
                    shown_at,
                ],
            )?;
            Ok(())
        })
    }

    fn open_card(
        &self,
        card_id: &CardId,
        assistant: &AssistantId,
        person: Option<&PersonId>,
    ) -> Result<Option<OpenCard>, PortError> {
        let found: Option<(String, String, String, bool)> = self.database.with(|connection| {
            connection
                .query_row(
                    "SELECT cards.conversation_id, cards.device_id, cards.card_text,
                            cards.from_outside
                     FROM composed_cards AS cards
                     JOIN conversations
                       ON conversations.conversation_id = cards.conversation_id
                     WHERE cards.card_id = ?1 AND conversations.assistant_id = ?2
                       AND conversations.person_id IS ?3",
                    params![card_id.0, assistant.0, person.map(|person| &person.0)],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()
        })?;
        let Some((conversation_id, device, card_text, from_outside)) = found else {
            return Ok(None);
        };
        // Its actions are known by compiling its text again.
        let mut draft = CardDraft::with_card_id(self.catalogues.clone(), card_id.clone());
        draft.push_text(&card_text);
        let Ok(checked) = draft.finish() else {
            return Ok(None);
        };
        Ok(Some(OpenCard {
            card_id: card_id.clone(),
            assistant: assistant.clone(),
            person: person.cloned(),
            device: DeviceId(device),
            conversation_id,
            from_outside,
            action_names: checked.action_names,
        }))
    }

    fn note_answered(
        &self,
        connection: &Connection,
        card_id: &CardId,
        entry_number: i64,
    ) -> rusqlite::Result<bool> {
        let noted = connection.execute(
            "UPDATE composed_cards SET answer_entry_number = ?2
             WHERE card_id = ?1 AND answer_entry_number IS NULL",
            params![card_id.0, entry_number],
        )?;
        Ok(noted == 1)
    }

    fn forget(&self, card_id: &CardId) -> Result<(), PortError> {
        self.database.with(|connection| {
            connection.execute(
                "DELETE FROM composed_cards WHERE card_id = ?1",
                [&card_id.0],
            )?;
            Ok(())
        })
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
