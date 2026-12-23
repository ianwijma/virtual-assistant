//! The tool `screen.show`: a model composes a card, and the device that asked
//! gets it.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::permission::Risk;
use heem_core::ports::tool::{MarkedTurnRule, Tool, ToolContext, ToolSpec};
use heem_protocol::ids::CardId;
use heem_protocol::session::Capabilities;
use serde_json::{Value, json};

use super::CardService;

pub(super) const SHOW_TOOL: &str = "screen.show";

/// The catalogue version a device needs to draw composed cards.
const CARD_CATALOGUE_VERSION: u32 = 2;

const OUTSIDE_REFUSAL: &str = "This conversation holds content from outside the house, so a card \
cannot load an address or open a link. Leave out Image, Video, AudioPlayer and openUrl.";

/// The tool's result, which the history keeps and finds the card by.
pub(super) fn shown_result(card_id: &CardId) -> Value {
    json!({ "card_id": card_id.0, "shown": true })
}

pub(super) struct ShowTool {
    pub(super) service: Arc<CardService>,
}

#[async_trait::async_trait]
impl Tool for ShowTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: SHOW_TOOL.to_string(),
            module: "screen".to_string(),
            description: self.service.catalogues.description.clone(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "screen_text": { "type": "string", "description": "The card, in A2UI Express." }
                },
                "required": ["screen_text"]
            }),
            risk: Risk::Read,
            approval: None,
            touches_admin_matters: false,
        }
    }

    async fn call(&self, ctx: &ToolContext, args: Value) -> Result<Value, PortError> {
        let screen_text = args["screen_text"]
            .as_str()
            .ok_or_else(|| PortError::other("the argument `screen_text` is missing"))?;
        let card_id = self.service.show(ctx, screen_text)?;
        Ok(shown_result(&card_id))
    }

    fn fits_device(&self, capabilities: &Capabilities) -> bool {
        capabilities
            .a2ui_catalog
            .is_some_and(|version| version >= CARD_CATALOGUE_VERSION)
    }

    fn marked_turn_rule(&self) -> Option<&dyn MarkedTurnRule> {
        Some(self)
    }

    fn belongs_to_system(&self) -> bool {
        true
    }
}

impl MarkedTurnRule for ShowTool {
    fn refusal(&self, args: &Value) -> Option<String> {
        let card = self.service.check(args["screen_text"].as_str()?).ok()?;
        card.uses_addresses.then(|| OUTSIDE_REFUSAL.to_string())
    }
}
