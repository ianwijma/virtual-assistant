//! Who may read which records of a person's log, and who may change them. The events stay
//! in the owner's log.
//!
//! A share names one record and covers what is in it: the share of `list:l1` covers
//! `list:l1/item:i1`. The shares of a removed person pause: the rows stay, and nobody
//! reads through them until the person is restored.

use heem_core::ports::PortError;
use heem_core::ports::event_log::NewEvent;
use heem_core::sync::{ShareId, SharedHistory};
use heem_protocol::ids::{DeviceId, LogId, PersonId, Seq, Timestamp};
use heem_protocol::sync::{LogEvent, SHARE_ENDED, SHARE_STARTED, ShareEnded, ShareStarted};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;

use super::devices::DeviceAccess;
use super::event_log::{SqliteEventLog, append_in, row_event, to_i64};
use super::{Database, log_key};

/// The condition on a row of `shares` that its owner is not a removed person.
macro_rules! owner_is_here {
    () => {
        "NOT EXISTS (SELECT 1 FROM people
                     WHERE people.person_id = shares.owner AND people.removed_at IS NOT NULL)"
    };
}
pub(crate) use owner_is_here;

/// The condition that a row of `events` is about the record of a row of `shares`, or about
/// something in it.
macro_rules! event_is_in_share {
    () => {
        "(events.record_key = shares.record_key
          OR substr(events.record_key, 1, length(shares.record_key) + 1)
             = shares.record_key || '/')"
    };
}
pub(super) use event_is_in_share;

/// What sharing a record did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareChange {
    /// The person did not have the record before.
    Started,
    /// They had it, and what they may do is different now.
    Changed,
    /// Nothing changed.
    Unchanged,
}

impl Database {
    /// [`share_in`] in a transaction of its own. Sharing with oneself changes nothing.
    #[cfg(test)]
    pub fn share(
        &self,
        owner: &PersonId,
        record_key: &str,
        with: &PersonId,
        may_change: bool,
        at: Timestamp,
    ) -> Result<ShareChange, PortError> {
        if owner == with {
            return Ok(ShareChange::Unchanged);
        }
        self.with(|c| {
            let transaction = c.transaction()?;
            let share = ShareStarted {
                owner: owner.clone(),
                record_key: record_key.to_owned(),
                shared_with: with.clone(),
                may_change,
            };
            let change = share_in(&transaction, &share, at)?;
            transaction.commit()?;
            Ok(change)
        })
    }

    /// Stop sharing one record with a person. The same transaction tells it in both
    /// persons' logs, so the other person's devices drop their copy, also a device that is
    /// away now. `by` is who ended it. False, and nothing written, when there was no such
    /// share. The caller wakes the connections.
    pub fn end_share(
        &self,
        owner: &PersonId,
        record_key: &str,
        with: &PersonId,
        by: &PersonId,
        at: Timestamp,
    ) -> Result<bool, PortError> {
        self.with(|c| {
            let transaction = c.transaction()?;
            let share = ShareEnded {
                owner: owner.clone(),
                record_key: record_key.to_owned(),
                shared_with: with.clone(),
                moved_to_household: false,
            };
            let ended = end_share_in(&transaction, &share, Some(by), at)?;
            transaction.commit()?;
            Ok(ended)
        })
    }

    /// What a person may do with a record another person shares with them: `None` when it
    /// is not shared with them now, `Some(true)` when they may also change it.
    pub fn may_change_shared(
        &self,
        owner: &PersonId,
        record_key: &str,
        person: &PersonId,
    ) -> Result<Option<bool>, PortError> {
        self.with(|c| may_change_in(c, owner, record_key, person))
    }
}

