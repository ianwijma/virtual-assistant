//! The store's connection, as a caller has it for one step of work.

use std::ops::{Deref, DerefMut};
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::Connection;

use crate::place::StorePlace;
use crate::signed_in_device::write_home_removed;

/// The locked connection. When it is let go after a change, that change starts
/// to be stored, so no function of the store has to remember it.
pub struct StoreConnection<'a> {
    connection: MutexGuard<'a, Connection>,
    place: &'a dyn StorePlace,
    /// See [`DeviceStore::mark_home_removed_device`](crate::DeviceStore::mark_home_removed_device).
    home_removed_now: &'a AtomicBool,
    changes_before: u64,
}

impl<'a> StoreConnection<'a> {
    pub(crate) fn new(
        connection: MutexGuard<'a, Connection>,
        place: &'a dyn StorePlace,
        home_removed_now: &'a AtomicBool,
    ) -> Self {
        Self {
            changes_before: connection.total_changes(),
            connection,
            place,
            home_removed_now,
        }
    }
}

impl Deref for StoreConnection<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.connection
    }
}

impl DerefMut for StoreConnection<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.connection
    }
}

impl Drop for StoreConnection<'_> {
    fn drop(&mut self) {
        if self.connection.total_changes() != self.changes_before {
            // A mark that a full browser refused goes along with the next write.
            if self.home_removed_now.load(Ordering::SeqCst)
                && let Err(error) = write_home_removed(&self.connection)
            {
                eprintln!("heem: could not note that home removed this device: {error}");
            }
            self.place.database_changed();
        }
    }
}
