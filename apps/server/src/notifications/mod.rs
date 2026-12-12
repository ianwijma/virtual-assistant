//! Notifications and routing on the server: the service around the core's hub.
//!
//! The service is built in `bootstrap::AppState`, and the connection dispatch hands
//! it every message from a signed-in device.

mod service;
mod store;

#[cfg(test)]
mod tests;

pub use service::{DeviceSender, NotificationService, RingSiblings};
pub use store::SqliteNotificationStore;
