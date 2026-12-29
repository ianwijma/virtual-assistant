//! Devices, their credentials, and the answer to "what may this device follow".

use heem_core::ports::PortError;
use heem_protocol::ids::{Credential, DeviceId, PersonId};
use heem_protocol::people::Role;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind};
use rusqlite::{OptionalExtension, Row, params};

use super::Identity;
use super::secrets::{hash_credential, new_credential};
use crate::db::devices::{DeviceAccess, Devices};

/// A registered device whose credential still works.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// The device's id.
    pub id: DeviceId,
    /// Whether the device is personal or household.
    pub kind: DeviceKind,
    /// The person a personal device belongs to.
    pub person: Option<PersonId>,
    /// The name of the device.
    pub name: String,
    /// The room the device is in.
    pub room: Option<String>,
    /// What the device can do.
    pub capabilities: Capabilities,
}

/// A device that is about to be registered.
#[derive(Clone, Debug)]
pub struct NewDevice {
    /// The id the device gets.
    pub id: DeviceId,
    /// Whether the device is personal or household.
    pub kind: DeviceKind,
    /// The person a personal device belongs to.
    pub person: Option<PersonId>,
    /// The name of the device.
    pub name: String,
    /// The room the device is in.
    pub room: Option<String>,
    /// What the device can do.
    pub capabilities: Capabilities,
}

fn kind_text(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Personal => "personal",
        DeviceKind::Household => "household",
    }
}

/// The columns of a device, then the join that leaves out revoked devices and
/// devices of a removed person.
const ACTIVE_DEVICES: &str =
    "SELECT d.device_id, d.device_kind, d.person_id, d.device_name, r.room_name, d.capabilities_json
     FROM devices d LEFT JOIN people p ON p.person_id = d.person_id
     LEFT JOIN device_rooms dr ON dr.device_id = d.device_id
     LEFT JOIN rooms r ON r.room_id = dr.room_id
     WHERE d.revoked_at IS NULL AND (d.person_id IS NULL OR p.removed_at IS NULL)";

fn insert_device(
    c: &rusqlite::Connection,
    device: NewDevice,
    credential: &Credential,
    capabilities_json: &str,
    now: i64,
) -> rusqlite::Result<usize> {
    let inserted = c.execute(
        "INSERT INTO devices (device_id, device_kind, person_id, device_name,
             capabilities_json, credential_hash, registered_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            device.id.0,
            kind_text(device.kind),
            device.person.map(|person| person.0),
            device.name,
            capabilities_json,
            hash_credential(credential),
            now
        ],
    )?;
    if let Some(room) = device
        .room
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty())
    {
        super::rooms::put_device_in_room(c, &device.id.0, Some(room), now)?;
    }
    Ok(inserted)
}

/// One device with everything the admin panel lists, revoked or not.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceRecord {
    /// The device's id.
    pub id: DeviceId,
    /// Whether the device is personal or household.
    pub kind: DeviceKind,
    /// The person a personal device belongs to.
    pub person: Option<PersonId>,
    /// The name of the device.
    pub name: String,
    /// The name of the room the device is in.
    pub room_name: Option<String>,
    /// When the device was registered.
    pub registered_at: i64,
    /// Whether the credential was cancelled.
    pub revoked: bool,
    /// What the device can do.
    pub capabilities: Capabilities,
}

const DEVICE_RECORDS: &str = "SELECT d.device_id, d.device_kind, d.person_id, d.device_name,
        r.room_name, d.registered_at, d.revoked_at IS NOT NULL, d.capabilities_json
     FROM devices d
     LEFT JOIN device_rooms dr ON dr.device_id = d.device_id
     LEFT JOIN rooms r ON r.room_id = dr.room_id";

fn record_from_row(row: &Row<'_>) -> rusqlite::Result<DeviceRecord> {
    let kind: String = row.get(1)?;
    let capabilities_json: String = row.get(7)?;
    Ok(DeviceRecord {
        id: DeviceId(row.get(0)?),
        kind: if kind == "personal" {
            DeviceKind::Personal
        } else {
            DeviceKind::Household
        },
        person: row.get::<_, Option<String>>(2)?.map(PersonId),
        name: row.get(3)?,
        room_name: row.get(4)?,
        registered_at: row.get(5)?,
        revoked: row.get(6)?,
        capabilities: serde_json::from_str(&capabilities_json).unwrap_or_default(),
    })
}

