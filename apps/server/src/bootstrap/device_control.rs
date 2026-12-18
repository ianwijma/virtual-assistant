//! The part that joins the device module to the live connections: the module
//! asks, and the command goes to the one device over its connection.

use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_modules::device::DeviceCommandPort;
use heem_protocol::MessageIds;
use heem_protocol::device_control::DeviceCommandKind;
use heem_protocol::ids::DeviceId;

use crate::connection::{Registry, send_device_command};

/// Sends device commands through the live connections.
pub struct RegistryDeviceCommands {
    connections: Arc<Registry>,
    ids: Mutex<MessageIds>,
}

impl RegistryDeviceCommands {
    /// A sender over the connections.
    pub fn new(connections: Arc<Registry>) -> Self {
        Self {
            connections,
            ids: Mutex::new(MessageIds::new()),
        }
    }
}

#[async_trait::async_trait]
impl DeviceCommandPort for RegistryDeviceCommands {
    async fn send(&self, device: &DeviceId, command: DeviceCommandKind) -> Result<bool, PortError> {
        let mut ids = self.ids.lock().unwrap();
        Ok(send_device_command(
            &self.connections,
            &mut ids,
            device,
            command,
        ))
    }
}
