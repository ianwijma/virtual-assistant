//! New values for a card that was shown before. The card's text is the
//! template: only the values are sent.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use heem_core::ports::PortError;
use heem_core::ports::tool::ToolContext;
use heem_protocol::a2ui::{CardValues, CardValuesResult};
use heem_protocol::ids::{CardId, DeviceId};
use heem_protocol::{Envelope, MessageId};
use serde_json::{Map, Value, json};
use tokio::sync::oneshot;

use super::CardService;
use super::catalogue::Catalogues;
use super::draft::CardDraft;
use super::text_limits::TEXT_LIMIT;
use super::type_check::check_components;
use crate::connection::OUTCOME_TIMEOUT;
use crate::identity::secrets::new_id;

const SHOW_A_NEW_ONE: &str = "Show a new card instead.";

fn refused(why: &str) -> PortError {
    PortError::refused(format!("The card was not changed: {why} {SHOW_A_NEW_ONE}"))
}

/// The updates a device has not answered yet, by their ids. In memory,
/// forgotten on restart: the turn that waits is then gone too.
#[derive(Default)]
pub(super) struct WaitingUpdates(Mutex<HashMap<String, (DeviceId, oneshot::Sender<bool>)>>);

impl WaitingUpdates {
    fn expect(&self, update_id: &str, device: &DeviceId) -> oneshot::Receiver<bool> {
        let (sender, receiver) = oneshot::channel();
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Those whose turn was cancelled meanwhile.
        waiting.retain(|_, (_, sender)| !sender.is_closed());
        waiting.insert(update_id.to_string(), (device.clone(), sender));
        receiver
    }

    fn resolve(&self, from: &DeviceId, result: &CardValuesResult) {
        let mut waiting = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if waiting
            .get(&result.update_id)
            .is_some_and(|(device, _)| device == from)
            && let Some((_, sender)) = waiting.remove(&result.update_id)
        {
            let _ = sender.send(result.shown);
        }
    }
}

/// The A2UI messages that set these values on a card, once the card holds with
/// them. The mistake is in words for the model.
pub(super) fn value_messages(
    catalogues: &Arc<Catalogues>,
    card_id: &CardId,
    card_text: &str,
    new_values: &Map<String, Value>,
) -> Result<Vec<Value>, String> {
    if new_values.is_empty() {
        return Err("There are no values.".to_string());
    }
    if Value::Object(new_values.clone()).to_string().len() > TEXT_LIMIT {
        return Err("The values are larger than 32 KB. Make them smaller.".to_string());
    }
    let mut draft = CardDraft::with_card_id(catalogues.clone(), card_id.clone());
    draft.push_text(card_text);
    let card = draft.finish().map_err(|mistake| mistake.message)?;
    let created = &card.a2ui_messages[0]["createSurface"];
    let components: Map<String, Value> = created["components"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|component| Some((component["id"].as_str()?.to_string(), component.clone())))
        .collect();
    let mut data_model = created["dataModel"].clone();
    let mut messages = Vec::new();
    for (name, value) in new_values {
        let path = format!("/{}", name.trim_start_matches(['$', '/']));
        let Some(place) = data_model.pointer_mut(&path) else {
            let names: Vec<&String> = created["dataModel"]
                .as_object()
                .into_iter()
                .flat_map(Map::keys)
                .collect();
            return Err(format!(
                "The card has no value '{name}'. It has: {names:?}."
            ));
        };
        *place = value.clone();
        messages.push(json!({
            "version": "1.0",
            "updateDataModel": { "surfaceId": card_id.0, "path": path, "value": value },
        }));
    }
    check_components(catalogues, &components, &data_model)?;
    Ok(messages)
}

impl CardService {
    /// Give a card new values, and wait until its device says that it shows
    /// them. The card must be of this conversation and on this device.
    pub(super) async fn update(
        &self,
        ctx: &ToolContext,
        card_id: &CardId,
        new_values: &Map<String, Value>,
    ) -> Result<(), PortError> {
        let shown = self.send_values(ctx, card_id, new_values)?;
        match tokio::time::timeout(OUTCOME_TIMEOUT, shown).await {
            Ok(Ok(true)) => Ok(()),
            Ok(Ok(false)) => Err(refused("it is no longer on the screen.")),
            _ => Err(refused("the device did not answer.")),
        }
    }

    fn send_values(
        &self,
        ctx: &ToolContext,
        card_id: &CardId,
        new_values: &Map<String, Value>,
    ) -> Result<oneshot::Receiver<bool>, PortError> {
        let Some(showing) = self.calling_turn(ctx) else {
            return Err(refused("there is no conversation to change it in."));
        };
        let turn = &showing.turn;
        let device = &ctx.actor.device;
        self.check_person(&ctx.actor)?;
        let card = self
            .open_cards
            .shown_card(card_id)?
            .filter(|card| card.shown.conversation_id == turn.conversation_id)
            .ok_or_else(|| refused("this conversation has no such card."))?;
        if card.shown.device != *device {
            return Err(refused("it is on another device."));
        }
        if card.is_answered {
            return Err(refused("the person has answered it."));
        }
        let a2ui_messages =
            value_messages(&self.catalogues, card_id, &card.shown.card_text, new_values)
                .map_err(PortError::refused)?;
        // An answer to it is then an answer to text from outside. Noted first:
        // the answer can come before the send returns.
        if turn.read_outside {
            self.open_cards.note_from_outside(card_id)?;
        }
        let update_id = new_id();
        let envelope = Envelope::new(
            MessageId(0),
            &CardValues {
                update_id: update_id.clone(),
                card_id: card_id.clone(),
                a2ui_messages,
            },
        )
        .map_err(|_| PortError::other("the card was not changed"))?;
        let shown = self.waiting_updates.expect(&update_id, device);
        if !self.registry.send_to_connected_device(device, envelope) {
            return Err(PortError::unavailable(
                "the card was not changed: the device is not connected",
            ));
        }
        Ok(shown)
    }

    /// A device says whether it showed new values.
    pub fn values_shown(&self, from: &DeviceId, result: &CardValuesResult) {
        self.waiting_updates.resolve(from, result);
    }

    /// Whether a shown card loads or opens an address.
    pub(super) fn shown_card_uses_addresses(&self, card_id: &CardId) -> bool {
        // One that cannot be read counts: nothing of it is known.
        match self.open_cards.shown_card(card_id) {
            Ok(None) => false,
            Ok(Some(card)) => self
                .check(&card.shown.card_text)
                .map_or(true, |checked| checked.uses_addresses),
            Err(_) => true,
        }
    }
}
