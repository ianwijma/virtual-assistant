//! Devices, their credentials, and the answer to "what may this device follow".

use std::collections::BTreeSet;

use heem_core::ports::PortError;
use heem_protocol::ids::{Credential, DeviceId, PersonId, Timestamp};
use heem_protocol::people::Role;
use heem_protocol::session::Capabilities;
use heem_protocol::signin::{DeviceForm, DeviceKind, ExistingDevice};
use rusqlite::{OptionalExtension, Row, params};

use super::secrets::{hash_browser_key, hash_credential, new_credential};
use super::{Identity, form_from_text};
use crate::db::devices::{DeviceAccess, Devices};
use crate::pairing::{WaitingRequest, return_invite_use};

/// A registered device that is signed in: its credential still works.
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

/// The columns of a device, then the join that leaves out revoked and signed-out devices
/// and devices of a removed person.
const ACTIVE_DEVICES: &str =
    "SELECT d.device_id, d.device_kind, d.person_id, d.device_name, r.room_name, d.capabilities_json
     FROM devices d LEFT JOIN people p ON p.person_id = d.person_id
     LEFT JOIN device_rooms dr ON dr.device_id = d.device_id
     LEFT JOIN rooms r ON r.room_id = dr.room_id
     WHERE d.revoked_at IS NULL AND d.signed_out_at IS NULL
       AND (d.person_id IS NULL OR p.removed_at IS NULL)";

/// The name of a room as it is stored. None for no room.
fn room_to_store(room: Option<&str>) -> Option<&str> {
    room.map(str::trim).filter(|room| !room.is_empty())
}

/// The sign-in of a device ends, in the transaction that ends it: the one-time links to the
/// admin panel that it made go with it.
fn end_links_of(c: &rusqlite::Connection, device: &DeviceId) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM admin_links WHERE issued_by_device = ?1",
        [&device.0],
    )?;
    Ok(())
}

/// Another installation becomes this device: forget what the earlier one made, and how far
/// it had stored the logs and the shared histories. The next one has nothing yet.
fn forget_installation(c: &rusqlite::Connection, device: &DeviceId) -> rusqlite::Result<()> {
    end_links_of(c, device)?;
    c.execute("DELETE FROM positions WHERE device = ?1", [&device.0])?;
    c.execute(
        "DELETE FROM share_history_deliveries WHERE device = ?1",
        [&device.0],
    )?;
    Ok(())
}

/// Let what is being set up take the place of the device `new.id`: that device keeps its id
/// and everything that is stored for it, and gets this name, room, form, capabilities and
/// credential. `false`, and nothing changed, when it is not there, is removed, is of
/// another kind or person, or when one of the two is an admin panel.
fn take_place(
    c: &rusqlite::Connection,
    new: &NewDevice,
    form: DeviceForm,
    credential: &Credential,
    now: i64,
) -> rusqlite::Result<bool> {
    if form == DeviceForm::AdminPanel {
        return Ok(false);
    }
    let taken = c.execute(
        "UPDATE devices
         SET device_name = ?4, capabilities_json = ?5, credential_hash = ?6, signed_out_at = NULL
         WHERE device_id = ?1 AND device_kind = ?2 AND person_id IS ?3 AND revoked_at IS NULL
           AND device_id NOT IN
               (SELECT device_id FROM device_forms WHERE device_form = 'admin_panel')",
        params![
            new.id.0,
            kind_text(new.kind),
            new.person.as_ref().map(|person| &person.0),
            new.name,
            capabilities_text(&new.capabilities)?,
            hash_credential(credential),
        ],
    )?;
    if taken == 0 {
        return Ok(false);
    }
    super::rooms::put_device_in_room(c, &new.id.0, room_to_store(new.room.as_deref()), now)?;
    super::device_forms::put_device_form(c, &new.id, form, now)?;
    forget_installation(c, &new.id)?;
    Ok(true)
}

/// Cancel a device's credential for good. Whether it was not revoked yet. In a transaction,
/// as [`sign_out`].
fn revoke(c: &rusqlite::Connection, device: &DeviceId, now: i64) -> rusqlite::Result<bool> {
    end_links_of(c, device)?;
    let changed = c.execute(
        "UPDATE devices SET revoked_at = ?2 WHERE device_id = ?1 AND revoked_at IS NULL",
        params![device.0, now],
    )?;
    Ok(changed > 0)
}

