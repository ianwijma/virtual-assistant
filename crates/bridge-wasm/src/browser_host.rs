//! What the browser fills in around the saved copy (`crates/device-copy`): its
//! tasks, the files of home, and its log lines. It has no system clipboard.

use std::sync::Arc;

use heem_bridge::relay::DeviceCopyReply;
use heem_core::ports::PortError;
use heem_device_copy::{HomeFiles, Host, Task};
use heem_device_store::DeviceStore;
use heem_protocol::Envelope;
use heem_protocol::clipboard::{
    ClipboardDeviceOpen, ClipboardDevicePaste, ClipboardDeviceSave, ClipboardDeviceWriteSecret,
};

use crate::browser::connection_address;
use crate::home_fetch::FetchedFiles;

/// The web app in a browser, as the host of the saved copy.
pub struct BrowserHost {
    store: DeviceStore,
}

impl BrowserHost {
    /// `store` holds the sign-in the files of home are fetched with.
    pub fn new(store: DeviceStore) -> Self {
        Self { store }
    }
}

#[async_trait::async_trait(?Send)]
impl Host for BrowserHost {
    fn start_task(&self, task: Task) {
        wasm_bindgen_futures::spawn_local(task);
    }

    fn home_files(&self) -> Result<Option<Arc<dyn HomeFiles>>, PortError> {
        // A credential goes only to the server that granted it.
        let sign_in = self
            .store
            .kept_now()?
            .filter(|kept| kept.address == connection_address());
        Ok(sign_in.map(|sign_in| {
            // The browser has no threads, so `Send` and `Sync` do not matter.
            #[allow(clippy::arc_with_non_send_sync)]
            let files: Arc<dyn HomeFiles> =
                Arc::new(FetchedFiles::new(self.store.clone(), sign_in));
            files
        }))
    }

    fn recent_log_lines(&self) -> Vec<String> {
        crate::log_lines::recent()
    }

    fn platform(&self) -> String {
        "browser".to_owned()
    }

    /// Only the core says so: the page of the web app must not.
    fn confirms_notifications(&self) -> bool {
        true
    }

    /// The copy takes them in and rings them: there is no other runner.
    fn copy_folds_timers(&self) -> bool {
        true
    }

    /// Only what the page says is heard. Until it says so nothing is rung, and
    /// the server rings the timers of this web app.
    fn copy_rings_timers(&self) -> bool {
        true
    }

    async fn has_the_copy(&self) -> bool {
        !self.store.is_taken().await
    }

    async fn answer_system_clipboard(
        &self,
        _store: &DeviceStore,
        message: &Envelope,
    ) -> Option<Result<Option<DeviceCopyReply>, PortError>> {
        let needs_the_system = message.is::<ClipboardDevicePaste>()
            || message.is::<ClipboardDeviceWriteSecret>()
            || message.is::<ClipboardDeviceOpen>()
            || message.is::<ClipboardDeviceSave>();
        needs_the_system.then(|| {
            Err(PortError::other(
                "the system clipboard is not available here",
            ))
        })
    }
}
