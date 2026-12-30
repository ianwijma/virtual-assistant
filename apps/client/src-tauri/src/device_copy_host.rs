//! What this app fills in around the device's saved copy
//! (`crates/device-copy`): its runtime, the files of home over the pinned
//! connection, its log lines and the system clipboard.

use std::sync::Arc;

use heem_bridge::relay::DeviceCopyReply;
use heem_core::ports::PortError;
use heem_device_copy::{HomeFiles, Host, Task};
use heem_protocol::Envelope;

use crate::figures::{ConnectionIdentity, ConnectionSource, SnapshotFetcher};
use crate::storage::DeviceStore;

/// The installed app, as the host of the saved copy.
pub struct AppHost {
    connection: ConnectionSource,
}

impl AppHost {
    /// `connection` is the connection the app is on now.
    pub fn new(connection: ConnectionSource) -> Self {
        Self { connection }
    }
}

#[async_trait::async_trait]
impl Host for AppHost {
    fn start_task(&self, task: Task) {
        tauri::async_runtime::spawn(task);
    }

    fn home_files(&self) -> Result<Option<Arc<dyn HomeFiles>>, PortError> {
        home_files(&self.connection)
    }

    fn recent_log_lines(&self) -> Vec<String> {
        crate::app_log_lines::recent()
    }

    fn platform(&self) -> String {
        std::env::consts::OS.to_owned()
    }

    /// On Android the voice bridge confirms, once the notification shows.
    fn confirms_notifications(&self) -> bool {
        cfg!(not(target_os = "android"))
    }

    /// The timers runner does, about once a second.
    fn copy_folds_timers(&self) -> bool {
        false
    }

    /// The timers runner rings them.
    fn copy_rings_timers(&self) -> bool {
        false
    }

    /// Nobody else opens the store of the app.
    async fn has_the_copy(&self) -> bool {
        true
    }

    async fn answer_system_clipboard(
        &self,
        store: &DeviceStore,
        message: &Envelope,
    ) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
        crate::device_clipboard::answer(store, &self.connection, message).await
    }
}

/// The files of home over the connection the app is on now, if there is one.
pub fn home_files(connection: &ConnectionSource) -> Result<Option<Arc<dyn HomeFiles>>, PortError> {
    let Some(target) = connection() else {
        return Ok(None);
    };
    Ok(Some(Arc::new(PinnedFiles {
        fetcher: SnapshotFetcher::new(&target)?,
        identity: target.identity,
        connection: connection.clone(),
    })))
}

/// Gets files over TLS that trusts only the key of one connection.
struct PinnedFiles {
    fetcher: SnapshotFetcher,
    identity: ConnectionIdentity,
    connection: ConnectionSource,
}

#[async_trait::async_trait]
impl HomeFiles for PinnedFiles {
    async fn person_photo(&self, person_id: &str) -> Result<Option<(String, Vec<u8>)>, PortError> {
        self.fetcher.person_photo(person_id).await
    }

    async fn wallpaper_picture(
        &self,
        picture_id: &str,
    ) -> Result<Option<(String, Vec<u8>)>, PortError> {
        self.fetcher.wallpaper_picture(picture_id).await
    }

    async fn clipboard_content(
        &self,
        clipboard_item_id: &str,
    ) -> Result<Option<Vec<u8>>, PortError> {
        self.fetcher.get_clipboard_content(clipboard_item_id).await
    }

    fn is_same_sign_in(&self) -> bool {
        (self.connection)().is_some_and(|now| now.identity == self.identity)
    }
}

#[cfg(all(test, desktop))]
mod tests;
