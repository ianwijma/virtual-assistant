//! Notifications and routing on the server: the service around the core's hub.
//!
//! The service is built in `bootstrap::AppState`, and the connection dispatch hands
//! it every message from a signed-in device.

mod service;
mod speech;
mod store;

#[cfg(test)]
mod tests;

pub use service::{
    DEFAULT_SETTLED_KEPT_DAYS, DeviceSender, EMAIL_SOURCE, NotificationService, RingSiblings,
};
pub use speech::{CardReplyFor, SpeechPath, SpokenNotice};
pub use store::SqliteNotificationStore;
