//! The form of each device (phone, tablet, desktop, web app or admin panel), as it said at
//! sign-in.

use heem_core::ports::PortError;
use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::signin::DeviceForm;
use rusqlite::{OptionalExtension, params};

use super::Identity;
use crate::db::Database;

/// The text a form is stored as.
pub(crate) fn form_text(form: DeviceForm) -> &'static str {
    match form {
        DeviceForm::Phone => "phone",
        DeviceForm::Tablet => "tablet",
        DeviceForm::Desktop => "desktop",
        DeviceForm::WebApp => "web_app",
        DeviceForm::AdminPanel => "admin_panel",
    }
}

/// The form a stored text stands for. `None` when it is not a form.
pub(crate) fn form_from_text(text: &str) -> Option<DeviceForm> {
    [
        DeviceForm::Phone,
        DeviceForm::Tablet,
        DeviceForm::Desktop,
        DeviceForm::WebApp,
        DeviceForm::AdminPanel,
    ]
    .into_iter()
    .find(|form| text == form_text(*form))
}

impl Identity {
    /// Keep the form a device said it has, replacing an earlier one.
    pub fn set_device_form(&self, device: &DeviceId, form: DeviceForm) -> Result<(), PortError> {
        let now = self.clock.now().0;
        self.db.with(|c| put_device_form(c, device, form, now))
    }

    /// The form a device said it has. None when it never said.
    pub fn device_form(&self, device: &DeviceId) -> Result<Option<DeviceForm>, PortError> {
        form_of_device(&self.db, device)
    }
}

/// Write the form of a device on a connection, also inside a transaction.
pub(super) fn put_device_form(
    c: &rusqlite::Connection,
    device: &DeviceId,
    form: DeviceForm,
    now: i64,
) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO device_forms (device_id, device_form, stated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT (device_id) DO UPDATE
         SET device_form = excluded.device_form, stated_at = excluded.stated_at",
        params![device.0, form_text(form), now],
    )?;
    Ok(())
}

/// The form a device said it has. None when it never said.
pub(crate) fn form_of_device(
    database: &Database,
    device: &DeviceId,
) -> Result<Option<DeviceForm>, PortError> {
    let text: Option<String> = database.with(|c| {
        c.query_row(
            "SELECT device_form FROM device_forms WHERE device_id = ?1",
            [&device.0],
            |row| row.get(0),
        )
        .optional()
    })?;
    Ok(text.as_deref().and_then(form_from_text))
}

