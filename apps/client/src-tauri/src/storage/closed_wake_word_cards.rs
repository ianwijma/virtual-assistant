//! The "new wake word" cards a person closed on this device
//! (`closed_wake_word_cards`).

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::params;

use super::{DeviceStore, port_error};

// No command uses these yet: the screens that close a card come later.
#[allow(dead_code)]
impl DeviceStore {
    /// Mark the card of a wake word closed. Closing it again keeps the first
    /// time.
    pub fn close_wake_word_card(
        &self,
        wake_word_phrase: &str,
        closed_at: Timestamp,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT OR IGNORE INTO closed_wake_word_cards (wake_word_phrase, closed_at) \
                 VALUES (?1, ?2)",
                params![wake_word_phrase, closed_at.0],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// The wake words whose card was closed, in alphabetical order.
    pub fn closed_wake_word_phrases(&self) -> Result<Vec<String>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT wake_word_phrase FROM closed_wake_word_cards ORDER BY wake_word_phrase",
            )
            .map_err(port_error)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(port_error)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(port_error)
    }
}
