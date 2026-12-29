//! The part that joins the help module to the live connections: a button to a page of
//! the admin panel goes to the device that asked.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_modules::help::{PanelPageOfferer, page_address};
use heem_protocol::help::PanelPageOffered;
use heem_protocol::ids::AssistantId;
use heem_protocol::{Envelope, MessageId};

use crate::connection::Registry;
use crate::identity::Identity;

/// Sends the buttons through the live connections.
pub struct RegistryPanelPages {
    connections: Arc<Registry>,
    identity: Identity,
}

impl RegistryPanelPages {
    /// A sender over the connections.
    pub fn new(connections: Arc<Registry>, identity: Identity) -> Self {
        Self {
            connections,
            identity,
        }
    }
}

#[async_trait::async_trait]
impl PanelPageOfferer for RegistryPanelPages {
    /// Only the person's own device can sign them in to the panel.
    async fn offer(
        &self,
        actor: &Actor,
        assistant: &AssistantId,
        page_name: &str,
    ) -> Result<bool, PortError> {
        let Some(person) = &actor.person else {
            return Ok(false);
        };
        let device = self.identity.device_by_id(&actor.device)?;
        if device.and_then(|device| device.person).as_ref() != Some(person) {
            return Ok(false);
        }
        let envelope = Envelope::new(
            MessageId(0),
            &PanelPageOffered {
                assistant: assistant.clone(),
                page_name: page_name.to_string(),
                page_address: page_address(page_name),
            },
        )
        .map_err(|_| PortError::other("the button was not shown"))?;
        Ok(self
            .connections
            .send_to_connected_device(&actor.device, envelope))
    }
}
