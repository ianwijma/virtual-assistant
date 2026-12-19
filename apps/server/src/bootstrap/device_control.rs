//! The part that joins the device module to the live connections: the module
//! asks, and the command goes to the one device over its connection.

use std::sync::{Arc, Mutex};

use heem_core::ports::PortError;
use heem_modules::device::{DeviceCommandAnswer, DeviceCommandPort};
use heem_protocol::MessageIds;
use heem_protocol::device_control::DeviceCommandKind;
use heem_protocol::ids::DeviceId;

use crate::connection::{OUTCOME_TIMEOUT, Registry, send_device_command};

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
    async fn send(
        &self,
        device: &DeviceId,
        command: DeviceCommandKind,
    ) -> Result<DeviceCommandAnswer, PortError> {
        // The lock is not held while waiting.
        let pending = {
            let mut ids = self.ids.lock().unwrap();
            send_device_command(&self.connections, &mut ids, device, command)
        };
        let Some(pending) = pending else {
            return Ok(DeviceCommandAnswer::NotConnected);
        };
        Ok(match pending.wait(OUTCOME_TIMEOUT).await {
            Some(outcome) => DeviceCommandAnswer::Outcome(outcome),
            None => DeviceCommandAnswer::NoAnswer,
        })
    }
}
