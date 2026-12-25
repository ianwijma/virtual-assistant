//! The app's own sounds: a notification sound, a tone when an assistant starts
//! to listen, and the alarm of a ringing timer. Design:
//! `docs/design/visual/motion.md`, "Sound and vibration".

#[cfg(desktop)]
mod alarm;
#[cfg(desktop)]
mod listening_edge;
// Public so that the command's generated items are reachable from the handler.
#[cfg(desktop)]
pub mod player;
mod settings;

#[cfg(desktop)]
pub use alarm::Alarm;
#[cfg(desktop)]
pub use player::Sounds;
pub use settings::own_alert_settings;
