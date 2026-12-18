//! The device module: the assistant acts on the device the person is talking to.
//! Only that device is addressed; no tool here names another one.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_core::ports::{SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::device_control::DeviceCommandKind;
use heem_protocol::ids::DeviceId;
use serde_json::json;

/// Sends a command to one device. The server fills it in.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait DeviceCommandPort: SendOutsideWasm + SyncOutsideWasm {
    /// Send `command` to `device`. It says whether the device had a live
    /// connection to send it to.
    async fn send(&self, device: &DeviceId, command: DeviceCommandKind) -> Result<bool, PortError>;
}

/// The tool `open_device_settings`: open the settings of the app on the device
/// the person is talking to.
pub struct OpenDeviceSettings {
    port: Arc<dyn DeviceCommandPort>,
}

impl OpenDeviceSettings {
    /// A tool that sends through this port.
    pub fn new(port: Arc<dyn DeviceCommandPort>) -> Self {
        Self { port }
    }
}

/// The tools of the device module.
pub fn tools(port: Arc<dyn DeviceCommandPort>) -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(OpenDeviceSettings::new(port))]
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for OpenDeviceSettings {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "open_device_settings".to_string(),
            module: "device".to_string(),
            description: "Open the settings on the device the person is talking to.".to_string(),
            parameters: json!({ "type": "object", "properties": {} }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(
        &self,
        ctx: &ToolContext,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        let sent = self
            .port
            .send(&ctx.actor.device, DeviceCommandKind::OpenSettings)
            .await?;
        if !sent {
            return Err(PortError::unavailable(
                "the device is not connected, so its settings cannot be opened",
            ));
        }
        Ok(json!({ "opened": true }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_core::ports::permission::Actor;
    use heem_protocol::ids::AssistantId;

    use super::*;

    #[derive(Default)]
    struct FakeDeviceCommands {
        sent: Mutex<Vec<(DeviceId, DeviceCommandKind)>>,
        connected: bool,
    }

    #[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
    #[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
    impl DeviceCommandPort for FakeDeviceCommands {
        async fn send(
            &self,
            device: &DeviceId,
            command: DeviceCommandKind,
        ) -> Result<bool, PortError> {
            self.sent.lock().unwrap().push((device.clone(), command));
            Ok(self.connected)
        }
    }

    fn context(device: &str) -> ToolContext {
        ToolContext {
            actor: Actor {
                device: DeviceId(device.to_string()),
                person: None,
                role: None,
            },
            assistant: AssistantId("assistant-1".to_string()),
            capabilities: Default::default(),
        }
    }

    #[test]
    fn the_tool_sends_to_exactly_the_actors_device() {
        let port = Arc::new(FakeDeviceCommands {
            connected: true,
            ..Default::default()
        });
        let tool = OpenDeviceSettings::new(port.clone());
        let result = block_on(tool.call(&context("desktop-1"), json!({}))).unwrap();
        assert_eq!(result, json!({ "opened": true }));
        assert_eq!(
            *port.sent.lock().unwrap(),
            vec![(
                DeviceId("desktop-1".to_string()),
                DeviceCommandKind::OpenSettings
            )]
        );
    }

    #[test]
    fn a_device_that_is_not_connected_is_an_error() {
        let tool = OpenDeviceSettings::new(Arc::new(FakeDeviceCommands::default()));
        assert!(block_on(tool.call(&context("desktop-1"), json!({}))).is_err());
    }
}
