//! The shared core: all logic, no input or output.
//!
//! `ports` holds the interfaces the platform and the server parts fill in.
//! `fakes` holds in-memory versions of them for tests and the browser mock.

pub mod approvals;
pub mod character;
pub mod clipboard;
pub mod fakes;
pub mod figures;
pub mod layouts;
pub mod lists;
pub mod notifications;
pub mod ports;
pub mod settings;
pub mod sync;
pub mod timers;
pub mod version;
pub mod wallpapers;
