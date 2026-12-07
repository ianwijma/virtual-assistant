//! Notifications and routing on the server: the service around the core's hub.
//!
//! This module is not hooked up yet. The later wiring pull request needs to:
//!
//! - build one [`NotificationService`] in `AppState`, with the real clock, a
//!   `Directory` over the people and devices tables, a `LocalCalendar` for the
//!   household time zone (the core only has `FixedOffsetCalendar`), and a [`DeviceSender`] over the connection registry (the
//!   `Registry` has no way yet to send an envelope to a device by `DeviceId`);
//! - call [`NotificationService::handle`] from the connection dispatch for every
//!   message from a signed-in device;
//! - call `device_connected` and `device_disconnected` when a device signs in
//!   or its last connection ends;
//! - call `tick` about once a minute;
//! - load the routing rules and quiet hours from settings with `set_rules`,
//!   `set_person_quiet` and `set_device_quiet`;
//! - give `heem_modules::notifications::tools` the service as its sender.

mod service;
mod store;

#[cfg(test)]
mod tests;

pub use service::{DeviceSender, NotificationService};
pub use store::SqliteNotificationStore;
