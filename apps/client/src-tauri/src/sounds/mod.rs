//! The app's own sounds: a notification sound, and a tone when an assistant
//! starts to listen. Design: `docs/design/visual/motion.md`, "Sound and
//! vibration".

#[cfg(desktop)]
mod listening_edge;
// Public so that the command's generated items are reachable from the handler.
#[cfg(desktop)]
pub mod player;
mod settings;

#[cfg(desktop)]
pub use player::Sounds;
pub use settings::own_alert_settings;
