//! When a web app hears the wake word (`web_app_listening_setting`).

use heem_core::ports::PortError;
use heem_protocol::ids::Timestamp;
use rusqlite::{OptionalExtension, params};

use super::signed_in_device::HOME_REMOVED_DEVICE;
use super::{DeviceStore, port_error};

impl DeviceStore {
    /// Whether this web app hears the wake word while its page is in view. Until
    /// somebody chose, a household one does (decision 2749) and a personal one does
    /// not. None does once home has removed the device.
    pub fn web_app_listens_in_view(&self) -> Result<bool, PortError> {
        let chosen = self
            .lock()?
            .query_row(
                &format!(
                    "SELECT while_page_in_view FROM web_app_listening_setting \
                     WHERE id = 1 AND NOT {HOME_REMOVED_DEVICE}"
                ),
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        match chosen {
            Some(listens) => Ok(listens),
            None => self.signed_in_household(),
        }
    }

    /// Keep whether it does.
    pub fn keep_web_app_listens_in_view(
        &self,
        listens: bool,
        changed_at: Timestamp,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT INTO web_app_listening_setting (id, while_page_in_view, changed_at) \
                 VALUES (1, ?1, ?2) \
                 ON CONFLICT (id) DO UPDATE SET \
                 while_page_in_view = excluded.while_page_in_view, \
                 changed_at = excluded.changed_at",
                params![listens, changed_at.0],
            )
            .map(|_| ())
            .map_err(port_error)
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use heem_core::ports::storage::SignInStore;
    use heem_protocol::ids::PersonId;

    use super::*;

    #[test]
    fn until_somebody_chose_only_a_household_web_app_listens() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let sam = PersonId("sam".to_owned());
        store.keep_signed_in_person(Some(&sam)).unwrap();
        assert!(!store.web_app_listens_in_view().unwrap());
        store.keep_signed_in_person(None).unwrap();
        assert!(store.web_app_listens_in_view().unwrap());

        store.mark_home_removed_device().unwrap();
        assert!(!store.web_app_listens_in_view().unwrap());
        store.keep_signed_in_person(None).unwrap();
        store
            .keep_web_app_listens_in_view(false, Timestamp(1))
            .unwrap();
        assert!(!store.web_app_listens_in_view().unwrap());
    }

    #[test]
    fn a_web_app_listens_only_for_who_switched_it_on() {
        let dir = tempfile::tempdir().unwrap();
        let open = || DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        assert!(!open().web_app_listens_in_view().unwrap());
        for listens in [true, false, true] {
            open()
                .keep_web_app_listens_in_view(listens, Timestamp(1))
                .unwrap();
            assert_eq!(open().web_app_listens_in_view().unwrap(), listens);
        }

        let store = open();
        store.keep_signed_in_person(None).unwrap();
        store.mark_home_removed_device().unwrap();
        assert!(!store.web_app_listens_in_view().unwrap());
        store.keep_signed_in_person(None).unwrap();
        assert!(store.web_app_listens_in_view().unwrap());

        block_on(SignInStore::forget(&store)).unwrap();
        assert!(!store.web_app_listens_in_view().unwrap());
    }
}
