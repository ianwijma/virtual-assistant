//! Who may read which records of a person's log. The events stay in the owner's log.

use heem_core::ports::PortError;
use heem_core::ports::event_log::NewEvent;
use heem_core::sync::{ShareId, SharedHistory};
use heem_protocol::ids::{DeviceId, LogId, PersonId, Seq, Timestamp};
use heem_protocol::sync::{LogEvent, SHARE_ENDED, ShareEnded};
use rusqlite::{Connection, params};

use super::devices::DeviceAccess;
use super::event_log::{SqliteEventLog, append_in, row_event, to_i64};
use super::{Database, log_key};

impl Database {
    /// The owner shares one record of their log with another person. Sharing twice changes
    /// nothing, and neither does sharing with oneself. The other person's devices get the
    /// record's history once, then its new events; the caller wakes the connections.
    pub fn share(
        &self,
        owner: &PersonId,
        record_key: &str,
        with: &PersonId,
    ) -> Result<(), PortError> {
        if owner == with {
            return Ok(());
        }
        self.with(|c| {
            c.execute(
                "INSERT OR IGNORE INTO shares (owner, record_key, shared_with) VALUES (?1, ?2, ?3)",
                params![owner.0, record_key, with.0],
            )
            .map(|_| ())
        })
    }

    /// The owner stops sharing one record with a person. The same transaction adds
    /// `share.ended` to that person's log, so their devices drop their copy, also a device
    /// that is away now. Nothing is written when there was no such share. The caller wakes
    /// the connections.
    pub fn end_share(
        &self,
        owner: &PersonId,
        record_key: &str,
        with: &PersonId,
        at: Timestamp,
    ) -> Result<(), PortError> {
        let data = serde_json::to_value(ShareEnded {
            owner: owner.clone(),
            record_key: record_key.to_owned(),
        })
        .map_err(|error| PortError::other(format!("share data: {error}")))?;
        self.with(|c| {
            let transaction = c.transaction()?;
            let ended = transaction.execute(
                "DELETE FROM shares WHERE owner = ?1 AND record_key = ?2 AND shared_with = ?3",
                params![owner.0, record_key, with.0],
            )?;
            if ended == 0 {
                return Ok(());
            }
            append_in(
                &transaction,
                &LogId::Person(with.clone()),
                at,
                &NewEvent {
                    change: None,
                    kind: SHARE_ENDED.to_owned(),
                    // The key belongs to the owner's log, so it is only in the data.
                    record_key: None,
                    based_on: None,
                    creates_record: false,
                    by: Some(owner.clone()),
                    data,
                },
            )?;
            transaction.commit()
        })
    }
}

/// The owners who share at least one record with this person.
pub(super) fn owners_sharing_with(
    c: &Connection,
    person: &PersonId,
) -> rusqlite::Result<Vec<PersonId>> {
    let mut statement =
        c.prepare("SELECT DISTINCT owner FROM shares WHERE shared_with = ?1 ORDER BY owner")?;
    statement
        .query_map(params![person.0], |row| {
            row.get::<_, String>(0).map(PersonId)
        })?
        .collect()
}

#[async_trait::async_trait]
impl SharedHistory for SqliteEventLog {
    async fn undelivered(&self, device: &DeviceId, log: &LogId) -> Result<Vec<ShareId>, PortError> {
        // Only a personal device follows shares: a household device keeps no copy.
        let (Some(DeviceAccess::Personal(person)), LogId::Person(owner)) =
            (self.devices().access(device)?, log)
        else {
            return Ok(Vec::new());
        };
        self.db().with(|c| {
            c.prepare(
                "SELECT share_id FROM shares WHERE owner = ?1 AND shared_with = ?2
                 AND share_id NOT IN
                     (SELECT share_id FROM share_history_deliveries WHERE device = ?3)
                 ORDER BY share_id",
            )?
            .query_map(params![owner.0, person.0, device.0], |row| {
                row.get(0).map(ShareId)
            })?
            .collect()
        })
    }

    async fn history(
        &self,
        share: ShareId,
        after: Seq,
        up_to: Seq,
        limit: u32,
    ) -> Result<Vec<LogEvent>, PortError> {
        self.db().with(|c| {
            let shared: Option<(String, String)> = c
                .prepare("SELECT owner, record_key FROM shares WHERE share_id = ?1")?
                .query_map(params![share.0], |row| Ok((row.get(0)?, row.get(1)?)))?
                .next()
                .transpose()?;
            let Some((owner, record_key)) = shared else {
                return Ok(Vec::new());
            };
            c.prepare(
                "SELECT seq, kind, record_key, by_person, at, event_json FROM events
                 WHERE log = ?1 AND record_key = ?2 AND seq > ?3 AND seq <= ?4
                 ORDER BY seq LIMIT ?5",
            )?
            .query_map(
                params![
                    log_key(&LogId::Person(PersonId(owner))),
                    record_key,
                    to_i64(after.0),
                    to_i64(up_to.0),
                    limit
                ],
                row_event,
            )?
            .collect()
        })
    }

    async fn set_delivered(&self, device: &DeviceId, share: ShareId) -> Result<(), PortError> {
        self.db().with(|c| {
            c.execute(
                "INSERT OR IGNORE INTO share_history_deliveries (share_id, device)
                 SELECT share_id, ?2 FROM shares WHERE share_id = ?1",
                params![share.0, device.0],
            )
            .map(|_| ())
        })
    }
}
