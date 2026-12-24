//! The device's own id, kept so it survives a restart.

use heem_core::ports::PortError;
use heem_protocol::ids::{DeviceId, PersonId};
use rusqlite::{OptionalExtension, params};

use super::{DeviceStore, port_error};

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

    /// Keep nothing about whose this device is.
    pub fn forget_signed_in_person(&self) -> Result<(), PortError> {
        self.lock()?
            .execute("DELETE FROM signed_in_person", [])
            .map(|_| ())
            .map_err(port_error)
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
        self.lock()?
            .query_row(
                "SELECT person_id FROM signed_in_person WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)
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
