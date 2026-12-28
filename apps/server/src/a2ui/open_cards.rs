//! The cards that are out on a device, waiting for a person to press a button,
//! kept in the `composed_cards` table.

use std::collections::BTreeSet;
use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::ids::{AssistantId, CardId, DeviceId, PersonId};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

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
    /// The turn that made it was spoken.
    pub made_in_spoken_turn: bool,
}

/// A card that was shown before, as it is stored.
pub struct StoredCard {
    pub shown: ShownCard,
    pub is_answered: bool,
    pub kept_values: KeptValues,
}

/// The values of a shown card, as the assistant gave them.
#[derive(Clone, Default)]
pub struct KeptValues {
    /// All of them, once the assistant changed some.
    pub current_values: Option<Value>,
    /// The paths that were sent without a word back whether the card shows them.
    pub unconfirmed_places: Vec<String>,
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
    pub made_in_spoken_turn: bool,
    pub action_names: BTreeSet<String>,
    /// It has a password field.
    pub asks_password: bool,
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
    /// The card with this id, whoever it is for: the caller checks that.
    fn shown_card(&self, card_id: &CardId) -> Result<Option<StoredCard>, PortError>;
    /// The card got values made while the conversation held content from
    /// outside the house.
    fn note_from_outside(&self, card_id: &CardId) -> Result<(), PortError>;
    /// Keep the values the card holds now.
    fn keep_values(&self, card_id: &CardId, values: &KeptValues) -> Result<(), PortError>;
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
}

impl OpenCardStore for TableOpenCards {
    fn note_open(&self, card: &ShownCard) -> Result<(), PortError> {
        let shown_at = self.clock.now().0;
        self.database.with(|connection| {
            connection.execute(
                "INSERT INTO composed_cards
                    (card_id, conversation_id, device_id, card_text, from_outside, shown_at,
                     made_in_spoken_turn)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    card.card_id.0,
                    card.conversation_id,
                    card.device.0,
                    card.card_text,
                    card.from_outside,
                    shown_at,
                    card.made_in_spoken_turn,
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
        let found: Option<(String, String, String, bool, bool)> =
            self.database.with(|connection| {
                connection
                    .query_row(
                        "SELECT cards.conversation_id, cards.device_id, cards.card_text,
                            cards.from_outside, cards.made_in_spoken_turn
                     FROM composed_cards AS cards
                     JOIN conversations
                       ON conversations.conversation_id = cards.conversation_id
                     WHERE cards.card_id = ?1 AND conversations.assistant_id = ?2
                       AND conversations.person_id IS ?3",
                        params![card_id.0, assistant.0, person.map(|person| &person.0)],
                        |row| {
                            Ok((
                                row.get(0)?,
                                row.get(1)?,
                                row.get(2)?,
                                row.get(3)?,
                                row.get(4)?,
                            ))
                        },
                    )
                    .optional()
            })?;
        let Some((conversation_id, device, card_text, from_outside, made_in_spoken_turn)) = found
        else {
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
            made_in_spoken_turn,
            action_names: checked.action_names,
            asks_password: checked.asks_password,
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

    fn shown_card(&self, card_id: &CardId) -> Result<Option<StoredCard>, PortError> {
        self.database.with(|connection| {
            connection
                .query_row(
                    "SELECT conversation_id, device_id, card_text, from_outside,
                            answer_entry_number IS NOT NULL, current_values,
                            unconfirmed_places, made_in_spoken_turn
                     FROM composed_cards WHERE card_id = ?1",
                    [&card_id.0],
                    |row| {
                        let current_values: Option<String> = row.get(5)?;
                        let unconfirmed_places: Option<String> = row.get(6)?;
                        Ok(StoredCard {
                            shown: ShownCard {
                                card_id: card_id.clone(),
                                conversation_id: row.get(0)?,
                                device: DeviceId(row.get(1)?),
                                card_text: row.get(2)?,
                                from_outside: row.get(3)?,
                                made_in_spoken_turn: row.get(7)?,
                            },
                            is_answered: row.get(4)?,
                            kept_values: KeptValues {
                                current_values: current_values
                                    .and_then(|values| serde_json::from_str(&values).ok()),
                                unconfirmed_places: unconfirmed_places
                                    .and_then(|places| serde_json::from_str(&places).ok())
                                    .unwrap_or_default(),
                            },
                        })
                    },
                )
                .optional()
        })
    }

    fn note_from_outside(&self, card_id: &CardId) -> Result<(), PortError> {
        self.database.with(|connection| {
            connection.execute(
                "UPDATE composed_cards SET from_outside = 1 WHERE card_id = ?1",
                [&card_id.0],
            )?;
            Ok(())
        })
    }

    fn keep_values(&self, card_id: &CardId, values: &KeptValues) -> Result<(), PortError> {
        let current_values = values.current_values.as_ref().map(Value::to_string);
        let places = &values.unconfirmed_places;
        let unconfirmed_places = (!places.is_empty()).then(|| json!(places).to_string());
        self.database.with(|connection| {
            connection.execute(
                "UPDATE composed_cards SET current_values = ?2, unconfirmed_places = ?3
                 WHERE card_id = ?1",
                params![card_id.0, current_values, unconfirmed_places],
            )?;
            Ok(())
        })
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
}
