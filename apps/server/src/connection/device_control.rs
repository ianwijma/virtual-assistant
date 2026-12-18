//! Sending a command to one device: the server asks the device to do
//! something on itself, such as opening its settings.

use heem_protocol::device_control::{DeviceCommand, DeviceCommandKind};
use heem_protocol::ids::DeviceId;
use heem_protocol::{Envelope, MessageIds};

use super::Registry;

/// Send a command to the current (newest) connection of the one device. It
/// says whether the envelope was queued to that connection; no other device
/// and no older connection of the device receives anything.
pub fn send_device_command(
    registry: &Registry,
    ids: &mut MessageIds,
    device: &DeviceId,
    command: DeviceCommandKind,
) -> bool {
    let Some(connection) = registry.current_connection(device) else {
        return false;
    };
    let Ok(envelope) = Envelope::new(ids.next(), &DeviceCommand { command }) else {
        return false;
    };
    registry.send_to_connection(connection, envelope)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::Command;
    use tokio::sync::mpsc::unbounded_channel;

    #[test]
    fn only_the_newest_connection_of_a_device_gets_the_command() {
        let registry = Registry::new();
        let mut ids = MessageIds::new();
        let device = DeviceId("desktop".into());
        let (old_sender, mut old_receiver) = unbounded_channel();
        let (new_sender, mut new_receiver) = unbounded_channel();
        let old = registry.register(old_sender);
        registry.set_device(old, device.clone());
        let new = registry.register(new_sender);
        registry.set_device(new, device.clone());
        assert!(send_device_command(
            &registry,
            &mut ids,
            &device,
            DeviceCommandKind::OpenSettings
        ));
        assert!(matches!(new_receiver.try_recv(), Ok(Command::Send(_))));
        assert!(old_receiver.try_recv().is_err());
    }

    #[test]
    fn a_device_without_a_connection_gets_nothing() {
        let registry = Registry::new();
        let mut ids = MessageIds::new();
        let device = DeviceId("tablet".into());
        assert!(!send_device_command(
            &registry,
            &mut ids,
            &device,
            DeviceCommandKind::OpenSettings
        ));
    }
}
