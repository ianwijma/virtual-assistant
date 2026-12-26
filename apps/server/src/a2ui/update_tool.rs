//! The tool `screen.update`: a model gives new values to a card it showed.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{MarkedTurnRule, Tool, ToolContext, ToolSpec};
use heem_protocol::ids::CardId;
use heem_protocol::session::Capabilities;
use serde_json::{Value, json};

use super::CardService;
use super::show_tool::{OUTSIDE_REFUSAL, draws_cards};

pub(crate) const UPDATE_TOOL: &str = "screen.update";

const DESCRIPTION: &str = "Change the values of a card you showed earlier in this conversation, \
such as a new time or a new score. The card moves to the end of the chat. Only its data changes: \
what stands in the card as $/name. A new value also replaces what the person entered there, so \
name only what changes. A map changes the keys you give and leaves the others. Inside a map, a \
value that is the same as before leaves what the person entered there, and so does an entry of a \
list in which nothing changed: name it by its own path to replace that too. A card the person \
has answered cannot change: show a new card with screen.show.";

pub(super) struct UpdateTool {
    pub(super) service: Arc<CardService>,
}

#[async_trait::async_trait]
impl Tool for UpdateTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: UPDATE_TOOL.to_string(),
            module: "screen".to_string(),
            description: DESCRIPTION.to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "card_id": {
                        "type": "string",
                        "description": "The card_id that screen.show gave."
                    },
                    "new_values": {
                        "type": "object",
                        "description": "The new values by their path in the card's data, \
                                        such as {\"time\": \"9:12\", \"form/name\": \"Ada\"}."
                    }
                },
                "required": ["card_id", "new_values"]
            }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let card_id = card_id_of(&args)
            .ok_or_else(|| PortError::other("the argument `card_id` is missing"))?;
        let new_values = args["new_values"]
            .as_object()
            .ok_or_else(|| PortError::other("the argument `new_values` is missing"))?;
        self.service.update(ctx, &card_id, new_values).await?;
        Ok(json!({ "card_id": card_id.0, "changed": true }))
    }

    fn fits_device(&self, capabilities: &Capabilities) -> bool {
        draws_cards(capabilities)
    }

    fn marked_turn_rule(&self) -> Option<&dyn MarkedTurnRule> {
        Some(self)
    }

    fn belongs_to_system(&self) -> bool {
        true
    }
}

impl MarkedTurnRule for UpdateTool {
    // A new value can be the address of a picture the card already has.
    fn refusal(&self, args: &Value) -> Option<String> {
        self.service
            .shown_card_uses_addresses(&card_id_of(args)?)
            .then(|| OUTSIDE_REFUSAL.to_string())
    }
}

fn card_id_of(args: &Value) -> Option<CardId> {
    args["card_id"].as_str().map(|id| CardId(id.to_string()))
}
