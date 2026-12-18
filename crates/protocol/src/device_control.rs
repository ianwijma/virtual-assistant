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
}
