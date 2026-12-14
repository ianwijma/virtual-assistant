//! The clipboard service: the search over a person's history and the retention setting.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_protocol::clipboard::{
    ClipboardRetention, ClipboardRetentionWrite, ClipboardSearch, ClipboardSearchResult,
};
use heem_protocol::ids::PersonId;

use super::store::SqliteClipboardStore;
use crate::connection::Registry;

/// What the connection and the admin panel call. Each function takes the caller's
/// identity, so a person only ever searches their own history.
pub struct ClipboardService {
    store: Arc<SqliteClipboardStore>,
    /// The live connections, woken when history expires so the followers read it.
    connections: Option<Arc<Registry>>,
}

impl ClipboardService {
    /// A service over the store.
    pub fn new(store: Arc<SqliteClipboardStore>) -> Self {
        Self {
            store,
            connections: None,
        }
    }

    /// Wake these connections after history expires.
    pub fn with_connections(mut self, connections: Arc<Registry>) -> Self {
        self.connections = Some(connections);
        self
    }

    /// Search the history of `person`. An empty query lists the newest items.
    pub fn search(
        &self,
        person: &PersonId,
        search: ClipboardSearch,
    ) -> Result<ClipboardSearchResult, PortError> {
        Ok(ClipboardSearchResult {
            clipboard_items: self.store.search(person, &search.query, search.limit)?,
        })
    }

    /// The retention setting and how much history is kept.
    pub fn retention_read(&self) -> Result<ClipboardRetention, PortError> {
        self.store.retention()
    }

    /// Set the retention. History older than the limit is removed now.
    pub fn retention_write(
        &self,
        write: ClipboardRetentionWrite,
    ) -> Result<ClipboardRetention, PortError> {
        // Always woken: the Household log holds the new limit for the devices.
        let (retention, _deleted) = self.store.set_retention(write.history_limit)?;
        self.wake();
        Ok(retention)
    }

    /// Remove the expired history of every person and wake the followers when
    /// something was deleted. True when something was deleted.
    pub fn prune_expired(&self) -> Result<bool, PortError> {
        let deleted = self.store.prune_expired()?;
        if deleted {
            self.wake();
        }
        Ok(deleted)
    }

    fn wake(&self) {
        if let Some(connections) = &self.connections {
            connections.wake_all();
        }
    }
}
