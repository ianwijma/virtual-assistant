//! The device module: the assistant acts on the device the person is talking to.
//! Only that device is addressed; no tool here names another one.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_core::ports::{SendOutsideWasm, SyncOutsideWasm};
use heem_protocol::device_control::{DeviceCommandKind, WindowActionKind};
use heem_protocol::ids::DeviceId;
use heem_protocol::session::Capabilities;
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

/// The tool `control_window`: bring forward, minimize, maximize or close a
/// window of another application on the device the person is talking to. It
/// has no parameter for a device: it never acts on another one.
pub struct ControlWindow {
    port: Arc<dyn DeviceCommandPort>,
}

impl ControlWindow {
    /// A tool that sends through this port.
    pub fn new(port: Arc<dyn DeviceCommandPort>) -> Self {
        Self { port }
    }
}

/// The tools of the device module.
pub fn tools(port: Arc<dyn DeviceCommandPort>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(OpenDeviceSettings::new(port.clone())),
        Arc::new(ControlWindow::new(port)),
    ]
}

/// A text argument that is present and not blank.
fn text_argument(args: &serde_json::Value, name: &str) -> Option<String> {
    args.get(name)
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for ControlWindow {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "control_window".to_string(),
            module: "device".to_string(),
            description: "Bring forward, minimize, maximize or close a window of another \
                application on the device the person is talking to. Pick the window by \
                application name, window title or both; at least one is needed. Only a \
                device that can control windows takes this."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": ["bring_forward", "minimize", "maximize", "close"],
                    },
                    "application_name": {
                        "type": "string",
                        "description": "Part of the application's name, for example firefox.",
                    },
                    "window_title": {
                        "type": "string",
                        "description": "Part of the window's title.",
                    },
                },
                "required": ["action"],
            }),
            risk: Risk::Change,
            approval: None,
            touches_admin_matters: false,
        }
    }

    fn fits_device(&self, capabilities: &Capabilities) -> bool {
        capabilities.window_control
    }

    async fn call(
        &self,
        ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        // The gateway does not offer or run this tool without the capability.
        // The check stays here too, so a caller that skips the gateway is refused.
        if !ctx.capabilities.window_control {
            return Err(PortError::refused("this device cannot control windows"));
        }
        let action: WindowActionKind = args
            .get("action")
            .cloned()
            .and_then(|action| serde_json::from_value(action).ok())
            .ok_or_else(|| {
                PortError::other(
                    "the argument `action` must be bring_forward, minimize, maximize or close",
                )
            })?;
        let application_name = text_argument(&args, "application_name");
        let window_title = text_argument(&args, "window_title");
        if application_name.is_none() && window_title.is_none() {
            return Err(PortError::other(
                "give an `application_name`, a `window_title` or both",
            ));
        }
        let sent = self
            .port
            .send(
                &ctx.actor.device,
                DeviceCommandKind::WindowAction {
                    action,
                    application_name,
                    window_title,
                },
            )
            .await?;
        if !sent {
            return Err(PortError::unavailable(
                "the device is not connected, so its windows cannot be controlled",
            ));
        }
        Ok(json!({ "sent": true }))
    }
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
            risk: Risk::Change,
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
        Ok(json!({ "sent": true }))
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
        assert_eq!(result, json!({ "sent": true }));
        assert_eq!(
            *port.sent.lock().unwrap(),
            vec![(
                DeviceId("desktop-1".to_string()),
                DeviceCommandKind::OpenSettings
            )]
        );
    }

    fn window_context(device: &str, window_control: bool) -> ToolContext {
        let mut ctx = context(device);
        ctx.capabilities.window_control = window_control;
        ctx
    }

    #[test]
    fn control_window_sends_only_to_the_actors_device_whatever_the_arguments_say() {
        // Decision 1783: device control acts only on the device spoken to.
        let port = Arc::new(FakeDeviceCommands {
            connected: true,
            ..Default::default()
        });
        let tool = ControlWindow::new(port.clone());
        let args = json!({
            "action": "minimize",
            "application_name": "firefox",
            "device": "tablet-9",
        });
        let result = block_on(tool.call(&window_context("desktop-1", true), args)).unwrap();
        assert_eq!(result, json!({ "sent": true }));
        assert_eq!(
            *port.sent.lock().unwrap(),
            vec![(
                DeviceId("desktop-1".to_string()),
                DeviceCommandKind::WindowAction {
                    action: WindowActionKind::Minimize,
                    application_name: Some("firefox".to_string()),
                    window_title: None,
                }
            )]
        );
    }

    #[test]
    fn control_window_is_refused_without_the_window_control_capability() {
        let port = Arc::new(FakeDeviceCommands {
            connected: true,
            ..Default::default()
        });
        let tool = ControlWindow::new(port.clone());
        assert!(!tool.fits_device(&window_context("desktop-1", false).capabilities));
        assert!(tool.fits_device(&window_context("desktop-1", true).capabilities));
        let args = json!({ "action": "close", "application_name": "firefox" });
        assert!(block_on(tool.call(&window_context("desktop-1", false), args)).is_err());
        assert!(port.sent.lock().unwrap().is_empty());
    }

    #[test]
    fn control_window_needs_an_application_name_or_a_window_title() {
        let port = Arc::new(FakeDeviceCommands {
            connected: true,
            ..Default::default()
        });
        let tool = ControlWindow::new(port.clone());
        let args = json!({ "action": "close", "application_name": "  " });
        assert!(block_on(tool.call(&window_context("desktop-1", true), args)).is_err());
        assert!(port.sent.lock().unwrap().is_empty());
    }

    #[test]
    fn a_device_that_is_not_connected_is_an_error() {
        let tool = OpenDeviceSettings::new(Arc::new(FakeDeviceCommands::default()));
        assert!(block_on(tool.call(&context("desktop-1"), json!({}))).is_err());
    }
}
