//! What the server asks one device to do on itself, for example when the
//! assistant is told "open the settings".
//!
//! The server sends the message to the one device the person spoke to. The
//! device carries the command out on its own screen.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::CommandKey;

/// What a device is asked to do on itself. A later command adds a variant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(tag = "type", rename_all = "snake_case")]
pub enum DeviceCommandKind {
    /// Open the settings of the app.
    OpenSettings,
    /// Act on a window of another application on the device.
    ///
    /// The window is picked by matching, all case-insensitive. The
    /// application name matches the window's `WM_CLASS` (the instance name or
    /// the class name). The window title matches `_NET_WM_NAME`, or `WM_NAME`
    /// when that is missing. A window must match every criterion given. A
    /// window whose name or title is an exact match wins over one that
    /// matches only on part of the text. When several windows match exactly,
    /// the one used last wins. When none matches exactly and several match
    /// on part of the text, the device does nothing and answers that the
    /// match is ambiguous. With no match it does nothing and says so. When
    /// the window was picked but the command did not take effect, it answers
    /// that it failed.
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
    /// Names this command, so the device's reply can say which one it answers.
    pub command_key: CommandKey,
    /// What the device is asked to do.
    pub command: DeviceCommandKind,
}

impl Message for DeviceCommand {
    const TYPE: &'static str = "device_control.command";
}

/// How a device carried out a command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(tag = "type", rename_all = "snake_case")]
pub enum DeviceCommandResult {
    /// The device carried the command out.
    Done,
    /// No window matched, so the device did nothing.
    NoMatch,
    /// Several windows matched, so the device did nothing.
    Ambiguous {
        /// The titles of the windows that matched.
        window_titles: Vec<String>,
    },
    /// Sent at once when the device could not carry the command out: it lost
    /// the display, or the window manager did not apply the change.
    Failed,
}

/// One device to the server: how it carried out a command. The device sends
/// one for every command it receives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceCommandOutcome {
    /// The command this answers.
    pub command_key: CommandKey,
    /// What came of it.
    pub outcome: DeviceCommandResult,
}

impl Message for DeviceCommandOutcome {
    const TYPE: &'static str = "device_control.outcome";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Envelope, MessageId};

    #[test]
    fn device_command_round_trips() {
        let command = DeviceCommand {
            command_key: CommandKey("1".to_string()),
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
            command_key: CommandKey("2".to_string()),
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

    #[test]
    fn outcome_round_trips() {
        let outcome = DeviceCommandOutcome {
            command_key: CommandKey("3".to_string()),
            outcome: DeviceCommandResult::Ambiguous {
                window_titles: vec!["One".to_string(), "Two".to_string()],
            },
        };
        let envelope = Envelope::new(MessageId(3), &outcome).unwrap();
        assert_eq!(envelope.kind, "device_control.outcome");
        assert_eq!(envelope.body["outcome"]["type"], "ambiguous");
        assert_eq!(
            envelope.decode::<DeviceCommandOutcome>().unwrap().unwrap(),
            outcome
        );
    }
}
