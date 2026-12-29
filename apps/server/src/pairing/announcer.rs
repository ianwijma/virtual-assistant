//! The mDNS announcement, kept in step with the household's name.

use std::sync::{Arc, Mutex};

use crate::identity::Identity;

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
        self.replace(&mut current, household_name);
    }

    fn replace(&self, current: &mut Option<MdnsAnnouncement>, household_name: &str) {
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

    /// Announce under the household's current name, without blocking the
    /// caller's task. The name is read while the announcements are held, so
    /// the last one applied always carries the newest name.
    pub async fn rename(&self, identity: Identity) {
        let announcer = self.clone();
        let _ = tokio::task::spawn_blocking(move || {
            let mut current = announcer.current.lock().unwrap();
            match identity.household_name() {
                Ok(name) => announcer.replace(&mut current, &name),
                Err(error) => tracing::warn!("could not read the household name: {error}"),
            }
        })
        .await;
    }

    /// Whether the server is announced now. An announcement that is being
    /// replaced at this moment counts: this never waits for it.
    pub fn is_announcing(&self) -> bool {
        self.current
            .try_lock()
            .map_or(true, |current| current.is_some())
    }

    /// Withdraw the announcement.
    pub fn stop(&self) {
        if let Some(announcement) = self.current.lock().unwrap().take() {
            announcement.stop();
        }
    }
}
