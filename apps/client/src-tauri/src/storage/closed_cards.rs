//! The cards a person closed on this device (`closed_cards`).

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::params;

use super::{DeviceStore, port_error};

// No command uses these yet: the screens that close a card come later.
#[allow(dead_code)]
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
}
