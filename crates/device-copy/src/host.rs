//! What the app or the web app around the saved copy fills in.

use std::sync::Arc;

use heem_bridge::relay::DeviceCopyReply;
use heem_core::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::Envelope;

use crate::storage::DeviceStore;

/// Work that runs on its own. It is `Send` natively and not on wasm32.
#[cfg(not(target_arch = "wasm32"))]
pub type Task = futures::future::BoxFuture<'static, ()>;

/// Work that runs on its own. It is `Send` natively and not on wasm32.
#[cfg(target_arch = "wasm32")]
pub type Task = futures::future::LocalBoxFuture<'static, ()>;

/// The program the saved copy runs in: the installed app or a browser.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait Host: SendOutsideWasm + SyncOutsideWasm {
    /// Run this task on its own. It must not run before this returns.
    fn start_task(&self, task: Task);

    /// The files home serves, over the connection the device is on now. None:
    /// there is no connection it is signed in on.
    fn home_files(&self) -> Result<Option<Arc<dyn HomeFiles>>, PortError>;

    /// The last lines the program logged, the oldest first, for a report.
    fn recent_log_lines(&self) -> Vec<String>;

    /// The system the program runs on, for a report, such as `linux`.
    fn platform(&self) -> String;

    /// Whether the saved copy tells the server that a notification was taken
    /// in, once it is stored. False: something else does, such as the voice
    /// service of a phone once the notification shows.
    fn confirms_notifications(&self) -> bool;

    /// Whether the saved copy takes the timer events in itself, after each sync
    /// that brings events and before the page reads the timers. False: what rings the timers does, with
    /// [`fold_timer_events`](crate::fold_timer_events).
    fn copy_folds_timers(&self) -> bool;

    /// Whether the saved copy rings the timers itself, once the page says that
    /// they are heard (`DeviceCopy::ring_timers_each_second`). A press on Stop or
    /// Snooze then counts as heard too. False: a runner of the program rings them.
    fn copy_rings_timers(&self) -> bool;

    /// Whether this program still has the saved copy. In a browser a newer tab
    /// may have taken it, and only that tab may ring.
    async fn has_the_copy(&self) -> bool;

    /// Answer a message about the clipboard that needs the system itself: a
    /// paste, writing a secret, and opening or saving an item. None: it is not
    /// such a message, or the host cannot do it.
    async fn answer_system_clipboard(
        &self,
        store: &DeviceStore,
        message: &Envelope,
    ) -> Option<Result<Option<DeviceCopyReply>, PortError>>;
}

/// Gets files from home over one connection, with the credential of the device.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait HomeFiles: SendOutsideWasm + SyncOutsideWasm {
    /// The media type and the bytes of a person's photo. None: there is none.
    async fn person_photo(&self, person_id: &str) -> Result<Option<(String, Vec<u8>)>, PortError>;

    /// The media type and the bytes of a wallpaper picture. None: there is none.
    async fn wallpaper_picture(
        &self,
        picture_id: &str,
    ) -> Result<Option<(String, Vec<u8>)>, PortError>;

    /// The bytes of a clipboard item. None while home does not hold them yet.
    async fn clipboard_content(
        &self,
        clipboard_item_id: &str,
    ) -> Result<Option<Vec<u8>>, PortError>;

    /// Whether the device is still connected with the sign-in these files are
    /// fetched with.
    fn is_same_sign_in(&self) -> bool;
}
