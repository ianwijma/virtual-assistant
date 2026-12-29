//! The store's connection, as a caller has it for one step of work.

use std::ops::{Deref, DerefMut};
use std::sync::MutexGuard;

use rusqlite::Connection;

use crate::place::StorePlace;

/// The locked connection. When it is let go after a change, that change starts
/// to be stored, so no function of the store has to remember it.
pub struct StoreConnection<'a> {
    connection: MutexGuard<'a, Connection>,
    place: &'a dyn StorePlace,
    changes_before: u64,
}

impl<'a> StoreConnection<'a> {
    pub(crate) fn new(connection: MutexGuard<'a, Connection>, place: &'a dyn StorePlace) -> Self {
        Self {
            changes_before: connection.total_changes(),
            connection,
            place,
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
            self.place.database_changed();
        }
    }
}
