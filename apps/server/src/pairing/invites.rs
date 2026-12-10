//! Invite codes an admin makes for household devices.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_protocol::ids::{PersonId, Timestamp};
use heem_protocol::signin::RefusedReason;
use rusqlite::{OptionalExtension, params};

use crate::db::Database;
use crate::identity::secrets::six_digits;

/// An invite as it is stored.
struct StoredInvite {
    max_devices: Option<i64>,
    valid_until: Option<i64>,
    devices_added: i64,
    withdrawn: bool,
}

/// An invite that still works.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenInvite {
    /// The six digit code.
    pub code: String,
    /// How many devices may use it. Unlimited when absent.
    pub max_devices: Option<u32>,
    /// How many devices were added with it.
    pub devices_added: u32,
    /// Until when it works. Unlimited when absent.
    pub valid_until: Option<Timestamp>,
    /// The person who made it.
    pub created_by: PersonId,
}

/// The invite codes, kept in the database.
#[derive(Clone)]
pub struct DeviceInvites {
    db: Database,
    clock: Arc<dyn Clock>,
}

impl DeviceInvites {
    /// Invites on top of the database.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    /// Make an invite and give its six digit code. `max_devices` and `valid_until`
    /// are unlimited when absent.
    pub fn create(
        &self,
        created_by: &PersonId,
        max_devices: Option<u32>,
        valid_until: Option<Timestamp>,
    ) -> Result<String, PortError> {
        let now = self.clock.now().0;
        loop {
            let code = six_digits();
            let inserted = self.db.with(|c| {
                c.execute(
                    "INSERT INTO device_invites
                         (invite_code, max_devices, valid_until, created_by_person, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT (invite_code) DO NOTHING",
                    params![
                        code,
                        max_devices,
                        valid_until.map(|t| t.0),
                        created_by.0,
                        now
                    ],
                )
            })?;
            if inserted > 0 {
                return Ok(code);
            }
        }
    }

    /// Whether the code can be used now: `Wrong` for an unknown, withdrawn or used up
    /// invite, `Expired` after its end time.
    pub fn check(&self, code: &str) -> Result<Result<(), RefusedReason>, PortError> {
        let now = self.clock.now().0;
        let invite = self.db.with(|c| {
            c.query_row(
                "SELECT max_devices, valid_until, devices_added, withdrawn_at
                 FROM device_invites WHERE invite_code = ?1",
                [code.trim()],
                |row| {
                    Ok(StoredInvite {
                        max_devices: row.get(0)?,
                        valid_until: row.get(1)?,
                        devices_added: row.get(2)?,
                        withdrawn: row.get::<_, Option<i64>>(3)?.is_some(),
                    })
                },
            )
            .optional()
        })?;
        Ok(match invite {
            None => Err(RefusedReason::Wrong),
            Some(invite) if invite.withdrawn => Err(RefusedReason::Wrong),
            Some(invite) if invite.valid_until.is_some_and(|end| end < now) => {
                Err(RefusedReason::Expired)
            }
            Some(invite)
                if invite
                    .max_devices
                    .is_some_and(|max| invite.devices_added >= max) =>
            {
                Err(RefusedReason::Wrong)
            }
            Some(_) => Ok(()),
        })
    }

    /// Every invite that still works, oldest first.
    pub fn list(&self) -> Result<Vec<OpenInvite>, PortError> {
        let now = self.clock.now().0;
        self.db.with(|c| {
            let mut statement = c.prepare(
                "SELECT invite_code, max_devices, devices_added, valid_until, created_by_person
                 FROM device_invites
                 WHERE withdrawn_at IS NULL
                   AND (valid_until IS NULL OR valid_until >= ?1)
                   AND (max_devices IS NULL OR devices_added < max_devices)
                 ORDER BY created_at, rowid",
            )?;
            statement
                .query_map([now], |row| {
                    Ok(OpenInvite {
                        code: row.get(0)?,
                        max_devices: row.get(1)?,
                        devices_added: row.get(2)?,
                        valid_until: row.get::<_, Option<i64>>(3)?.map(Timestamp),
                        created_by: PersonId(row.get(4)?),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// Withdraw an invite. Returns whether there was one that was not withdrawn yet.
    pub fn withdraw(&self, code: &str) -> Result<bool, PortError> {
        let now = self.clock.now().0;
        self.db
            .with(|c| {
                c.execute(
                    "UPDATE device_invites SET withdrawn_at = ?2
                     WHERE invite_code = ?1 AND withdrawn_at IS NULL",
                    params![code.trim(), now],
                )
            })
            .map(|changed| changed > 0)
    }
}