/// End a device's sign-in and keep the device. Whether there is one that is not revoked.
fn sign_out(c: &rusqlite::Connection, device: &DeviceId, now: i64) -> rusqlite::Result<bool> {
    end_links_of(c, device)?;
    let changed = c.execute(
        "UPDATE devices SET signed_out_at = ?2 WHERE device_id = ?1 AND revoked_at IS NULL",
        params![device.0, now],
    )?;
    Ok(changed > 0)
}

fn capabilities_text(capabilities: &Capabilities) -> rusqlite::Result<String> {
    serde_json::to_string(capabilities)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

fn insert_device(
    c: &rusqlite::Connection,
    device: &NewDevice,
    credential: &Credential,
    now: i64,
) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO devices (device_id, device_kind, person_id, device_name,
             capabilities_json, credential_hash, registered_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            device.id.0,
            kind_text(device.kind),
            device.person.as_ref().map(|person| &person.0),
            device.name,
            capabilities_text(&device.capabilities)?,
            hash_credential(credential),
            now
        ],
    )?;
    if let Some(room) = room_to_store(device.room.as_deref()) {
        super::rooms::put_device_in_room(c, &device.id.0, Some(room), now)?;
    }
    Ok(())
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
    /// Whether its sign-in was ended while the device stays in the list.
    pub signed_out: bool,
    /// What the device can do.
    pub capabilities: Capabilities,
}

