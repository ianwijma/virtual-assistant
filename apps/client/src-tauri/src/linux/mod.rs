//! The Linux glue: what the desktop client needs from each Linux desktop.
//! See `docs/design/technical/clients/desktop.md`, "Linux desktops".

pub mod blur;
pub mod command_shortcuts;
pub mod full_screen;
pub mod gnome_extension;
pub mod gnome_windows;
pub mod keep_awake;
pub mod login_start;
pub mod notifications;
pub mod shared_screen;
pub mod sound_server;
pub mod tray;
