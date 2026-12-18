//! What the server asks one device to do on itself, for example when the
//! assistant is told "open the settings".
//!
//! The server sends the message to the one device the person spoke to. The
//! device carries the command out on its own screen.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// What a device is asked to do on itself. A later command adds a variant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(tag = "type", rename_all = "snake_case")]
pub enum DeviceCommandKind {
    /// Open the settings of the app.
    OpenSettings,
    /// Act on a window of another application on the device.
    ///
    /// The window is picked by matching, all case-insensitive and by substring.
    /// The application name matches the window's `WM_CLASS` (the instance name
    /// or the class name). The window title matches `_NET_WM_NAME`, or
    /// `WM_NAME` when that is missing. When both are given, both must match.
    /// The device acts only when exactly one window matches. With no match,
    /// or with several, it does nothing.
    WindowAction {
        /// What to do with the window.
        action: WindowActionKind,
        /// Part of the application's name, or `None` to ignore it.
        application_name: Option<String>,
        /// Part of the window's title, or `None` to ignore it.
        window_title: Option<String>,
    },
}

/// What can be done with a window of another application.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum WindowActionKind {
    /// Bring the window to the front and give it focus.
    BringForward,
    /// Minimize the window.
    Minimize,
    /// Maximize the window.
    Maximize,
    /// Ask the window to close.
    Close,
}

/// Server to one device: carry out a command on the device itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceCommand {
    /// What the device is asked to do.
    pub command: DeviceCommandKind,
}

impl Message for DeviceCommand {
    const TYPE: &'static str = "device_control.command";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Envelope, MessageId};

    #[test]
    fn device_command_round_trips() {
        let command = DeviceCommand {
            command: DeviceCommandKind::OpenSettings,
        };
        let envelope = Envelope::new(MessageId(1), &command).unwrap();
        assert_eq!(envelope.kind, "device_control.command");
        assert_eq!(envelope.body["command"]["type"], "open_settings");
        assert_eq!(
            envelope.decode::<DeviceCommand>().unwrap().unwrap(),
            command
        );
    }

    #[test]
    fn window_action_round_trips() {
        let command = DeviceCommand {
            command: DeviceCommandKind::WindowAction {
                action: WindowActionKind::BringForward,
                application_name: Some("firefox".to_string()),
                window_title: None,
            },
        };
        let envelope = Envelope::new(MessageId(2), &command).unwrap();
        assert_eq!(envelope.body["command"]["type"], "window_action");
        assert_eq!(envelope.body["command"]["action"], "bring_forward");
        assert_eq!(
            envelope.decode::<DeviceCommand>().unwrap().unwrap(),
            command
        );
    }
}
