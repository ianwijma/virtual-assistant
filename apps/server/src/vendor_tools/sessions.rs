//! The vendor sessions that carry our conversations, in the table
//! `vendor_conversation_sessions`. The vendor's tool keeps the history of a
//! conversation; the session id it gives is kept here so a restart resumes it.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::vendor_tools::VendorToolName;
use rusqlite::{OptionalExtension, params};

use super::releases::tool_key;
use crate::db::Database;

/// Reads and writes the vendor session of each conversation.
#[derive(Clone)]
pub struct VendorSessionStore {
    database: Database,
    clock: Arc<dyn Clock>,
}

impl VendorSessionStore {
    pub fn new(database: Database, clock: Arc<dyn Clock>) -> Self {
        Self { database, clock }
    }

    /// The tool's session id for the conversation, when one is stored.
    pub fn get(
        &self,
        conversation_id: &str,
        tool: VendorToolName,
    ) -> Result<Option<String>, PortError> {
        self.database.with(|connection| {
            connection
                .query_row(
                    "SELECT vendor_session_id FROM vendor_conversation_sessions \
                     WHERE conversation_id = ?1 AND tool_name = ?2",
                    params![conversation_id, tool_key(tool)],
                    |row| row.get(0),
                )
                .optional()
        })
    }

    /// True when a session of the conversation is stored and the conversation
    /// went on without it: an entry before this turn was saved after the
    /// session's last turn. `earlier_saved_until` is when the newest entry
    /// before this turn was saved.
    pub fn left_behind(
        &self,
        conversation_id: &str,
        tool: VendorToolName,
        earlier_saved_until: Option<i64>,
    ) -> Result<bool, PortError> {
        let Some(saved_until) = earlier_saved_until else {
            return Ok(false);
        };
        let last_turn_at: Option<i64> = self.database.with(|connection| {
            connection
                .query_row(
                    "SELECT last_turn_at FROM vendor_conversation_sessions \
                     WHERE conversation_id = ?1 AND tool_name = ?2",
                    params![conversation_id, tool_key(tool)],
                    |row| row.get(0),
                )
                .optional()
        })?;
        Ok(last_turn_at.is_some_and(|last_turn_at| saved_until > last_turn_at))
    }

    /// Keep the tool's session id for the conversation, replacing an older one.
    pub fn save(
        &self,
        conversation_id: &str,
        tool: VendorToolName,
        vendor_session_id: &str,
    ) -> Result<(), PortError> {
        let now = self.clock.now().0;
        self.database.with(|connection| {
            connection.execute(
                "INSERT INTO vendor_conversation_sessions \
                 (conversation_id, tool_name, vendor_session_id, started_at, last_turn_at) \
                 VALUES (?1, ?2, ?3, ?4, ?4) \
                 ON CONFLICT(conversation_id, tool_name) DO UPDATE SET \
                 started_at = CASE WHEN vendor_session_id = excluded.vendor_session_id \
                     THEN started_at ELSE excluded.started_at END, \
                 vendor_session_id = excluded.vendor_session_id, \
                 last_turn_at = excluded.last_turn_at",
                params![conversation_id, tool_key(tool), vendor_session_id, now],
            )?;
            Ok(())
        })
    }

    /// A turn of the conversation completed and what it said is saved: its
    /// session's last turn is now.
    pub fn turn_completed(
        &self,
        conversation_id: &str,
        tool: VendorToolName,
    ) -> Result<(), PortError> {
        let now = self.clock.now().0;
        self.database.with(|connection| {
            connection.execute(
                "UPDATE vendor_conversation_sessions SET last_turn_at = ?3 \
                 WHERE conversation_id = ?1 AND tool_name = ?2",
                params![conversation_id, tool_key(tool), now],
            )?;
            Ok(())
        })
    }

    /// Forget the session: it could not be resumed, or no longer holds the
    /// conversation.
    pub fn forget(&self, conversation_id: &str, tool: VendorToolName) -> Result<(), PortError> {
        self.database.with(|connection| {
            connection.execute(
                "DELETE FROM vendor_conversation_sessions \
                 WHERE conversation_id = ?1 AND tool_name = ?2",
                params![conversation_id, tool_key(tool)],
            )?;
            Ok(())
        })
    }
}
