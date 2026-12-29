//! The device's own id, kept so it survives a restart.

use std::sync::atomic::Ordering;
use std::time::Duration;

use futures_timer::Delay;
use heem_core::ports::PortError;
use heem_protocol::device_copy::DeviceCopySaveFailure;
use heem_protocol::ids::{DeviceId, PersonId};
use rusqlite::{Connection, OptionalExtension, params};

use super::place::FETCHED_FILES;
use super::{DeviceStore, StoreError, port_error};

/// How long a browser gets to free the room of files that were removed.
const NEW_ROOM_WAIT: Duration = if cfg!(any(test, feature = "test-support")) {
    Duration::from_millis(10)
} else {
    Duration::from_secs(3)
};

/// The id of the person the device is signed in as, empty for a household
/// device. None when nothing is kept, or home has removed the device.
pub(super) fn kept_person_id_in(connection: &Connection) -> Result<Option<String>, PortError> {
    connection
        .query_row(
            "SELECT person_id FROM signed_in_person WHERE id = 1 AND home_removed_device = 0",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(port_error)
}

/// The condition for a device that keeps a sign-in which counts no more: home
/// removed it, and nobody has paired it since. A kept sign-in without a person
/// counts as one too: whose it is nobody knows, as on a device that was removed
/// before the mark was there, until home names the device again.
pub(super) const HOME_REMOVED_DEVICE: &str = "(EXISTS (SELECT 1 FROM signed_in_person WHERE home_removed_device = 1) \
      OR (EXISTS (SELECT 1 FROM kept_sign_in) \
          AND NOT EXISTS (SELECT 1 FROM signed_in_person)))";

/// Whether [`HOME_REMOVED_DEVICE`] holds.
pub(super) fn home_removed_device_in(connection: &Connection) -> Result<bool, PortError> {
    connection
        .query_row(&format!("SELECT {HOME_REMOVED_DEVICE}"), [], |row| {
            row.get(0)
        })
        .map_err(port_error)
}

/// Mark the kept person as of a device that home removed. False when there is
/// none, or it is marked already.
pub(super) fn write_home_removed(connection: &Connection) -> rusqlite::Result<bool> {
    let changed = connection.execute(
        "UPDATE signed_in_person SET home_removed_device = 1 WHERE home_removed_device = 0",
        [],
    )?;
    Ok(changed > 0)
}

/// Write the device's id, on the caller's connection or transaction.
pub(super) fn write_signed_in_device(
    connection: &Connection,
    device: &DeviceId,
    signed_in_at_ms: i64,
) -> Result<(), PortError> {
    connection
        .execute(
            "INSERT OR REPLACE INTO signed_in_device (id, device_id, signed_in_at) \
             VALUES (1, ?1, MAX(?2, \
                COALESCE((SELECT signed_in_at + 1 FROM signed_in_device WHERE id = 1), ?2)))",
            params![device.0, signed_in_at_ms],
        )
        .map(|_| ())
        .map_err(port_error)
}

/// Write the person home signed the device in as, on the caller's connection
/// or transaction.
pub(super) fn write_signed_in_person(
    connection: &Connection,
    person: Option<&PersonId>,
) -> Result<(), PortError> {
    connection
        .execute(
            "INSERT OR REPLACE INTO signed_in_person (id, person_id, home_removed_device) \
             VALUES (1, ?1, 0)",
            params![person.map_or("", |person| person.0.as_str())],
        )
        .map(|_| ())
        .map_err(port_error)
}

/// One sign-in of this device: its id and the moment the id was kept. A reset
/// followed by a new sign-in with the same id is a new generation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignedInGeneration {
    pub device: DeviceId,
    pub signed_in_at_ms: i64,
}