const DEVICE_RECORDS: &str = "SELECT d.device_id, d.device_kind, d.person_id, d.device_name,
        r.room_name, d.registered_at, d.revoked_at IS NOT NULL, d.capabilities_json,
        d.signed_out_at IS NOT NULL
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
        signed_out: row.get(8)?,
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
        let now = self.clock.now().0;
        self.db
            .with(|c| insert_device(c, &device, &credential, now))?;
        Ok(credential)
    }

    /// Let what is being set up take the place of the device `new.id`, in one transaction,
    /// with a fresh credential: the old one stops working. `None`, and nothing changed,
    /// when that device cannot be taken.
    pub fn take_device_place(
        &self,
        new: &NewDevice,
        form: DeviceForm,
    ) -> Result<Option<Credential>, PortError> {
        let credential = new_credential();
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            if !take_place(&tx, new, form, &credential, now)? {
                return Ok(None);
            }
            tx.commit()?;
            Ok(Some(credential))
        })
    }

    /// Register the household device of an approved request, in one transaction: as a new
    /// device, or in the place of `existing`. The request remembers which device it became.
    /// Registered again, before its first hello, it is the same device with what it says
    /// now and a fresh credential. `None`, and nothing changed, when `existing` cannot be
    /// taken, or is another device than the one it became.
    pub fn register_approved_device(
        &self,
        request: &WaitingRequest,
        mut new: NewDevice,
        existing: Option<DeviceId>,
    ) -> Result<Option<(DeviceId, Credential)>, PortError> {
        if let (Some(became), Some(existing)) = (&request.registered_device, &existing)
            && became != existing
        {
            return Ok(None);
        }
        let place = request.registered_device.clone().or(existing);
        let credential = new_credential();
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            if let Some(place) = place {
                new.id = place;
                if !take_place(&tx, &new, request.form, &credential, now)? {
                    return Ok(None);
                }
                // Another request became that device and lost it just now.
                tx.execute(
                    "DELETE FROM waiting_devices
                     WHERE registered_device_id = ?1 AND device_id <> ?2",
                    params![new.id.0, request.device.0],
                )?;
            } else {
                new.id = request.device.clone();
                insert_device(&tx, &new, &credential, now)?;
                super::device_forms::put_device_form(&tx, &new.id, request.form, now)?;
            }
            tx.execute(
                "UPDATE waiting_devices SET registered_device_id = ?2 WHERE device_id = ?1",
                params![request.device.0, new.id.0],
            )?;
            tx.commit()?;
            Ok(Some((new.id, credential)))
        })
    }

    /// Undo an approved request whose device has not said hello with its credential, in one
    /// transaction: its invite gets its use back, a new device that was registered for it
    /// is revoked, and a device whose place it took stays without a sign-in.
    pub fn undo_approved_request(&self, request: &WaitingRequest) -> Result<(), PortError> {
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            return_invite_use(&tx, request.invite.as_deref())?;
            if let Some(device) = &request.registered_device {
                if request.took_a_place() {
                    sign_out(&tx, device, now)?;
                } else {
                    revoke(&tx, device, now)?;
                }
            }
            tx.execute(
                "DELETE FROM waiting_devices WHERE device_id = ?1",
                [&request.device.0],
            )?;
            tx.commit()
        })
    }

    /// Sign a person in to the admin panel of a browser, which the key it keeps tells
    /// apart. The same person in the same browser gets the same device, with a fresh
    /// credential and the name and the room it has; the earlier credential stops working.
    /// Anybody else, and a browser whose device was removed, gets a new one. Call it only
    /// once the sign-in of that person was accepted: the key proves nothing.
    pub fn register_admin_panel(
        &self,
        new: NewDevice,
        person: &PersonId,
        browser_key: &str,
    ) -> Result<(DeviceId, Credential), PortError> {
        let credential = new_credential();
        let key_hash = hash_browser_key(browser_key);
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            let known: Option<String> = tx
                .query_row(
                    "SELECT b.device_id FROM admin_panel_browsers b
                     JOIN devices d ON d.device_id = b.device_id
                     WHERE b.browser_key_hash = ?1 AND b.person_id = ?2
                       AND d.revoked_at IS NULL",
                    params![key_hash, person.0],
                    |row| row.get(0),
                )
                .optional()?;
            let device = if let Some(known) = known {
                let device = DeviceId(known);
                tx.execute(
                    "UPDATE devices SET credential_hash = ?2, signed_out_at = NULL
                     WHERE device_id = ?1",
                    params![device.0, hash_credential(&credential)],
                )?;
                forget_installation(&tx, &device)?;
                device
            } else {
                insert_device(&tx, &new, &credential, now)?;
                tx.execute(
                    "INSERT INTO admin_panel_browsers
                         (browser_key_hash, person_id, device_id, created_at)
                     VALUES (?1, ?2, ?3, ?4)
                     ON CONFLICT (browser_key_hash, person_id) DO UPDATE
                     SET device_id = excluded.device_id, created_at = excluded.created_at",
                    params![key_hash, person.0, new.id.0, now],
                )?;
                new.id
            };
            super::device_forms::put_device_form(&tx, &device, DeviceForm::AdminPanel, now)?;
            tx.commit()?;
            Ok((device, credential))
        })
    }

    /// The devices that a device being set up may take the place of, by name: the personal
    /// devices of `person`, or the household devices without one. No removed device and no
    /// admin panel. `connected` says which of them are online.
    pub fn existing_devices(
        &self,
        person: Option<&PersonId>,
        connected: &BTreeSet<DeviceId>,
    ) -> Result<Vec<ExistingDevice>, PortError> {
        let kind = match person {
            Some(_) => DeviceKind::Personal,
            None => DeviceKind::Household,
        };
        self.db.with(|c| {
            let mut statement = c.prepare(
                "SELECT d.device_id, d.device_name, r.room_name, f.device_form, d.registered_at
                 FROM devices d
                 LEFT JOIN device_forms f ON f.device_id = d.device_id
                 LEFT JOIN device_rooms dr ON dr.device_id = d.device_id
                 LEFT JOIN rooms r ON r.room_id = dr.room_id
                 WHERE d.device_kind = ?1 AND d.person_id IS ?2 AND d.revoked_at IS NULL
                   AND f.device_form IS NOT 'admin_panel'
                 ORDER BY d.device_name COLLATE NOCASE, d.registered_at, d.rowid",
            )?;
            statement
                .query_map(
                    params![kind_text(kind), person.map(|person| &person.0)],
                    |row| {
                        let device = DeviceId(row.get(0)?);
                        let form: Option<String> = row.get(3)?;
                        Ok(ExistingDevice {
                            connected: connected.contains(&device),
                            device,
                            device_name: row.get(1)?,
                            room_name: row.get(2)?,
                            form: form.as_deref().and_then(form_from_text),
                            registered_at: Timestamp(row.get(4)?),
                        })
                    },
                )?
                .collect()
        })
    }

    /// Whether this credential is the one that signs the device in now. Not when the device
    /// is revoked or signed out, when its person was removed, or when another installation
    /// took its place.
    pub fn credential_works(
        &self,
        id: &DeviceId,
        credential: &Credential,
    ) -> Result<bool, PortError> {
        Ok(self
            .device_by_credential(credential)?
            .is_some_and(|device| &device.id == id))
    }

    /// End the sign-in of a device and keep the device. Returns whether a device that is
    /// not revoked was signed out.
    pub fn sign_out_device(&self, id: &DeviceId) -> Result<bool, PortError> {
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            let signed_out = sign_out(&tx, id, now)?;
            tx.commit()?;
            Ok(signed_out)
        })
    }

    /// The device that holds this credential. `None` when it is unknown, revoked,
    /// or belongs to a person who was removed.
    pub fn device_by_credential(
        &self,
        credential: &Credential,
    ) -> Result<Option<Device>, PortError> {
        self.device_by_credential_hash(&hash_credential(credential))
    }

    /// [`Self::device_by_credential`], for who holds only the hash.
    pub fn device_by_credential_hash(&self, hash: &str) -> Result<Option<Device>, PortError> {
        self.db.with(|c| {
            c.query_row(
                &format!("{ACTIVE_DEVICES} AND d.credential_hash = ?1"),
                [hash],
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
        self.db.with(|c| {
            let tx = c.transaction()?;
            let revoked = revoke(&tx, id, now)?;
            tx.commit()?;
            Ok(revoked)
        })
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

    fn device(id: &str, person: Option<&PersonId>) -> NewDevice {
        NewDevice {
            id: DeviceId(id.to_string()),
            kind: match person {
                Some(_) => DeviceKind::Personal,
                None => DeviceKind::Household,
            },
            person: person.cloned(),
            name: id.to_string(),
            room: None,
            capabilities: Capabilities::default(),
        }
    }

    #[test]
    fn a_place_is_taken_only_by_the_same_kind_and_person_and_never_of_an_admin_panel() {
        let db = Database::open_in_memory().unwrap();
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let identity = Identity::new(db.clone(), clock);
        let first_admin = identity.create_first_admin("a@example.org").unwrap();
        let ann = first_admin.unwrap().id;
        let bob = identity
            .invite_person("b@example.org", Role::Member)
            .unwrap()
            .id;
        for (id, form) in [
            ("phone", DeviceForm::Phone),
            ("panel", DeviceForm::AdminPanel),
        ] {
            identity.register_device(device(id, Some(&ann))).unwrap();
            identity
                .set_device_form(&DeviceId(id.to_string()), form)
                .unwrap();
        }
        let phone = DeviceId("phone".to_string());
        // What the old installation had stored.
        db.with(|c| {
            c.execute(
                "INSERT INTO positions (device, log, seq) VALUES ('phone', 'household', 7)",
                [],
            )
        })
        .unwrap();

        let take = |new: NewDevice, form| identity.take_device_place(&new, form).unwrap();
        let web_app = DeviceForm::WebApp;
        assert_eq!(take(device("phone", Some(&bob)), web_app), None);
        assert_eq!(take(device("phone", None), web_app), None);
        assert_eq!(take(device("panel", Some(&ann)), web_app), None);
        assert_eq!(take(device("unknown", Some(&ann)), web_app), None);
        let as_panel = take(device("phone", Some(&ann)), DeviceForm::AdminPanel);
        assert_eq!(as_panel, None);

        assert!(identity.sign_out_device(&phone).unwrap());
        assert_eq!(identity.device_by_id(&phone).unwrap(), None);
        let existing = identity
            .existing_devices(Some(&ann), &BTreeSet::new())
            .unwrap();
        assert_eq!(existing.len(), 1);
        assert_eq!(existing[0].device, phone);

        let credential = take(device("phone", Some(&ann)), web_app).unwrap();
        assert!(identity.credential_works(&phone, &credential).unwrap());
        assert_eq!(identity.device_form(&phone).unwrap(), Some(web_app));
        let positions: i64 = db
            .with(|c| c.query_row("SELECT count(*) FROM positions", [], |row| row.get(0)))
            .unwrap();
        assert_eq!(positions, 0);

        assert!(identity.revoke_device(&phone).unwrap());
        assert_eq!(take(device("phone", Some(&ann)), web_app), None);
    }
}