/// The owner shares one record of their log with another person, or changes what that
/// person may do, inside a transaction of the caller. Both persons' logs tell of it. The
/// other person's devices get the record's history once, then its new events; the caller
/// wakes the connections.
pub(crate) fn share_in(
    transaction: &Transaction<'_>,
    share: &ShareStarted,
    at: Timestamp,
) -> rusqlite::Result<ShareChange> {
    let before: Option<bool> = transaction
        .query_row(
            "SELECT may_change FROM shares
             WHERE owner = ?1 AND record_key = ?2 AND shared_with = ?3",
            params![share.owner.0, share.record_key, share.shared_with.0],
            |row| row.get(0),
        )
        .optional()?;
    if before == Some(share.may_change) {
        return Ok(ShareChange::Unchanged);
    }
    transaction.execute(
        "INSERT INTO shares (owner, record_key, shared_with, may_change) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (owner, record_key, shared_with) DO UPDATE SET may_change = excluded.may_change",
        params![
            share.owner.0,
            share.record_key,
            share.shared_with.0,
            share.may_change
        ],
    )?;
    for log_of in [&share.shared_with, &share.owner] {
        tell(
            transaction,
            log_of,
            SHARE_STARTED,
            share,
            Some(&share.owner),
            at,
        )?;
    }
    Ok(match before {
        Some(_) => ShareChange::Changed,
        None => ShareChange::Started,
    })
}

fn end_share_in(
    transaction: &Transaction<'_>,
    share: &ShareEnded,
    by: Option<&PersonId>,
    at: Timestamp,
) -> rusqlite::Result<bool> {
    let ended = transaction.execute(
        "DELETE FROM shares WHERE owner = ?1 AND record_key = ?2 AND shared_with = ?3",
        params![share.owner.0, share.record_key, share.shared_with.0],
    )?;
    if ended == 0 {
        return Ok(false);
    }
    for log_of in [&share.shared_with, &share.owner] {
        tell(transaction, log_of, SHARE_ENDED, share, by, at)?;
    }
    Ok(true)
}

/// End every share of one record, inside a transaction of the caller: the record is
/// deleted, or `moved_to_household`.
pub(crate) fn end_all_shares_in(
    transaction: &Transaction<'_>,
    owner: &PersonId,
    record_key: &str,
    moved_to_household: bool,
    by: Option<&PersonId>,
    at: Timestamp,
) -> rusqlite::Result<()> {
    let persons: Vec<PersonId> = transaction
        .prepare("SELECT shared_with FROM shares WHERE owner = ?1 AND record_key = ?2")?
        .query_map(params![owner.0, record_key], |row| row.get(0).map(PersonId))?
        .collect::<rusqlite::Result<_>>()?;
    for person in persons {
        let share = ShareEnded {
            owner: owner.clone(),
            record_key: record_key.to_owned(),
            shared_with: person,
            moved_to_household,
        };
        end_share_in(transaction, &share, by, at)?;
    }
    Ok(())
}

/// What `person` may do now with a record, or with something in a record, that `owner`
/// shares with them. As [`Database::may_change_shared`].
pub(crate) fn may_change_in(
    c: &Connection,
    owner: &PersonId,
    record_key: &str,
    person: &PersonId,
) -> rusqlite::Result<Option<bool>> {
    c.query_row(
        concat!(
            "SELECT may_change FROM shares
             WHERE owner = ?1 AND shared_with = ?3
               AND (record_key = ?2 OR substr(?2, 1, length(record_key) + 1) = record_key || '/')
               AND ",
            owner_is_here!()
        ),
        params![owner.0, record_key, person.0],
        |row| row.get(0),
    )
    .optional()
}

/// The owner is removed from the household: the others' devices drop what they held of
/// the owner's records. The shares stay, for when the owner is restored.
pub(crate) fn pause_shares_in(
    transaction: &Transaction<'_>,
    owner: &PersonId,
    at: Timestamp,
) -> rusqlite::Result<()> {
    for share in shares_of(transaction, owner)? {
        let ended = ShareEnded {
            owner: share.owner,
            record_key: share.record_key,
            shared_with: share.shared_with.clone(),
            moved_to_household: false,
        };
        tell(
            transaction,
            &share.shared_with,
            SHARE_ENDED,
            &ended,
            None,
            at,
        )?;
    }
    Ok(())
}

