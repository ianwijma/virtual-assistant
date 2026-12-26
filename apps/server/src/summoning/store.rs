//! The decisions, kept in the server's database.

use heem_core::ports::PortError;
use heem_protocol::ids::{AssistantId, DeviceId, PersonId, Timestamp};
use rusqlite::params;

use super::log::{SummoningLog, SummoningLogEntry, SummoningReason};
use crate::db::Database;

/// One stored decision.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredDecision {
    /// When it happened.
    pub decided_at: Timestamp,
    /// The device.
    pub device: DeviceId,
    /// The assistant, if known.
    pub assistant: Option<AssistantId>,
    /// The person, if known.
    pub person: Option<PersonId>,
    /// The state before, in snake case.
    pub from_state: String,
    /// The state after, in snake case.
    pub to_state: String,
    /// The reason as a code.
    pub reason_code: String,
    /// The reason as English text.
    pub reason_text: String,
}

/// The summoning log in the `summoning_decisions` table.
pub struct SqliteSummoningLog {
    db: Database,
}

impl SqliteSummoningLog {
    /// A log that writes to the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// The latest decisions of a device, newest first.
    pub fn recent_for_device(
        &self,
        device: &DeviceId,
        limit: usize,
    ) -> Result<Vec<StoredDecision>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT decided_at, device_id, assistant_id, person_id, from_state, to_state, \
                 reason_code, reason_text FROM summoning_decisions \
                 WHERE device_id = ?1 ORDER BY decided_at DESC, decision_id DESC LIMIT ?2",
            )?;
            let rows = statement.query_map(params![device.0, limit as i64], |row| {
                Ok(StoredDecision {
                    decided_at: Timestamp(row.get(0)?),
                    device: DeviceId(row.get(1)?),
                    assistant: row.get::<_, Option<String>>(2)?.map(AssistantId),
                    person: row.get::<_, Option<String>>(3)?.map(PersonId),
                    from_state: row.get(4)?,
                    to_state: row.get(5)?,
                    reason_code: row.get(6)?,
                    reason_text: row.get(7)?,
                })
            })?;
            rows.collect()
        })
    }

    /// How many false wakes a device had at or after `since`, worked out from the
    /// summoning log (reason `false_wake`). See wake-word.md, "Measuring wakes".
    pub fn false_wake_count_since(
        &self,
        device: &DeviceId,
        since: Timestamp,
    ) -> Result<usize, PortError> {
        self.db.with(|connection| {
            let count: i64 = connection.query_row(
                "SELECT COUNT(*) FROM summoning_decisions \
                 WHERE device_id = ?1 AND decided_at >= ?2 AND reason_code = ?3",
                params![device.0, since.0, SummoningReason::FalseWake.code()],
                |row| row.get(0),
            )?;
            Ok(count as usize)
        })
    }

    /// Remove at most `most_rows` decisions from before `limit`. Returns how many went.
    pub fn remove_older_than(
        &self,
        limit: Timestamp,
        most_rows: usize,
    ) -> Result<usize, PortError> {
        self.db.with(|connection| {
            connection.execute(
                "DELETE FROM summoning_decisions WHERE decision_id IN \
                 (SELECT decision_id FROM summoning_decisions \
                  WHERE decided_at < ?1 LIMIT ?2)",
                params![limit.0, most_rows as i64],
            )
        })
    }
}

impl SummoningLog for SqliteSummoningLog {
    fn record(&self, entry: SummoningLogEntry) {
        let result = self.db.with(|connection| {
            connection.execute(
                "INSERT INTO summoning_decisions (decided_at, device_id, assistant_id, \
                 person_id, from_state, to_state, reason_code, reason_text) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    entry.at.0,
                    entry.device.0,
                    entry.assistant.as_ref().map(|a| a.0.as_str()),
                    entry.person.as_ref().map(|p| p.0.as_str()),
                    entry.from_state.as_str(),
                    entry.to_state.as_str(),
                    entry.reason.code(),
                    entry.reason.describe(),
                ],
            )
        });
        if let Err(error) = result {
            tracing::warn!(%error, "could not write a summoning decision");
        }
    }
}
