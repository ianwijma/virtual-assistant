//! Which device a browser is, by the random key it keeps. This holds for every page that
//! signs in from a browser: the admin panel, the web app and any later one. The key signs
//! nobody in, so ask only once a sign-in or a request to join was accepted.

use heem_core::ports::PortError;
use heem_protocol::ids::{Credential, DeviceId, PersonId};
use heem_protocol::signin::DeviceForm;
use rusqlite::{Connection, OptionalExtension, params};

use super::device_forms::{form_text, put_device_form};
use super::devices::{NewDevice, insert_device, sign_in_again};
use super::secrets::{hash_browser_key, new_credential};
use super::{Identity, devices};

/// Whether a device of this form is named by a person when it is set up. They then choose
/// whether it is the same device; a form without that step is the same one by itself.
fn has_name_step(form: DeviceForm) -> bool {
    match form {
        DeviceForm::Phone | DeviceForm::Tablet | DeviceForm::Desktop | DeviceForm::WebApp => true,
        DeviceForm::AdminPanel => false,
    }
}

/// Keep that this device is the browser with this key, and no other browser. The device of
/// the same form and person that the browser was before is it no more. Without a key the
/// device is no known browser. Call it after the form of the device is written.
pub(super) fn keep_browser(
    c: &Connection,
    device: &DeviceId,
    browser_key: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM browser_devices WHERE device_id = ?1",
        [&device.0],
    )?;
    let Some(browser_key) = browser_key else {
        return Ok(());
    };
    let key_hash = hash_browser_key(browser_key);
    c.execute(
        "DELETE FROM browser_devices
         WHERE browser_key_hash = ?2 AND device_id IN (
             SELECT earlier.device_id
             FROM devices own
             JOIN device_forms own_form ON own_form.device_id = own.device_id
             JOIN devices earlier ON earlier.person_id IS own.person_id
             JOIN device_forms earlier_form ON earlier_form.device_id = earlier.device_id
                 AND earlier_form.device_form = own_form.device_form
             WHERE own.device_id = ?1)",
        params![device.0, key_hash],
    )?;
    c.execute(
        "INSERT INTO browser_devices (device_id, browser_key_hash, created_at)
         VALUES (?1, ?2, ?3)",
        params![device.0, key_hash, now],
    )?;
    Ok(())
}

/// The device of this form that the person has in the browser with this key. Not one that
/// was removed.
fn device_in_browser(
    c: &Connection,
    browser_key: &str,
    form: DeviceForm,
    person: Option<&PersonId>,
) -> rusqlite::Result<Option<DeviceId>> {
    c.query_row(
        "SELECT b.device_id FROM browser_devices b
         JOIN devices d ON d.device_id = b.device_id
         JOIN device_forms f ON f.device_id = b.device_id
         WHERE b.browser_key_hash = ?1 AND f.device_form = ?2 AND d.person_id IS ?3
           AND d.revoked_at IS NULL",
        params![
            hash_browser_key(browser_key),
            form_text(form),
            person.map(|person| &person.0)
        ],
        |row| row.get(0).map(DeviceId),
    )
    .optional()
}

impl Identity {
    /// Register a device in a browser, in one transaction, and keep which browser it is. A
    /// form that nobody names gets the device back that it was in that browser, for the
    /// same person: with a fresh credential and the name and the room it has, and the
    /// earlier credential stops working. Any other gets a new device.
    pub fn register_in_browser(
        &self,
        new: NewDevice,
        form: DeviceForm,
        browser_key: &str,
    ) -> Result<(DeviceId, Credential), PortError> {
        let credential = new_credential();
        let now = self.clock.now().0;
        self.db.with(|c| {
            let tx = c.transaction()?;
            let known = if has_name_step(form) {
                None
            } else {
                device_in_browser(&tx, browser_key, form, new.person.as_ref())?
            };
            let device = if let Some(known) = known {
                sign_in_again(&tx, &known, &credential)?;
                devices::forget_installation(&tx, &known)?;
                known
            } else {
                insert_device(&tx, &new, &credential, now)?;
                new.id
            };
            put_device_form(&tx, &device, form, now)?;
            keep_browser(&tx, &device, Some(browser_key), now)?;
            tx.commit()?;
            Ok((device, credential))
        })
    }
}
