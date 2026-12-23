//! The app's own sounds: a notification sound, and a tone when an assistant
//! starts to listen. Design: `docs/design/visual/motion.md`, "Sound and
//! vibration".
//!
//! Not wired into the app yet: the next part adds the registration in
//! `lib.rs`, the state tap and the page's call.
#![allow(
    dead_code,
    unused_imports,
    reason = "wired in by sounds and vibration part 4"
)]

#[cfg(desktop)]
mod listening_edge;
#[cfg(desktop)]
mod player;
mod settings;

#[cfg(desktop)]
pub use player::{Sounds, notification_sound};
pub use settings::{AlertSettings, alert_settings};
