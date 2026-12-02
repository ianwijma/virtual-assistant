//! The mDNS announcement, kept in step with the household's name.

use std::sync::{Arc, Mutex};

use super::announce::{MdnsAnnouncement, announce};

/// Owns the running announcement. Clones share it.
#[derive(Clone)]
pub struct Announcer {
    https_port: u16,
    server_key_fingerprint: Arc<str>,
    current: Arc<Mutex<Option<MdnsAnnouncement>>>,
}

impl Announcer {
    /// An announcer that has announced nothing yet.
    pub fn new(https_port: u16, server_key_fingerprint: &str) -> Self {
        Self {
            https_port,
            server_key_fingerprint: server_key_fingerprint.into(),
            current: Arc::new(Mutex::new(None)),
        }
    }

    /// Announce the server under a household name, in place of an earlier announcement.
    pub fn announce(&self, household_name: &str) {
        let mut current = self.current.lock().unwrap();
        if let Some(old) = current.take() {
            old.stop();
        }
        match announce(
            household_name,
            self.https_port,
            &self.server_key_fingerprint,
        ) {
            Ok(announcement) => *current = Some(announcement),
            Err(error) => tracing::warn!("could not announce the server on the network: {error}"),
        }
    }

    /// Announce under a new name without blocking the caller's task.
    pub async fn rename(&self, household_name: String) {
        let announcer = self.clone();
        let _ = tokio::task::spawn_blocking(move || announcer.announce(&household_name)).await;
    }

    /// Withdraw the announcement.
    pub fn stop(&self) {
        if let Some(announcement) = self.current.lock().unwrap().take() {
            announcement.stop();
        }
    }
}
