//! Layouts on the server: the newest layout of each of our screens, and the
//! devices that hold an older one.
//!
//! The connection dispatch hands `layouts.held` of a signed-in device to the
//! service. Nothing here decides who publishes a layout while the server runs.

mod service;
mod store;

#[cfg(test)]
mod tests;

pub use service::{HeldLayouts, LayoutService, ScreenLayout, newer_for};
pub use store::SqliteLayoutStore;
