//! What the update service remembers: the version the admin chose to skip,
//! and which version each update notice offers.
//!
//! Held in memory for now. A later change stores it in tables of its own, and
//! then a skipped version and a notice's version survive a restart.

use std::collections::HashMap;
use std::sync::Mutex;

use heem_protocol::notifications::NotificationId;

/// The update service's memory.
pub trait UpdateStateStore: Send + Sync {
    /// The version the admins chose to skip, if any.
    fn ignored_version(&self) -> Option<String>;
    /// Skip a version: it is not announced again.
    fn set_ignored_version(&self, version: &str);
    /// The version an update notice offers. `None` for any other notification.
    fn notice_version(&self, notification_id: &NotificationId) -> Option<String>;
    /// Record that a notification is the notice of a version.
    fn link_notice(&self, notification_id: &NotificationId, version: &str);
}

/// The store that keeps everything in memory.
#[derive(Default)]
pub struct MemoryUpdateStateStore {
    ignored_version: Mutex<Option<String>>,
    notice_versions: Mutex<HashMap<NotificationId, String>>,
}

impl MemoryUpdateStateStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl UpdateStateStore for MemoryUpdateStateStore {
    fn ignored_version(&self) -> Option<String> {
        self.ignored_version.lock().unwrap().clone()
    }

    fn set_ignored_version(&self, version: &str) {
        *self.ignored_version.lock().unwrap() = Some(version.to_owned());
    }

    fn notice_version(&self, notification_id: &NotificationId) -> Option<String> {
        self.notice_versions
            .lock()
            .unwrap()
            .get(notification_id)
            .cloned()
    }

    fn link_notice(&self, notification_id: &NotificationId, version: &str) {
        self.notice_versions
            .lock()
            .unwrap()
            .insert(notification_id.clone(), version.to_owned());
    }
}
