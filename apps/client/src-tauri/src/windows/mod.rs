//! The windows of this app that the server asks to change. A `DeviceCommand`
//! from the server acts on this app's own windows only; the windows of other
//! applications are not touched here.

use std::sync::OnceLock;

use heem_protocol::device_control::{DeviceCommand, DeviceCommandKind};
use heem_protocol::{Envelope, Message};
use tauri::AppHandle;

use crate::launcher::{LauncherCommand, launcher_hand_over};

/// The app the commands act on, set once the app exists.
static APP: OnceLock<AppHandle> = OnceLock::new();

/// Say which app the commands from the server act on.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// What the launcher is asked to do for a command from the server.
fn launcher_command_for(command: &DeviceCommandKind) -> LauncherCommand {
    match command {
        DeviceCommandKind::OpenSettings => LauncherCommand::OpenSettings,
    }
}

/// Look at a message from the server: a `DeviceCommand` is carried out on
/// this app's windows. Every other message is left alone.
pub fn on_server_text(text: &str) {
    if !text.contains(DeviceCommand::TYPE) {
        return;
    }
    let Ok(envelope) = Envelope::from_json(text) else {
        return;
    };
    let Some(Ok(DeviceCommand { command })) = envelope.decode::<DeviceCommand>() else {
        return;
    };
    let Some(app) = APP.get() else {
        return;
    };
    if let Err(error) = launcher_hand_over(app.clone(), launcher_command_for(&command)) {
        eprintln!("heem: could not carry out the command from the server: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_settings_is_the_launchers_open_settings() {
        assert!(matches!(
            launcher_command_for(&DeviceCommandKind::OpenSettings),
            LauncherCommand::OpenSettings
        ));
    }
}
