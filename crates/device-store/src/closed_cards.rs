//! The cards a person closed on this device (`closed_cards`).

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::params;

use super::{DeviceStore, port_error};

impl DeviceStore {
    /// Mark a card closed. Closing it again keeps the first time.
    pub fn close_card(&self, card_name: &str, closed_at: Timestamp) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT OR IGNORE INTO closed_cards (card_name, closed_at) VALUES (?1, ?2)",
                params![card_name, closed_at.0],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// Whether the person closed the card.
    pub fn card_is_closed(&self, card_name: &str) -> Result<bool, PortError> {
        self.lock()?
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM closed_cards WHERE card_name = ?1)",
                params![card_name],
                |row| row.get(0),
            )
            .map_err(port_error)
    }

    /// The cards the person closed, in alphabetical order.
    pub fn closed_card_names(&self) -> Result<Vec<String>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare("SELECT card_name FROM closed_cards ORDER BY card_name")
            .map_err(port_error)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(port_error)?
            .collect::<Result<Vec<String>, _>>()
            .map_err(port_error)
    }
}