/// The phone of a person, read on a connection: their personal device that is signed in and
/// has the form `phone`, when the person is not removed. With several, the one registered last.
/// The notification directory uses it.
pub fn phone_in(c: &rusqlite::Connection, person: &PersonId) -> rusqlite::Result<Option<DeviceId>> {
    c.query_row(
        "SELECT d.device_id FROM devices d
         JOIN device_forms f ON f.device_id = d.device_id
         JOIN people p ON p.person_id = d.person_id
         WHERE d.person_id = ?1 AND d.device_kind = 'personal'
           AND p.removed_at IS NULL
           AND d.revoked_at IS NULL AND d.signed_out_at IS NULL AND f.device_form = 'phone'
         ORDER BY d.registered_at DESC, d.rowid DESC LIMIT 1",
        [&person.0],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .map(|id| id.map(DeviceId))
}

/// The desktops of a person, read on a connection, as [`devices_of_form`] finds them.
/// The notification directory uses it.
pub fn desktops_in(c: &rusqlite::Connection, person: &PersonId) -> rusqlite::Result<Vec<DeviceId>> {
    devices_of_form(c, person, DeviceForm::Desktop)
}

/// The personal web apps of a person, read on a connection, as [`devices_of_form`] finds
/// them. The notification directory uses it.
pub fn web_apps_in(c: &rusqlite::Connection, person: &PersonId) -> rusqlite::Result<Vec<DeviceId>> {
    devices_of_form(c, person, DeviceForm::WebApp)
}

/// The personal devices of a person that are signed in and have this form, when the
/// person is not removed.
fn devices_of_form(
    c: &rusqlite::Connection,
    person: &PersonId,
    form: DeviceForm,
) -> rusqlite::Result<Vec<DeviceId>> {
    let mut statement = c.prepare(
        "SELECT d.device_id FROM devices d
         JOIN device_forms f ON f.device_id = d.device_id
         JOIN people p ON p.person_id = d.person_id
         WHERE d.person_id = ?1 AND d.device_kind = 'personal'
           AND p.removed_at IS NULL
           AND d.revoked_at IS NULL AND d.signed_out_at IS NULL AND f.device_form = ?2
         ORDER BY d.registered_at, d.rowid",
    )?;
    let found = statement.query_map(params![person.0, form_text(form)], |row| {
        row.get(0).map(DeviceId)
    })?;
    found.collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;
    use heem_protocol::people::Role;
    use heem_protocol::session::Capabilities;
    use heem_protocol::signin::DeviceKind;

    use super::*;
    use crate::db::Database;
    use crate::identity::NewDevice;

    fn phone_of(identity: &Identity, person: &PersonId) -> Option<DeviceId> {
        identity.db.with(|c| phone_in(c, person)).unwrap()
    }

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
        assert_eq!(phone_of(&identity, &person), None);

        // Set, then overwritten: a phone that then says tablet is no phone.
        identity
            .set_device_form(&desktop, DeviceForm::Phone)
            .unwrap();
        assert_eq!(phone_of(&identity, &person), Some(desktop.clone()));
        identity
            .set_device_form(&desktop, DeviceForm::Tablet)
            .unwrap();
        assert_eq!(phone_of(&identity, &person), None);

        // The phone is found; a later phone wins; a revoked one is ignored.
        clock.advance(10);
        let old_phone = add(&identity, "old-phone", &person);
        identity
            .set_device_form(&old_phone, DeviceForm::Phone)
            .unwrap();
        assert_eq!(phone_of(&identity, &person), Some(old_phone.clone()));
        clock.advance(10);
        let new_phone = add(&identity, "new-phone", &person);
        identity
            .set_device_form(&new_phone, DeviceForm::Phone)
            .unwrap();
        assert_eq!(phone_of(&identity, &person), Some(new_phone.clone()));
        assert!(identity.revoke_device(&new_phone).unwrap());
        assert_eq!(phone_of(&identity, &person), Some(old_phone));
    }

    #[test]
    fn a_web_app_and_an_admin_panel_are_no_phone_and_no_desktop() {
        let db = Database::open_in_memory().unwrap();
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let identity = Identity::new(db, clock);
        let person = identity
            .create_first_admin("a@example.org")
            .unwrap()
            .unwrap()
            .id;
        for (id, form) in [
            ("web-app", DeviceForm::WebApp),
            ("admin-panel", DeviceForm::AdminPanel),
        ] {
            let device = add(&identity, id, &person);
            identity.set_device_form(&device, form).unwrap();
            assert_eq!(identity.device_form(&device).unwrap(), Some(form));
        }
        assert_eq!(phone_of(&identity, &person), None);
        let desktops = identity.db.with(|c| desktops_in(c, &person)).unwrap();
        assert!(desktops.is_empty());
        // The web app is found as one, the admin panel is not, and a revoked one is gone.
        let web_app = DeviceId("web-app".to_string());
        let web_apps = || identity.db.with(|c| web_apps_in(c, &person)).unwrap();
        assert_eq!(web_apps().as_slice(), std::slice::from_ref(&web_app));
        assert!(identity.revoke_device(&web_app).unwrap());
        assert!(web_apps().is_empty());
    }

    #[test]
    fn the_phone_of_a_removed_person_is_not_found() {
        let db = Database::open_in_memory().unwrap();
        let clock = Arc::new(FakeClock::new(Timestamp(1_000)));
        let identity = Identity::new(db, clock);
        identity.create_first_admin("a@example.org").unwrap();
        let member = identity
            .invite_person("b@example.org", Role::Member)
            .unwrap()
            .id;
        let phone = add(&identity, "phone", &member);
        identity.set_device_form(&phone, DeviceForm::Phone).unwrap();
        assert_eq!(phone_of(&identity, &member), Some(phone.clone()));

        identity.remove_person(&member).unwrap();
        assert_eq!(phone_of(&identity, &member), None);
        identity.restore_person(&member).unwrap();
        assert_eq!(phone_of(&identity, &member), Some(phone));
    }
}
