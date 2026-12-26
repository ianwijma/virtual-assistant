//! New values for a card that was shown before. The card's text is the
//! template: only the values are sent, and the values it holds now are kept
//! with it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use heem_core::ports::PortError;
use heem_core::ports::tool::ToolContext;
use heem_protocol::a2ui::{CardValues, CardValuesResult};
use heem_protocol::ids::{CardId, DeviceId, Timestamp};
use heem_protocol::{Envelope, MessageId};
use serde_json::{Map, Value, json};
use tokio::sync::oneshot;

use super::CardService;
use super::catalogue::Catalogues;
use super::draft::CardDraft;
use super::text_limits::{DEPTH_LIMIT, WRITTEN_OUT_LIMIT, path_segments};
use super::type_check::check_components;
use crate::connection::OUTCOME_TIMEOUT;
use crate::identity::secrets::new_id;

const SHOW_A_NEW_ONE: &str = "Show a new card instead.";

const NOT_KNOWN: &str = "It is not known whether the card shows the new values: the device did \
not answer in time. Do not show another card for it. Say that it is not sure, or try the same \
change again.";

/// Why a card was not changed, in words for the model.
fn not_changed(why: &str) -> PortError {
    PortError::refused(format!("The card was not changed: {why}"))
}

fn show_a_new_one(why: &str) -> PortError {
    not_changed(&format!("{why} {SHOW_A_NEW_ONE}"))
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

/// One change of a card at a time: a model can ask for two at once, and the
/// second is checked against what the first made. In memory only.
#[derive(Default)]
pub(super) struct ChangingCards(Mutex<HashMap<CardId, Arc<tokio::sync::Mutex<()>>>>);

impl ChangingCards {
    async fn hold(&self, card_id: &CardId) -> tokio::sync::OwnedMutexGuard<()> {
        let lock = {
            let mut changing = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            changing.retain(|_, lock| Arc::strong_count(lock) > 1);
            changing.entry(card_id.clone()).or_default().clone()
        };
        lock.lock_owned().await
    }
}

/// A checked change of a card's values.
pub(super) struct CheckedValues {
    /// The A2UI messages that make it. They name only what differs.
    pub(super) a2ui_messages: Vec<Value>,
    /// All values the card then holds.
    pub(super) all_values: Value,
}

/// Check new values on a card that holds `current_values` now, or those of its
/// text. The mistake is in words for the model.
pub(super) fn check_new_values(
    catalogues: &Arc<Catalogues>,
    card_id: &CardId,
    card_text: &str,
    current_values: Option<Value>,
    new_values: &Map<String, Value>,
) -> Result<CheckedValues, String> {
    if new_values.is_empty() {
        return Err("There are no values.".to_string());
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
    let mut all_values = current_values.unwrap_or_else(|| created["dataModel"].clone());
    let mut a2ui_messages = Vec::new();
    for (name, value) in new_values {
        let path = format!("/{}", name.trim_start_matches(['$', '/']));
        path_segments(&path)?;
        let Some(now) = all_values.pointer(&path).filter(|_| !path.contains('~')) else {
            let names: Vec<&String> = all_values
                .as_object()
                .into_iter()
                .flat_map(Map::keys)
                .collect();
            return Err(format!(
                "It has no value '{name}'. The names of its values are {names:?}."
            ));
        };
        let mut changes = Vec::new();
        if value.is_object() || value.is_array() {
            find_changes(&path, now, value, &mut changes);
        } else {
            // Named by itself: it is put there also when the person changed it.
            changes.push((path, value.clone()));
        }
        for (path, value) in changes {
            put(&mut all_values, &path, value.clone());
            a2ui_messages.push(json!({
                "version": "1.0",
                "updateDataModel": { "surfaceId": card_id.0, "path": path, "value": value },
            }));
        }
    }
    if all_values.to_string().len() > WRITTEN_OUT_LIMIT || depth(&all_values) > DEPTH_LIMIT {
        return Err("Its values would be too large. Make them smaller.".to_string());
    }
    check_components(catalogues, &components, &all_values)?;
    Ok(CheckedValues {
        a2ui_messages,
        all_values,
    })
}

/// What of `new` differs from `now`, as deep in it as it can be told, so that
/// what a person entered beside it stays. What a map leaves out stays too.
fn find_changes(path: &str, now: &Value, new: &Value, changes: &mut Vec<(String, Value)>) {
    // A key that would have to be escaped in a path.
    let is_plain = |key: &String| !key.is_empty() && !key.contains(['/', '~']);
    match (now, new) {
        (Value::Object(now), Value::Object(new)) if new.keys().all(is_plain) => {
            for (key, value) in new {
                let path = format!("{path}/{key}");
                match now.get(key) {
                    Some(now) => find_changes(&path, now, value, changes),
                    None => changes.push((path, value.clone())),
                }
            }
        }
        (Value::Array(now), Value::Array(new)) if now.len() == new.len() => {
            for (index, (now, value)) in now.iter().zip(new).enumerate() {
                find_changes(&format!("{path}/{index}"), now, value, changes);
            }
        }
        _ if now == new => {}
        _ => changes.push((path.to_string(), new.clone())),
    }
}

/// Put a value in its place. The value around it is there.
fn put(values: &mut Value, path: &str, value: Value) {
    if let Some(place) = values.pointer_mut(path) {
        *place = value;
    } else if let Some((around, key)) = path.rsplit_once('/')
        && let Some(Value::Object(map)) = values.pointer_mut(around)
    {
        map.insert(key.to_string(), value);
    }
}

fn depth(value: &Value) -> usize {
    1 + match value {
        Value::Array(list) => list.iter().map(depth).max().unwrap_or(0),
        Value::Object(map) => map.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

/// A change that was sent, and what the card held before it.
struct SentChange {
    shown: oneshot::Receiver<bool>,
    values_before: Option<String>,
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
        let _one_at_a_time = self.changing_cards.hold(card_id).await;
        let sent = self.send_values(ctx, card_id, new_values)?;
        match tokio::time::timeout(OUTCOME_TIMEOUT, sent.shown).await {
            Ok(Ok(true)) => Ok(()),
            Ok(Ok(false)) => {
                self.open_cards
                    .keep_current_values(card_id, sent.values_before.as_deref())?;
                Err(show_a_new_one("it is no longer there to change."))
            }
            // The device may show them still: the values are kept as sent.
            _ => Err(PortError::other(NOT_KNOWN)),
        }
    }

    fn send_values(
        &self,
        ctx: &ToolContext,
        card_id: &CardId,
        new_values: &Map<String, Value>,
    ) -> Result<SentChange, PortError> {
        let Some(showing) = self.calling_turn(ctx) else {
            return Err(show_a_new_one("there is no conversation to change it in."));
        };
        let turn = &showing.turn;
        let device = &ctx.actor.device;
        if !self.may_be_sent(&ctx.actor) {
            return Err(not_changed("the person is no longer at this device."));
        }
        let card = self
            .open_cards
            .shown_card(card_id)?
            .filter(|card| card.shown.conversation_id == turn.conversation_id)
            .ok_or_else(|| show_a_new_one("this conversation has no such card."))?;
        if card.shown.device != *device {
            return Err(show_a_new_one("it is on another device."));
        }
        if card.is_answered {
            return Err(show_a_new_one("the person has answered it."));
        }
        let current_values = card
            .current_values
            .as_deref()
            .and_then(|values| serde_json::from_str(values).ok());
        let checked = check_new_values(
            &self.catalogues,
            card_id,
            &card.shown.card_text,
            current_values,
            new_values,
        )
        .map_err(|mistake| not_changed(&mistake))?;
        // An answer to it is then an answer to text from outside. Noted first:
        // the answer can come before the send returns.
        if turn.read_outside {
            self.open_cards.note_from_outside(card_id)?;
        }
        self.open_cards
            .keep_current_values(card_id, Some(&checked.all_values.to_string()))?;
        let update_id = new_id();
        let wait_ms = i64::try_from(OUTCOME_TIMEOUT.as_millis()).unwrap_or(i64::MAX);
        let shown = self.waiting_updates.expect(&update_id, device);
        let sent = Envelope::new(
            MessageId(0),
            &CardValues {
                update_id,
                card_id: card_id.clone(),
                a2ui_messages: checked.a2ui_messages,
                expires_at: Timestamp(self.clock.now().0.saturating_add(wait_ms)),
            },
        )
        .is_ok_and(|envelope| self.registry.send_to_connected_device(device, envelope));
        if !sent {
            self.open_cards
                .keep_current_values(card_id, card.current_values.as_deref())?;
            return Err(PortError::unavailable(
                "The card was not changed: the device is not connected.",
            ));
        }
        Ok(SentChange {
            shown,
            values_before: card.current_values,
        })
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
