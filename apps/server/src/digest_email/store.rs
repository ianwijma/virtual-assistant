//! Up to when each person's digests went, and the digests that are on their way.

use heem_core::ports::PortError;
use heem_protocol::ids::{PersonId, Timestamp};
use rusqlite::{OptionalExtension, Row, params};

use crate::db::Database;

/// A digest that the mail server has not taken yet.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PendingDigest {
    pub digest_id: String,
    pub covered_from: Timestamp,
    pub covered_until: Timestamp,
    pub failed_tries: u32,
    /// The mail server refused the last try: it certainly did not go out.
    pub is_refused: bool,
    /// None: refused for good, so it is not tried again.
    pub next_try_at: Option<Timestamp>,
}

pub(super) struct DigestStore {
    db: Database,
}

impl DigestStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Up to when this person's digests went. The first time it is `now`: what happened
    /// before the digest was switched on is not told.
    pub fn covered_until(&self, person: &PersonId, now: Timestamp) -> Result<Timestamp, PortError> {
        self.db.with(|connection| {
            connection.execute(
                "INSERT OR IGNORE INTO digest_progress (person_id, covered_until) VALUES (?1, ?2)",
                params![person.0, now.0],
            )?;
            connection.query_row(
                "SELECT covered_until FROM digest_progress WHERE person_id = ?1",
                [&person.0],
                |row| Ok(Timestamp(row.get(0)?)),
            )
        })
    }

    /// The digest of this person that is on its way.
    pub fn send_of(&self, person: &PersonId) -> Result<Option<PendingDigest>, PortError> {
        let read = |row: &Row<'_>| {
            Ok(PendingDigest {
                digest_id: row.get(0)?,
                covered_from: Timestamp(row.get(1)?),
                covered_until: Timestamp(row.get(2)?),
                failed_tries: row.get(3)?,
                is_refused: row.get(4)?,
                next_try_at: row.get::<_, Option<i64>>(5)?.map(Timestamp),
            })
        };
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT digest_id, covered_from, covered_until, failed_tries, is_refused, \
                     next_try_at FROM digest_sends WHERE person_id = ?1",
                    [&person.0],
                    read,
                )
                .optional()
        })
    }

    /// Move on to the end of a stretch, with the digest that is to be sent about it, both
    /// or neither. None: nothing happened in it. It takes the place of a digest that was
    /// refused, whose time it covers too.
    pub fn cover(
        &self,
        person: &PersonId,
        until: Timestamp,
        send: Option<&PendingDigest>,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "UPDATE digest_progress SET covered_until = ?2 WHERE person_id = ?1",
                params![person.0, until.0],
            )?;
            transaction.execute("DELETE FROM digest_sends WHERE person_id = ?1", [&person.0])?;
            if let Some(send) = send {
                transaction.execute(
                    "INSERT INTO digest_sends (digest_id, person_id, covered_from, \
                     covered_until, failed_tries, is_refused, next_try_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        send.digest_id,
                        person.0,
                        send.covered_from.0,
                        send.covered_until.0,
                        send.failed_tries,
                        send.is_refused,
                        send.next_try_at.map(|at| at.0)
                    ],
                )?;
            }
            transaction.commit()
        })
    }

    /// A try failed: the next one is at `next_try_at`, or never. `is_refused` as in
    /// [`PendingDigest`].
    pub fn postpone(
        &self,
        digest_id: &str,
        is_refused: bool,
        next_try_at: Option<Timestamp>,
    ) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "UPDATE digest_sends SET failed_tries = failed_tries + 1, is_refused = ?2, \
                 next_try_at = ?3 WHERE digest_id = ?1",
                params![digest_id, is_refused, next_try_at.map(|at| at.0)],
            )?;
            Ok(())
        })
    }

    /// A digest was taken by the mail server, or has nothing to tell any more.
    pub fn finish(&self, digest_id: &str) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute("DELETE FROM digest_sends WHERE digest_id = ?1", [digest_id])?;
            Ok(())
        })
    }

    /// This person has no digest: switched on later, it starts anew.
    pub fn forget(&self, person: &PersonId) -> Result<(), PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            for table in ["digest_progress", "digest_sends"] {
                transaction.execute(
                    &format!("DELETE FROM {table} WHERE person_id = ?1"),
                    [&person.0],
                )?;
            }
            transaction.commit()
        })
    }
}
