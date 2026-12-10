//! The form of each device (phone, tablet or desktop), as the app said at sign-in.

use heem_core::ports::PortError;
use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::signin::DeviceForm;
use rusqlite::{OptionalExtension, params};

use super::Identity;

fn form_text(form: DeviceForm) -> &'static str {
    match form {
        DeviceForm::Phone => "phone",
        DeviceForm::Tablet => "tablet",
        DeviceForm::Desktop => "desktop",
    }
}

fn form_from_text(text: &str) -> DeviceForm {
    match text {
        "phone" => DeviceForm::Phone,
        "tablet" => DeviceForm::Tablet,
        _ => DeviceForm::Desktop,
    }
}

impl Identity {
    /// Keep the form a device said it has, replacing an earlier one.
    pub fn set_device_form(&self, device: &DeviceId, form: DeviceForm) -> Result<(), PortError> {
        let now = self.clock.now().0;
        self.db.with(|c| {
            c.execute(
                "INSERT INTO device_forms (device_id, device_form, stated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (device_id) DO UPDATE
                 SET device_form = excluded.device_form, stated_at = excluded.stated_at",
                params![device.0, form_text(form), now],
            )?;
            Ok(())
        })
    }

    /// The form a device said it has. `None` when it never said.
    pub fn device_form(&self, device: &DeviceId) -> Result<Option<DeviceForm>, PortError> {
        self.db.with(|c| {
            c.query_row(
                "SELECT device_form FROM device_forms WHERE device_id = ?1",
                [&device.0],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map(|text| text.map(|t| form_from_text(&t)))
        })
    }

    /// The phone of a person: their personal device that is not revoked and has the form
    /// `phone`. With several, the one registered last.
    pub fn phone_of(&self, person: &PersonId) -> Result<Option<DeviceId>, PortError> {
        self.db.with(|c| phone_in(c, person))
    }
}

/// The phone of a person, read on a connection. `Identity::phone_of` and the notification
/// directory share it.
pub fn phone_in(c: &rusqlite::Connection, person: &PersonId) -> rusqlite::Result<Option<DeviceId>> {
    c.query_row(
        "SELECT d.device_id FROM devices d
         JOIN device_forms f ON f.device_id = d.device_id
         WHERE d.person_id = ?1 AND d.device_kind = 'personal'
           AND d.revoked_at IS NULL AND f.device_form = 'phone'
         ORDER BY d.registered_at DESC, d.rowid DESC LIMIT 1",
        [&person.0],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map(|id| id.map(DeviceId))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;
    use heem_protocol::session::Capabilities;
    use heem_protocol::signin::DeviceKind;

    use super::*;
    use crate::db::Database;
    use crate::identity::NewDevice;

    fn add(identity: &Identity, id: &str, person: &PersonId) -> DeviceId {
        let id = DeviceId(id.to_string());
        identity
            .register_device(NewDevice {
                id: id.clone(),
                kind: DeviceKind::Personal,
                person: Some(person.clone()),
                name: id.0.clone(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap();
        id
    }

    #[test]
    fn the_phone_of_a_person_comes_from_the_kept_forms() {
        let db = Database::open_in_memory().unwrap();
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let identity = Identity::new(db, clock.clone());
        let person = identity
            .create_first_admin("a@example.org")
            .unwrap()
            .unwrap()
            .id;

        let desktop = add(&identity, "desktop", &person);
        assert_eq!(identity.device_form(&desktop).unwrap(), None);
        assert_eq!(identity.phone_of(&person).unwrap(), None);

        // Set, then overwritten.
        identity
            .set_device_form(&desktop, DeviceForm::Desktop)
            .unwrap();
        identity
            .set_device_form(&desktop, DeviceForm::Tablet)
            .unwrap();
        assert_eq!(
            identity.device_form(&desktop).unwrap(),
            Some(DeviceForm::Tablet)
        );
        assert_eq!(identity.phone_of(&person).unwrap(), None);

        // The phone is found; a later phone wins; a revoked one is ignored.
        clock.advance(10);
        let old_phone = add(&identity, "old-phone", &person);
        identity
            .set_device_form(&old_phone, DeviceForm::Phone)
            .unwrap();
        assert_eq!(identity.phone_of(&person).unwrap(), Some(old_phone.clone()));
        clock.advance(10);
        let new_phone = add(&identity, "new-phone", &person);
        identity
            .set_device_form(&new_phone, DeviceForm::Phone)
            .unwrap();
        assert_eq!(identity.phone_of(&person).unwrap(), Some(new_phone.clone()));
        assert!(identity.revoke_device(&new_phone).unwrap());
        assert_eq!(identity.phone_of(&person).unwrap(), Some(old_phone));
    }
}
