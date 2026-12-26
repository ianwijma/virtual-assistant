//! The module `notifications`: tools that send a notification or announce something aloud.

use std::sync::Arc;

use heem_core::notifications::{NotificationSender, SendRequest, SendTarget, means_the_speaker};
use heem_core::ports::PortError;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{Tool, ToolContext, ToolSpec};
use heem_protocol::notifications::NotificationKind;
use serde_json::json;

/// The tools of the module: `notifications.send` and `notifications.announce`.
pub fn tools(sender: Arc<dyn NotificationSender>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(SendTool {
            sender: sender.clone(),
            announcement: false,
        }),
        Arc::new(SendTool {
            sender,
            announcement: true,
        }),
    ]
}

/// One tool of the module. It either sends a notification or announces it aloud.
struct SendTool {
    sender: Arc<dyn NotificationSender>,
    announcement: bool,
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl Tool for SendTool {
    fn spec(&self) -> ToolSpec {
        let (name, description) = if self.announcement {
            (
                "notifications.announce",
                "Announce something aloud to a person or on a device.",
            )
        } else {
            (
                "notifications.send",
                "Send a notification to a person or a device.",
            )
        };
        ToolSpec {
            name: name.to_string(),
            module: "notifications".to_string(),
            description: description.to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "person": { "type": "string", "description": "The name of the person, or exactly `me` for who is speaking. Give this or `device`, not both." },
                    "device": { "type": "string", "description": "The name of the device, or exactly `my phone`, `my computer` or `this device` for that of who is speaking. Give this or `person`, not both." },
                    "title": { "type": "string", "description": "The title." },
                    "body": { "type": "string", "description": "The text. Optional." }
                },
                "required": ["title"]
            }),
            risk: Risk::Message,
            approval: None,
            touches_admin_matters: false,
        }
    }

    fn means_the_speaker(&self, args: &serde_json::Value) -> bool {
        ["person", "device"]
            .iter()
            .filter_map(|name| args[*name].as_str())
            .any(means_the_speaker)
    }

    async fn call(
        &self,
        ctx: &ToolContext,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, PortError> {
        let target = match (args["person"].as_str(), args["device"].as_str()) {
            (Some(person), None) => SendTarget::Person(person.to_string()),
            (None, Some(device)) => SendTarget::Device(device.to_string()),
            (Some(_), Some(_)) => {
                return Err(PortError::other(
                    "give either a person or a device, not both",
                ));
            }
            (None, None) => {
                return Err(PortError::other(
                    "say who it is for: give a person or a device",
                ));
            }
        };
        let title = args["title"]
            .as_str()
            .ok_or_else(|| PortError::other("the argument `title` is missing"))?;
        let request = SendRequest {
            target,
            title: title.to_string(),
            body: args["body"].as_str().unwrap_or_default().to_string(),
            announcement: self.announcement,
            kind: NotificationKind::Notification,
            timer_ring: None,
            list_ref: None,
            sent_by_assistant: Some(ctx.assistant.clone()),
        };
        let id = self.sender.send(&ctx.actor, request).await?;
        Ok(json!({ "notification": id }))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures::executor::block_on;
    use heem_core::ports::permission::Actor;
    use heem_protocol::ids::{AssistantId, DeviceId};
    use heem_protocol::notifications::NotificationId;

    use super::*;

    #[derive(Default)]
    struct Recording {
        requests: Mutex<Vec<SendRequest>>,
    }

    #[async_trait::async_trait]
    impl NotificationSender for Recording {
        async fn send(
            &self,
            _actor: &Actor,
            request: SendRequest,
        ) -> Result<NotificationId, PortError> {
            self.requests.lock().unwrap().push(request);
            Ok(NotificationId("n-1".to_string()))
        }
    }

    #[test]
    fn notifications_tools_pass_the_request_on() {
        let recording = Arc::new(Recording::default());
        let tools = tools(recording.clone());
        let ctx = ToolContext {
            actor: Actor {
                device: DeviceId("phone".to_string()),
                person: None,
                role: None,
            },
            assistant: AssistantId("assistant-1".to_string()),
            capabilities: Default::default(),
        };
        let announce = tools
            .iter()
            .find(|tool| tool.spec().name == "notifications.announce")
            .unwrap();
        let result =
            block_on(announce.call(&ctx, json!({ "person": "Ian", "title": "Dinner" }))).unwrap();
        assert_eq!(result, json!({ "notification": "n-1" }));
        let requests = recording.requests.lock().unwrap();
        assert_eq!(requests[0].target, SendTarget::Person("Ian".to_string()));
        assert!(requests[0].announcement);
        // Its voice speaks it.
        assert_eq!(
            requests[0].sent_by_assistant,
            Some(AssistantId("assistant-1".to_string()))
        );
        assert_eq!(requests[0].body, "");

        let send = tools
            .iter()
            .find(|tool| tool.spec().name == "notifications.send")
            .unwrap();
        let error = block_on(send.call(&ctx, json!({ "title": "x" }))).unwrap_err();
        assert!(error.to_string().contains("who it is for"));
    }
}
