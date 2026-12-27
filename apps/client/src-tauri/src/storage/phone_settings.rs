//! What a phone keeps of its own settings: when it hears the wake word
//! (`phone_listening_setting`), how it rings (`phone_alarm_setting`), whether
//! its owner's voice is recorded (`own_voice_recorded`), and whether the server
//! refused its sign-in (`sign_in_refusals`).

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use super::signed_in_device::HOME_REMOVED_DEVICE;
use super::{DeviceStore, port_error};

/// When a personal phone or tablet hears the wake word (decision 2351).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhoneListeningSetting {
    /// While the app is on the screen.
    pub while_app_open: bool,
    /// While the app is not on the screen, or swiped away.
    pub while_app_closed: bool,
    /// While the device is locked.
    pub while_locked: bool,
}

impl Default for PhoneListeningSetting {
    fn default() -> Self {
        Self {
            while_app_open: true,
            while_app_closed: false,
            while_locked: false,
        }
    }
}

impl DeviceStore {
    /// When this phone hears the wake word, as the person chose. Once home has
    /// removed the phone, as a new one does.
    pub fn phone_listening(&self) -> Result<PhoneListeningSetting, PortError> {
        let kept = self
            .lock()?
            .query_row(
                &format!(
                    "SELECT while_app_open, while_app_closed, while_locked \
                     FROM phone_listening_setting WHERE id = 1 AND NOT {HOME_REMOVED_DEVICE}"
                ),
                [],
                |row| {
                    Ok(PhoneListeningSetting {
                        while_app_open: row.get(0)?,
                        while_app_closed: row.get(1)?,
                        while_locked: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(port_error)?;
        Ok(kept.unwrap_or_default())
    }

    /// Keep when this phone hears the wake word.
    pub fn keep_phone_listening(
        &self,
        setting: &PhoneListeningSetting,
        changed_at: Timestamp,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT INTO phone_listening_setting \
                 (id, while_app_open, while_app_closed, while_locked, changed_at) \
                 VALUES (1, ?1, ?2, ?3, ?4) \
                 ON CONFLICT (id) DO UPDATE SET \
                 while_app_open = excluded.while_app_open, \
                 while_app_closed = excluded.while_app_closed, \
                 while_locked = excluded.while_locked, \
                 changed_at = excluded.changed_at",
                params![
                    setting.while_app_open,
                    setting.while_app_closed,
                    setting.while_locked,
                    changed_at.0
                ],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// Whether an alarm or a timer also rings while Do Not Disturb blocks
    /// alarms.
    pub fn rings_through_do_not_disturb(&self) -> Result<bool, PortError> {
        let kept = self
            .lock()?
            .query_row(
                "SELECT rings_through_do_not_disturb FROM phone_alarm_setting WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        Ok(kept.unwrap_or(false))
    }

    /// Keep whether it rings through Do Not Disturb.
    pub fn keep_rings_through_do_not_disturb(
        &self,
        rings: bool,
        changed_at: Timestamp,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT INTO phone_alarm_setting \
                 (id, rings_through_do_not_disturb, changed_at) VALUES (1, ?1, ?2) \
                 ON CONFLICT (id) DO UPDATE SET \
                 rings_through_do_not_disturb = excluded.rings_through_do_not_disturb, \
                 changed_at = excluded.changed_at",
                params![rings, changed_at.0],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// Whether the voice of the person signed in here is recorded, as the
    /// server last said. Not known counts as not recorded, and so does a phone
    /// that home removed.
    pub fn own_voice_recorded(&self) -> Result<bool, PortError> {
        let kept = self
            .lock()?
            .query_row(
                &format!(
                    "SELECT voice_recorded FROM own_voice_recorded \
                     WHERE id = 1 AND NOT {HOME_REMOVED_DEVICE}"
                ),
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        Ok(kept.unwrap_or(false))
    }

    /// Keep what the server said about the person's voice.
    pub fn keep_own_voice_recorded(
        &self,
        recorded: bool,
        told_at: Timestamp,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT INTO own_voice_recorded (id, voice_recorded, told_at) VALUES (1, ?1, ?2) \
                 ON CONFLICT (id) DO UPDATE SET \
                 voice_recorded = excluded.voice_recorded, told_at = excluded.told_at",
                params![recorded, told_at.0],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// Whether the server refused the sign-in this phone keeps.
    pub fn sign_in_refused(&self) -> Result<bool, PortError> {
        self.lock()?
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM sign_in_refusals)",
                [],
                |row| row.get(0),
            )
            .map_err(port_error)
    }

    /// Keep that the server refused the sign-in, or that it signed the phone in.
    pub fn keep_sign_in_refused(
        &self,
        refused: bool,
        refused_at: Timestamp,
    ) -> Result<(), PortError> {
        let store = self.lock()?;
        let kept = if refused {
            store.execute(
                "INSERT OR REPLACE INTO sign_in_refusals (id, refused_at) VALUES (1, ?1)",
                [refused_at.0],
            )
        } else {
            store.execute("DELETE FROM sign_in_refusals", [])
        };
        kept.map(|_| ()).map_err(port_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn do_not_disturb_is_followed_until_the_person_says_otherwise() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        assert!(!store.rings_through_do_not_disturb().unwrap());
        for rings in [true, false] {
            store
                .keep_rings_through_do_not_disturb(rings, Timestamp(1))
                .unwrap();
            assert_eq!(store.rings_through_do_not_disturb().unwrap(), rings);
        }
    }

    #[test]
    fn a_removed_phone_listens_as_a_new_one_until_it_is_paired_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let chosen = PhoneListeningSetting {
            while_app_open: false,
            while_app_closed: true,
            while_locked: true,
        };
        store.keep_phone_listening(&chosen, Timestamp(1)).unwrap();
        store.keep_own_voice_recorded(true, Timestamp(1)).unwrap();
        store.keep_signed_in_person(None).unwrap();
        let listens = || {
            (
                store.phone_listening().unwrap(),
                store.own_voice_recorded().unwrap(),
            )
        };
        assert_eq!(listens(), (chosen, true));
        store.mark_home_removed_device().unwrap();
        assert_eq!(listens(), (PhoneListeningSetting::default(), false));
        store.keep_signed_in_person(None).unwrap();
        assert_eq!(listens(), (chosen, true));
    }

    #[test]
    fn a_refused_sign_in_stays_refused_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let open = || DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        assert!(!open().sign_in_refused().unwrap());
        for refused in [true, true, false] {
            open().keep_sign_in_refused(refused, Timestamp(1)).unwrap();
            assert_eq!(open().sign_in_refused().unwrap(), refused);
        }
    }
}
