//! The device's own id, kept so it survives a restart.

use std::sync::atomic::Ordering;

use heem_core::ports::PortError;
use heem_protocol::ids::{DeviceId, PersonId};
use rusqlite::{Connection, OptionalExtension, params};

use super::{DeviceStore, empty_sync_state, port_error};

/// What stands before the kept person id once home no longer signs the device
/// in as that person.
const FORMER_PERSON_PREFIX: &str = "former:";

/// The kept row as written, with the mark of a former person.
fn person_row(connection: &Connection) -> Result<Option<String>, PortError> {
    connection
        .query_row(
            "SELECT person_id FROM signed_in_person WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(port_error)
}

/// The id of the person the device is signed in as, empty for a household
/// device. None when nothing is kept, or only a former person.
pub(super) fn kept_person_id_in(connection: &Connection) -> Result<Option<String>, PortError> {
    Ok(person_row(connection)?.filter(|id| !id.starts_with(FORMER_PERSON_PREFIX)))
}

/// One sign-in of this device: its id and the moment the id was kept. A reset
/// followed by a new sign-in with the same id is a new generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedInGeneration {
    pub device: DeviceId,
    pub signed_in_at_ms: i64,
}

impl DeviceStore {
    /// Keep the id the server gave this device, replacing an earlier one. The
    /// kept time is `signed_in_at_ms`, or one past an earlier row's time when
    /// that is later, so a new sign-in always writes a new generation.
    pub fn keep_signed_in_device(
        &self,
        device: &DeviceId,
        signed_in_at_ms: i64,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT OR REPLACE INTO signed_in_device (id, device_id, signed_in_at) \
                 VALUES (1, ?1, MAX(?2, \
                    COALESCE((SELECT signed_in_at + 1 FROM signed_in_device WHERE id = 1), ?2)))",
                params![device.0, signed_in_at_ms],
            )
            .map(|_| ())
            .map_err(port_error)
    }

    /// Keep who the server said this device is signed in as: the person, or
    /// none for a household device. None is kept as an empty id, so that a
    /// device with nothing kept is never taken for a household device.
    pub fn keep_signed_in_person(&self, person: Option<&PersonId>) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT OR REPLACE INTO signed_in_person (id, person_id) VALUES (1, ?1)",
                params![person.map_or("", |person| person.0.as_str())],
            )
            .map(|_| ())
            .map_err(port_error)
    }

    /// Home no longer says whose this device is: nobody is told any more. The
    /// row stays, marked, for [`Self::empty_for_another_person`] to compare.
    pub fn forget_signed_in_person(&self) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "UPDATE signed_in_person SET person_id = ?1 || person_id \
                 WHERE substr(person_id, 1, length(?1)) <> ?1",
                [FORMER_PERSON_PREFIX],
            )
            .map(|_| ())
            .map_err(port_error)
    }

    /// Home signed this device in as `person`, or as a household device. When
    /// the store holds what belongs to another one, it is emptied, as a pairing
    /// with another home does. With `unknown_is_another`, a store that does not
    /// know whose it is counts as another's. Without a kept sign-in there is
    /// nothing to compare. True when it was emptied.
    ///
    /// When this fails, the store answers nothing (see [`Self::lock`]) until a
    /// later check succeeds, so nothing of the other person is sent or shown.
    pub fn empty_for_another_person(
        &self,
        person: Option<&PersonId>,
        unknown_is_another: bool,
    ) -> Result<bool, PortError> {
        let emptied = {
            let mut connection = self.lock_unchecked()?;
            let emptied = self.empty_if_another(&mut connection, person, unknown_is_another);
            // Set before the connection is free again.
            self.holds_another_person
                .store(emptied.is_err(), Ordering::SeqCst);
            emptied?
        };
        if emptied {
            self.sync_state_emptied();
        }
        Ok(emptied)
    }

    fn empty_if_another(
        &self,
        connection: &mut Connection,
        person: Option<&PersonId>,
        unknown_is_another: bool,
    ) -> Result<bool, PortError> {
        let transaction = connection.transaction().map_err(port_error)?;
        let signed_in: bool = transaction
            .query_row("SELECT EXISTS (SELECT 1 FROM kept_sign_in)", [], |row| {
                row.get(0)
            })
            .map_err(port_error)?;
        let previous = person_row(&transaction)?;
        let another = signed_in
            && match &previous {
                Some(previous) => {
                    let previous = previous
                        .strip_prefix(FORMER_PERSON_PREFIX)
                        .unwrap_or(previous);
                    previous != person.map_or("", |person| person.0.as_str())
                }
                None => unknown_is_another,
            };
        if another {
            empty_sync_state(&transaction)?;
            self.reset_generation.fetch_add(1, Ordering::SeqCst);
            transaction.commit().map_err(port_error)?;
        }
        Ok(another)
    }

    /// The kept person of this device.
    pub fn signed_in_person(&self) -> Result<Option<PersonId>, PortError> {
        Ok(self
            .kept_person_id()?
            .filter(|id| !id.is_empty())
            .map(PersonId))
    }

    /// Whether the server said that this device is a household device.
    pub fn signed_in_household(&self) -> Result<bool, PortError> {
        Ok(self.kept_person_id()?.is_some_and(|id| id.is_empty()))
    }

    fn kept_person_id(&self) -> Result<Option<String>, PortError> {
        kept_person_id_in(&*self.lock()?)
    }

    /// The kept id with its sign-in time, when this device has signed in.
    pub fn signed_in_generation(&self) -> Result<Option<SignedInGeneration>, PortError> {
        self.lock()?
            .query_row(
                "SELECT device_id, signed_in_at FROM signed_in_device WHERE id = 1",
                [],
                |row| {
                    Ok(SignedInGeneration {
                        device: DeviceId(row.get(0)?),
                        signed_in_at_ms: row.get(1)?,
                    })
                },
            )
            .optional()
            .map_err(port_error)
    }
}
