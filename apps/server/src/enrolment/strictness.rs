//! How strict an assistant is in recognising a voice, kept in the table
//! `assistant_recognition_strictness`.

use heem_core::ports::PortError;
use heem_protocol::ids::AssistantId;
use rusqlite::{OptionalExtension, Transaction, params};

use super::DEFAULT_STRICTNESS;
use crate::db::Database;

/// The lowest strictness an admin may set, in hundredths (decision 2199). The table
/// takes 1 to 100.
pub const LOWEST_STRICTNESS_PERCENT: u8 = 40;

/// The highest strictness an admin may set, in hundredths.
pub const HIGHEST_STRICTNESS_PERCENT: u8 = 100;

/// The strictness when the stored one cannot be read: when in doubt, the voice is
/// unrecognised.
const STRICTEST: f32 = 1.0;

/// The stored strictness of an assistant in hundredths. `None` when it uses the default.
pub fn stored_strictness_percent(
    database: &Database,
    assistant: &AssistantId,
) -> Result<Option<u8>, PortError> {
    database.with(|connection| {
        connection
            .query_row(
                "SELECT strictness_percent FROM assistant_recognition_strictness
                 WHERE assistant_id = ?1",
                [&assistant.0],
                |row| row.get(0),
            )
            .optional()
    })
}

/// Store the strictness of an assistant, inside the transaction that writes the assistant.
pub fn store_strictness_percent(
    transaction: &Transaction<'_>,
    assistant: &AssistantId,
    strictness_percent: u8,
) -> rusqlite::Result<()> {
    transaction
        .execute(
            "INSERT INTO assistant_recognition_strictness (assistant_id, strictness_percent)
             VALUES (?1, ?2)
             ON CONFLICT (assistant_id)
             DO UPDATE SET strictness_percent = excluded.strictness_percent",
            params![assistant.0, strictness_percent],
        )
        .map(|_| ())
}

/// The lowest cosine similarity that counts as a match for this assistant, read now: its
/// own, or [`DEFAULT_STRICTNESS`].
pub fn strictness_of(database: &Database, assistant: &AssistantId) -> f32 {
    match stored_strictness_percent(database, assistant) {
        Ok(Some(percent)) => f32::from(percent) / 100.0,
        Ok(None) => DEFAULT_STRICTNESS,
        Err(error) => {
            tracing::warn!(%error, "cannot read the recognition strictness of an assistant");
            STRICTEST
        }
    }
}