fn device_from_row(row: &Row<'_>) -> rusqlite::Result<Device> {
    let kind: String = row.get(1)?;
    let capabilities_json: String = row.get(5)?;
    Ok(Device {
        id: DeviceId(row.get(0)?),
        kind: if kind == "personal" {
            DeviceKind::Personal
        } else {
            DeviceKind::Household
        },
        person: row.get::<_, Option<String>>(2)?.map(PersonId),
        name: row.get(3)?,
        room: row.get(4)?,
        capabilities: serde_json::from_str(&capabilities_json).unwrap_or_default(),
    })
}

impl Identity {
    /// Register a device and give it a new credential. Only the credential's hash is kept.
    pub fn register_device(&self, device: NewDevice) -> Result<Credential, PortError> {
        let credential = new_credential();
        let capabilities_json = serde_json::to_string(&device.capabilities)
            .map_err(|e| PortError::other(e.to_string()))?;
        let now = self.clock.now().0;
        self.db
            .with(|c| insert_device(c, device, &credential, &capabilities_json, now))?;
        Ok(credential)
    }

    /// Register a household device that was approved with an invite, if it has
    /// one. In one transaction the invite is checked again (not withdrawn, not
    /// expired, uses left), its use is counted, and the device is stored with
    /// its form. Gives `None` when the invite no longer works; nothing is stored
    /// then.
    pub fn register_device_with_invite(
        &self,
        device: NewDevice,
        form: DeviceForm,
        invite: Option<&str>,
    ) -> Result<Option<Credential>, PortError> {
        let credential = new_credential();
        let capabilities_json = serde_json::to_string(&device.capabilities)
            .map_err(|e| PortError::other(e.to_string()))?;
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            if let Some(code) = invite {
                let counted = tx.execute(
                    "UPDATE device_invites SET devices_added = devices_added + 1
                     WHERE invite_code = ?1 AND withdrawn_at IS NULL
                       AND (valid_until IS NULL OR valid_until >= ?2)
                       AND (max_devices IS NULL OR devices_added < max_devices)",
                    params![code, now],
                )?;
                if counted == 0 {
                    return Ok(None);
                }
            }
            let id = device.id.clone();
            insert_device(&tx, device, &credential, &capabilities_json, now)?;
            super::device_forms::put_device_form(&tx, &id, form, now)?;
            tx.commit()?;
            Ok(Some(credential))
        })
    }

    /// Give a device that is not revoked a fresh credential, which replaces the
    /// old one. `None` when there is no such device.
    pub fn replace_credential(&self, id: &DeviceId) -> Result<Option<Credential>, PortError> {
        let credential = new_credential();
        let hash = hash_credential(&credential);
        self.db
            .with(|c| {
                c.execute(
                    "UPDATE devices SET credential_hash = ?2 WHERE device_id = ?1 AND revoked_at IS NULL",
                    params![id.0, hash],
                )
            })
            .map(|changed| (changed > 0).then_some(credential))
    }

    /// Undo [`Self::register_device_with_invite`] for a device that has not said
    /// hello with its credential: revoke it if it is not revoked yet, give the invite
    /// its use back in any case and remove its request to join, in one transaction.
    /// Call it once per grant.
    pub fn undo_device_with_invite(
        &self,
        id: &DeviceId,
        invite: Option<&str>,
    ) -> Result<(), PortError> {
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            tx.execute(
                "UPDATE devices SET revoked_at = ?2 WHERE device_id = ?1 AND revoked_at IS NULL",
                params![id.0, now],
            )?;
            if let Some(code) = invite {
                tx.execute(
                    "UPDATE device_invites SET devices_added = devices_added - 1
                     WHERE invite_code = ?1 AND devices_added > 0",
                    [code],
                )?;
            }
            tx.execute("DELETE FROM waiting_devices WHERE device_id = ?1", [&id.0])?;
            tx.commit()
        })
    }

    /// The device that holds this credential. `None` when it is unknown, revoked,
    /// or belongs to a person who was removed.
    pub fn device_by_credential(
        &self,
        credential: &Credential,
    ) -> Result<Option<Device>, PortError> {
        let hash = hash_credential(credential);
        self.db.with(|c| {
            c.query_row(
                &format!("{ACTIVE_DEVICES} AND d.credential_hash = ?1"),
                [&hash],
                device_from_row,
            )
            .optional()
        })
    }

    /// The devices of a person that are not revoked, also while the person is removed.
    pub fn devices_of_person(&self, person: &PersonId) -> Result<Vec<DeviceId>, PortError> {
        self.db.with(|c| {
            let mut statement = c.prepare(
                "SELECT device_id FROM devices WHERE person_id = ?1 AND revoked_at IS NULL
                 ORDER BY registered_at, rowid",
            )?;
            statement
                .query_map([&person.0], |row| Ok(DeviceId(row.get(0)?)))?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// The device with this id, when its credential still works.
    pub fn device_by_id(&self, id: &DeviceId) -> Result<Option<Device>, PortError> {
        self.db.with(|c| {
            c.query_row(
                &format!("{ACTIVE_DEVICES} AND d.device_id = ?1"),
                [&id.0],
                device_from_row,
            )
            .optional()
        })
    }

    /// Every device that was registered, revoked ones too, oldest first.
    pub fn list_devices(&self) -> Result<Vec<DeviceRecord>, PortError> {
        self.db.with(|c| {
            let mut statement = c.prepare(&format!(
                "{DEVICE_RECORDS} ORDER BY d.registered_at, d.rowid"
            ))?;
            statement
                .query_map([], record_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    /// One registered device, revoked or not.
    pub fn device_record(&self, id: &DeviceId) -> Result<Option<DeviceRecord>, PortError> {
        self.db.with(|c| {
            c.query_row(
                &format!("{DEVICE_RECORDS} WHERE d.device_id = ?1"),
                [&id.0],
                record_from_row,
            )
            .optional()
        })
    }

    /// Give a device a new name. `false` when there is no such device.
    pub fn rename_device(&self, id: &DeviceId, name: &str) -> Result<bool, PortError> {
        self.db
            .with(|c| {
                c.execute(
                    "UPDATE devices SET device_name = ?2 WHERE device_id = ?1",
                    params![id.0, name],
                )
            })
            .map(|changed| changed > 0)
    }

    /// Cancel a device's credential. Returns whether a working device was revoked.
    pub fn revoke_device(&self, id: &DeviceId) -> Result<bool, PortError> {
        let now = self.clock.now().0;
        self.db
            .with(|c| {
                c.execute(
                    "UPDATE devices SET revoked_at = ?2 WHERE device_id = ?1 AND revoked_at IS NULL",
                    params![id.0, now],
                )
            })
            .map(|changed| changed > 0)
    }

    /// Store what a device can do now.
    pub fn set_capabilities(
        &self,
        id: &DeviceId,
        capabilities: &Capabilities,
    ) -> Result<(), PortError> {
        let capabilities_json =
            serde_json::to_string(capabilities).map_err(|e| PortError::other(e.to_string()))?;
        self.db
            .with(|c| {
                c.execute(
                    "UPDATE devices SET capabilities_json = ?2 WHERE device_id = ?1 AND revoked_at IS NULL",
                    params![id.0, capabilities_json],
                )
            })
            .map(|_| ())
    }
}

impl Devices for Identity {
    fn access(&self, device: &DeviceId) -> Result<Option<DeviceAccess>, PortError> {
        Ok(self
            .device_by_id(device)?
            .map(|device| match device.person {
                Some(person) => DeviceAccess::Personal(person),
                None => DeviceAccess::Household,
            }))
    }

    fn is_of_admin(&self, device: &DeviceId) -> Result<bool, PortError> {
        let Some(person) = self.device_by_id(device)?.and_then(|device| device.person) else {
            return Ok(false);
        };
        Ok(self
            .person_by_id(&person)?
            .is_some_and(|person| !person.removed && person.role == Role::Admin))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;
    use crate::db::Database;
    use crate::pairing::invites::DeviceInvites;

    #[test]
    fn undo_refunds_the_invite_also_when_the_device_was_revoked_already() {
        let db = Database::open_in_memory().unwrap();
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let identity = Identity::new(db.clone(), clock.clone());
        let invites = DeviceInvites::new(db, clock);
        let admin = identity
            .create_first_admin("a@example.org")
            .unwrap()
            .unwrap();
        let code = invites.create(&admin.id, Some(1), None).unwrap();
        let id = DeviceId("device-1".to_string());
        let device = NewDevice {
            id: id.clone(),
            kind: DeviceKind::Household,
            person: None,
            name: "kitchen".to_string(),
            room: None,
            capabilities: Capabilities::default(),
        };
        let credential = identity
            .register_device_with_invite(device, DeviceForm::Tablet, Some(&code))
            .unwrap();
        assert!(credential.is_some());
        assert!(invites.check(&code).unwrap().is_err());
        // An admin revokes the device before the grant is written.
        assert!(identity.revoke_device(&id).unwrap());
        identity.undo_device_with_invite(&id, Some(&code)).unwrap();
        assert!(invites.check(&code).unwrap().is_ok());
    }
}
