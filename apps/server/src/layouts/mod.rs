//! Layouts on the server: the newest layout of each of our screens.
//!
//! A device sends `layouts.held` with its A2UI catalog version and the
//! layouts it holds, and the service answers from that alone. The server
//! build publishes the layouts at start. Nothing about a device is kept.

mod service;
mod store;

#[cfg(test)]
mod tests;

pub use service::{LayoutService, ScreenLayout, built_in_layouts};
pub use store::SqliteLayoutStore;