/// The owner is restored: each share goes on. It gets a new id, so the others' devices,
/// which dropped the record, get its history anew.
pub(crate) fn resume_shares_in(
    transaction: &Transaction<'_>,
    owner: &PersonId,
    at: Timestamp,
) -> rusqlite::Result<()> {
    let shares = shares_of(transaction, owner)?;
    transaction.execute("DELETE FROM shares WHERE owner = ?1", params![owner.0])?;
    for share in shares {
        transaction.execute(
            "INSERT INTO shares (owner, record_key, shared_with, may_change)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                share.owner.0,
                share.record_key,
                share.shared_with.0,
                share.may_change
            ],
        )?;
        tell(
            transaction,
            &share.shared_with,
            SHARE_STARTED,
            &share,
            None,
            at,
        )?;
    }
    Ok(())
}

fn shares_of(
    transaction: &Transaction<'_>,
    owner: &PersonId,
) -> rusqlite::Result<Vec<ShareStarted>> {
    transaction
        .prepare(
            "SELECT record_key, shared_with, may_change FROM shares
             WHERE owner = ?1 ORDER BY share_id",
        )?
        .query_map(params![owner.0], |row| {
            Ok(ShareStarted {
                owner: owner.clone(),
                record_key: row.get(0)?,
                shared_with: PersonId(row.get(1)?),
                may_change: row.get(2)?,
            })
        })?
        .collect()
}

/// Add an event about a share to a person's log.
fn tell(
    transaction: &Transaction<'_>,
    log_of: &PersonId,
    kind: &str,
    data: &impl Serialize,
    by: Option<&PersonId>,
    at: Timestamp,
) -> rusqlite::Result<()> {
    let data = serde_json::to_value(data)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    append_in(
        transaction,
        &LogId::Person(log_of.clone()),
        at,
        &NewEvent {
            change: None,
            kind: kind.to_owned(),
            // The key belongs to the owner's log, so it is only in the data. That also
            // keeps this event from the others the record is shared with.
            record_key: None,
            based_on: None,
            creates_record: false,
            by: by.cloned(),
            data,
        },
    )?;
    Ok(())
}

/// The owners who share at least one record with this person.
pub(super) fn owners_sharing_with(
    c: &Connection,
    person: &PersonId,
) -> rusqlite::Result<Vec<PersonId>> {
    let mut statement = c.prepare(concat!(
        "SELECT DISTINCT owner FROM shares WHERE shared_with = ?1 AND ",
        owner_is_here!(),
        " ORDER BY owner"
    ))?;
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
            c.prepare(concat!(
                "SELECT share_id FROM shares WHERE owner = ?1 AND shared_with = ?2
                 AND share_id NOT IN
                     (SELECT share_id FROM share_history_deliveries WHERE device = ?3)
                 AND ",
                owner_is_here!(),
                " ORDER BY share_id"
            ))?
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
            let owner: Option<String> = c
                .query_row(
                    concat!(
                        "SELECT owner FROM shares WHERE share_id = ?1 AND ",
                        owner_is_here!()
                    ),
                    params![share.0],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(owner) = owner else {
                return Ok(Vec::new());
            };
            c.prepare(concat!(
                "SELECT events.seq, events.kind, events.record_key, events.by_person, events.at,
                        events.event_json
                 FROM events JOIN shares ON shares.share_id = ?2
                 WHERE events.log = ?1 AND events.seq > ?3 AND events.seq <= ?4 AND ",
                event_is_in_share!(),
                " ORDER BY events.seq LIMIT ?5"
            ))?
            .query_map(
                params![
                    log_key(&LogId::Person(PersonId(owner))),
                    share.0,
                    to_i64(after.0),
                    to_i64(up_to.0),
                    limit
                ],
                row_event,
            )?
            .collect()
        })
    }

    async fn may_change(
        &self,
        device: &DeviceId,
        log: &LogId,
        record_key: &str,
    ) -> Result<bool, PortError> {
        let (Some(DeviceAccess::Personal(person)), LogId::Person(owner)) =
            (self.devices().access(device)?, log)
        else {
            return Ok(false);
        };
        let may_change = self.db().may_change_shared(owner, record_key, &person)?;
        Ok(may_change == Some(true))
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