/// Whether a sign-in is kept and is still `generation`, on the caller's
/// connection or transaction.
pub(super) fn holds_sign_in(
    connection: &Connection,
    generation: Option<&SignedInGeneration>,
) -> Result<bool, PortError> {
    let signed_in: bool = connection
        .query_row("SELECT EXISTS (SELECT 1 FROM kept_sign_in)", [], |row| {
            row.get(0)
        })
        .map_err(port_error)?;
    let now_kept: Option<(String, i64)> = connection
        .query_row(
            "SELECT device_id, signed_in_at FROM signed_in_device WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(port_error)?;
    let same = now_kept.as_ref().map(|(device, at)| (device.as_str(), *at))
        == generation.map(|kept| (kept.device.0.as_str(), kept.signed_in_at_ms));
    Ok(signed_in && same)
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
        write_signed_in_device(&*self.lock()?, device, signed_in_at_ms)
    }

    /// Keep who the server said this device is signed in as: the person, or
    /// none for a household device. None is kept as an empty id, so that a
    /// device with nothing kept is never taken for a household device.
    pub fn keep_signed_in_person(&self, person: Option<&PersonId>) -> Result<(), PortError> {
        self.home_removed_now.store(false, Ordering::SeqCst);
        write_signed_in_person(&*self.lock()?, person)
    }

    /// Home answered without knowing this device: until somebody pairs it, it
    /// behaves as not signed in, and what it holds is hidden. The person stays,
    /// to compare with who pairs the device next. True when it was not so yet.
    ///
    /// It holds for this run at once. For the next one it has to be stored: see
    /// [`Self::store_home_removal`]. A mark that is undone goes along with every
    /// later write.
    pub fn mark_home_removed_device(&self) -> Result<bool, PortError> {
        let marked = write_home_removed(&*self.lock()?);
        // Nobody was signed in, or it is marked already.
        if !matches!(marked, Ok(false)) {
            self.home_removed_now.store(true, Ordering::SeqCst);
        }
        marked.map_err(port_error)
    }

    /// Wait until the mark is stored. When the browser has no room for it, the
    /// files that home can send again go first. Nothing that waits to be sent is
    /// touched. False when somebody paired the device meanwhile.
    ///
    /// After an error the mark holds for this run only, until a later write is
    /// stored.
    pub async fn store_home_removal(&self) -> Result<bool, StoreError> {
        match self.place.saved().await {
            Err(error) if error.reason == DeviceCopySaveFailure::Full => {}
            Err(error) => return Err(error),
            Ok(()) => return Ok(self.home_removed_now.load(Ordering::SeqCst)),
        }
        self.place.make_room().await?;
        match self.store_removal_in_new_room().await {
            Err(error) if error.reason == DeviceCopySaveFailure::Full => {}
            done => return done,
        }
        // The browser may free the room of the removed files a little later.
        Delay::new(NEW_ROOM_WAIT).await;
        self.store_removal_in_new_room().await
    }

    /// Store the mark, and that the files that made room for it are gone. All of
    /// it is written again: a browser that refused it undid it.
    async fn store_removal_in_new_room(&self) -> Result<bool, StoreError> {
        let still_removed = self.home_removed_now.load(Ordering::SeqCst);
        {
            let mut connection = self.lock()?;
            let transaction = connection.transaction()?;
            for (_, table, _) in FETCHED_FILES {
                transaction.execute(&format!("DELETE FROM {table}"), [])?;
            }
            if still_removed {
                write_home_removed(&transaction)?;
            }
            transaction.commit()?;
        }
        self.place.saved().await?;
        Ok(still_removed)
    }

    /// Whether home removed this device and nobody has paired it since, or it
    /// is not known whose kept sign-in this is.
    pub fn home_removed_device(&self) -> Result<bool, PortError> {
        let connection = self.lock()?;
        Ok(self.home_removed_now.load(Ordering::SeqCst) || home_removed_device_in(&connection)?)
    }

    /// The person home told before the sign-in is kept: written together with
    /// it, so that it is never there without its person.
    pub fn keep_person_with_sign_in(&self, person: Option<&PersonId>) {
        self.home_removed_now.store(false, Ordering::SeqCst);
        *self.waiting_person() = Some(person.cloned());
    }

    /// The device home granted, before its sign-in is kept: written together
    /// with it too.
    pub fn keep_device_with_sign_in(&self, device: &DeviceId) {
        *self.waiting_device() = Some(device.clone());
    }

    /// Whether something fetched for the person may still leave the store, such
    /// as to the clipboard: an error when the sign-in was forgotten or switched
    /// since `reset_generation` was read, or home removed the device.
    pub fn may_still_hand_out(&self, reset_generation: u64) -> Result<(), PortError> {
        if self.reset_generation() != reset_generation || self.home_removed_device()? {
            return Err(PortError::other("the sign-in changed"));
        }
        Ok(())
    }

    /// Whose data this device holds, also after home removed the device: the
    /// person's id, empty for a household device. None when it is not known.
    pub fn last_person_id(&self) -> Result<Option<String>, PortError> {
        self.lock()?
            .query_row(
                "SELECT person_id FROM signed_in_person WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)
    }

    /// Whether what the store holds may stay for whom a sign-in grant names, none
    /// for a household device: nobody was signed in, or it is the same person,
    /// or a household device again. Otherwise all of it is cleared first.
    pub fn may_stay_for(&self, person: Option<&PersonId>) -> Result<bool, PortError> {
        if self.last_kept_sign_in()?.is_none() {
            return Ok(true);
        }
        let person = person.map_or("", |person| person.0.as_str());
        Ok(self.last_person_id()?.is_some_and(|last| last == person))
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
        let connection = self.lock()?;
        if self.home_removed_now.load(Ordering::SeqCst) {
            return Ok(None);
        }
        kept_person_id_in(&connection)
    }

    /// The kept id with its sign-in time, when this device has signed in. None
    /// once home has removed the device.
    pub fn signed_in_generation(&self) -> Result<Option<SignedInGeneration>, PortError> {
        if self.home_removed_device()? {
            return Ok(None);
        }
        self.last_signed_in_generation()
    }

    /// The kept id with its sign-in time, also after home removed the device.
    pub fn last_signed_in_generation(&self) -> Result<Option<SignedInGeneration>, PortError> {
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
