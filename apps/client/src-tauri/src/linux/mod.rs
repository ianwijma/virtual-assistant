//! The Linux glue: what the desktop client needs from each Linux desktop.
//! See `docs/design/technical/clients/desktop.md`, "Linux desktops".

pub mod blur;
pub mod command_shortcuts;
pub mod gnome_extension;
pub mod keep_awake;
pub mod login_start;
pub mod notifications;
pub mod sound_server;
pub mod tray;
