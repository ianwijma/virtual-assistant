//! The windows that the server asks to change. A `DeviceCommand` from the
//! server either acts on this app's own windows (open the settings), or, on
//! X11, on the window of another application (see [`x11`]).

use std::sync::{Mutex, MutexGuard, OnceLock};

use heem_bridge::relay::{SessionEvent, SessionSender};
use heem_protocol::device_control::{
    DeviceCommand, DeviceCommandKind, DeviceCommandOutcome, DeviceCommandResult,
};
use heem_protocol::ids::CommandKey;
use heem_protocol::{Envelope, Message};
use tauri::AppHandle;

use crate::launcher::{LauncherCommand, launcher_hand_over};

#[cfg(target_os = "linux")]
mod x11;

/// The app the commands act on, set once the app exists.
static APP: OnceLock<AppHandle> = OnceLock::new();

/// Say which app the commands from the server act on.
pub fn attach(app: &AppHandle) {
    let _ = APP.set(app.clone());
}

/// Whether this device can act on the windows of other applications. The
/// client announces the `window_control` capability only then: on X11, with a
/// window manager that supports what the actions need. Checked once.
pub fn window_control_available() -> bool {
    #[cfg(target_os = "linux")]
    {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        *AVAILABLE.get_or_init(x11::window_control_supported)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// What the launcher is asked to do for a command from the server, when the
/// command is one for the app's own windows.
fn launcher_command_for(command: &DeviceCommandKind) -> Option<LauncherCommand> {
    match command {
        DeviceCommandKind::OpenSettings => Some(LauncherCommand::OpenSettings),
        DeviceCommandKind::WindowAction { .. } => None,
    }
}

/// The capabilities this module decides, for the pairing page: it registers
/// the device with the same answers the app gives the server on connecting.
#[derive(serde::Serialize)]
pub struct WindowCapabilities {
    window_control: bool,
    open_settings: bool,
}

#[tauri::command]
pub fn window_capabilities() -> WindowCapabilities {
    WindowCapabilities {
        window_control: window_control_available(),
        open_settings: true,
    }
}

/// The connection the outcomes go back on, while one is ready.
static SESSION: Mutex<Option<SessionSender>> = Mutex::new(None);

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// Keep the connection the outcomes are sent on.
pub fn on_session_event(event: &SessionEvent) {
    match event {
        SessionEvent::Started(sender) => *lock(&SESSION) = Some(sender.clone()),
        SessionEvent::Ended(_) => *lock(&SESSION) = None,
        SessionEvent::SignedIn(_) => {}
    }
}

/// Tell the server how a command went, on the same connection it came on.
fn send_outcome(command_key: CommandKey, outcome: DeviceCommandResult) {
    let Some(sender) = lock(&SESSION).clone() else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        sender
            .send_message(&DeviceCommandOutcome {
                command_key,
                outcome,
            })
            .await;
    });
}

/// Carry out a window action on another application's window. `None` when it
/// could not be tried, so no outcome is sent.
fn act_on_other_window(command: &DeviceCommandKind) -> Option<DeviceCommandResult> {
    #[cfg(target_os = "linux")]
    if let DeviceCommandKind::WindowAction {
        action,
        application_name,
        window_title,
    } = command
    {
        if !x11::session_is_x11() {
            return None;
        }
        return match x11::act_on_window(
            *action,
            application_name.as_deref(),
            window_title.as_deref(),
        ) {
            Ok(outcome) => Some(outcome),
            Err(error) => {
                eprintln!("heem: could not control the window as the server asked: {error}");
                None
            }
        };
    }
    let _ = command;
    None
}

/// Look at a message from the server: a `DeviceCommand` is carried out on
/// this device. Every other message is left alone.
pub fn on_server_text(text: &str) {
    if !text.contains(DeviceCommand::TYPE) {
        return;
    }
    let Ok(envelope) = Envelope::from_json(text) else {
        return;
    };
    let Some(Ok(DeviceCommand {
        command_key,
        command,
    })) = envelope.decode::<DeviceCommand>()
    else {
        return;
    };
    let Some(launcher_command) = launcher_command_for(&command) else {
        // X11 calls can block, so they do not run in the receive loop.
        std::thread::spawn(move || {
            if let Some(outcome) = act_on_other_window(&command) {
                send_outcome(command_key, outcome);
            }
        });
        return;
    };
    let Some(app) = APP.get() else {
        return;
    };
    // Window building belongs on the main thread, not in the receive loop.
    let handle = app.clone();
    let result =
        app.run_on_main_thread(move || match launcher_hand_over(handle, launcher_command) {
            Ok(()) => send_outcome(command_key, DeviceCommandResult::Done),
            Err(error) => {
                eprintln!("heem: could not carry out the command from the server: {error}");
            }
        });
    if let Err(error) = result {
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
            Some(LauncherCommand::OpenSettings)
        ));
    }
}
