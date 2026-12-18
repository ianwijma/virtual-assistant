//! Sending a command to one device: the server asks the device to do
//! something on itself, such as opening its settings.

use heem_protocol::device_control::{DeviceCommand, DeviceCommandKind};
use heem_protocol::ids::DeviceId;
use heem_protocol::{Envelope, MessageIds};

use super::Registry;

/// Send a command to the one device. It says whether the device had a live
/// connection to send it to; no other device receives anything.
pub fn send_device_command(
    registry: &Registry,
    ids: &mut MessageIds,
    device: &DeviceId,
    command: DeviceCommandKind,
) -> bool {
    if !registry.connected_devices().contains(device) {
        return false;
    }
    let Ok(envelope) = Envelope::new(ids.next(), &DeviceCommand { command }) else {
        return false;
    };
    registry.send_to_device(device, envelope);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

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
