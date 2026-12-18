//! The windows that the server asks to change. A `DeviceCommand` from the
//! server either acts on this app's own windows (open the settings), or, on
//! X11, on the window of another application (see [`x11`]).

use std::sync::{Mutex, MutexGuard, OnceLock};

use heem_bridge::relay::{SessionEvent, SessionId, SessionSender};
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

/// The connection that is ready now, and the connection the server signed the
/// device in on (the device is paired and welcomed there), if any.
struct Connections {
    ready: Option<SessionSender>,
    signed_in: Option<SessionId>,
}

static SESSION: Mutex<Connections> = Mutex::new(Connections {
    ready: None,
    signed_in: None,
});

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// Keep the connection the commands arrive on and the outcomes go back on.
pub fn on_session_event(event: &SessionEvent) {
    let mut connections = lock(&SESSION);
    match event {
        SessionEvent::Started(sender) => {
            connections.ready = Some(sender.clone());
            connections.signed_in = None;
        }
        SessionEvent::SignedIn(session) => connections.signed_in = Some(*session),
        SessionEvent::Ended(session) => {
            connections.ready = None;
            if connections.signed_in == Some(*session) {
                connections.signed_in = None;
            }
        }
    }
}

/// The connection a command that arrives now came on, only when the server
/// has signed this device in on it. Commands on any other connection are not
/// carried out.
fn signed_in_connection() -> Option<SessionSender> {
    let connections = lock(&SESSION);
    connections.signed_in?;
    connections.ready.clone()
}

/// Tell the server how a command went, on the connection the command came on.
/// When that connection is gone or replaced, the outcome is dropped.
fn send_outcome(sender: SessionSender, command_key: CommandKey, outcome: DeviceCommandResult) {
    tauri::async_runtime::spawn(async move {
        sender
            .send_message(&DeviceCommandOutcome {
                command_key,
                outcome,
            })
            .await;
    });
}

/// Carry out a window action on another application's window. `None` when
/// this device does not do window actions, so no outcome is sent; `Failed`
/// when the display could not be reached or the window did not change.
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
                Some(DeviceCommandResult::Failed)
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
    // A command is carried out only on a connection the server signed this
    // device in on. The reply goes back on that same connection.
    let Some(connection) = signed_in_connection() else {
        eprintln!("heem: ignored a command from the server: the device is not signed in");
        return;
    };
    let Some(launcher_command) = launcher_command_for(&command) else {
        // X11 calls can block, so they do not run in the receive loop.
        std::thread::spawn(move || {
            if let Some(outcome) = act_on_other_window(&command) {
                send_outcome(connection, command_key, outcome);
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
            Ok(()) => send_outcome(connection, command_key, DeviceCommandResult::Done),
            Err(error) => {
                eprintln!("heem: could not carry out the command from the server: {error}");
                send_outcome(connection, command_key, DeviceCommandResult::Failed);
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
