//! The choices of the pickers on a card. The server fills them in just before
//! it sends the card, so the model neither lists nor sees them: it only gets
//! what a person chose.

use std::collections::HashMap;

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_core::settings::SettingOwner;
use serde_json::{Map, Value, json};

use crate::bootstrap::voice_session::guests_allowed_by;
use crate::identity::Identity;
use crate::settings::SqliteSettingStore;

/// What a guest is called among the choices.
const GUEST_NAME: &str = "Guest";

/// Where the choices come from.
pub(super) struct Choosable {
    pub(super) identity: Identity,
    pub(super) settings: SqliteSettingStore,
}

impl Choosable {
    /// Give every picker of the card what `actor` may see. A guest sees no
    /// member and no device.
    pub(super) fn fill(&self, messages: &mut [Value], actor: &Actor) -> Result<(), PortError> {
        for message in messages {
            let components = message["createSurface"]["components"].as_array_mut();
            for component in components.into_iter().flatten() {
                let choices = match component["component"].as_str() {
                    Some("PersonPicker") => self.people(actor, component["allow_guest"] == true)?,
                    Some("DevicePicker") => self.devices(actor)?,
                    _ => continue,
                };
                component["choices"] = Value::Array(choices);
            }
        }
        Ok(())
    }

    fn words(&self) -> Result<Words, PortError> {
        let mut words = Words(HashMap::new());
        for device in self.identity.list_devices()? {
            if !device.revoked && !device.signed_out {
                words.count(&device.id.0);
                words.count(&device.name);
            }
        }
        for person in self.identity.list_people()? {
            words.count(&person.id.0);
            words.count(&person.email);
        }
        for member in self.identity.household_members(&self.settings)? {
            if let Some(name) = member.name {
                words.count(&name);
            }
        }
        Ok(words)
    }

    fn people(&self, actor: &Actor, allow_guest: bool) -> Result<Vec<Value>, PortError> {
        let mut choices = Vec::new();
        if actor.person.is_some() {
            let words = self.words()?;
            for member in self.identity.household_members(&self.settings)? {
                let Some(name) = member.name else {
                    continue;
                };
                let mut choice = words.choice(&member.person.0, &name);
                choice.insert("person".into(), json!(member.person));
                choice.insert("has_photo".into(), json!(member.has_photo));
                if let Some(accent) = member.accent {
                    choice.insert("accent".into(), accent);
                }
                choices.push(Value::Object(choice));
            }
        }
        let guests = allow_guest
            && guests_allowed_by(&self.settings, &SettingOwner::Household)
            && guests_allowed_by(&self.settings, &SettingOwner::Device(actor.device.clone()));
        // A guest is the last choice.
        if guests {
            choices.push(json!({ "id": GUEST_NAME, "name": GUEST_NAME, "guest": true }));
        }
        Ok(choices)
    }

    fn devices(&self, actor: &Actor) -> Result<Vec<Value>, PortError> {
        let mut choices = Vec::new();
        if actor.person.is_none() {
            return Ok(choices);
        }
        let words = self.words()?;
        for device in self.identity.list_devices()? {
            if device.revoked || device.signed_out || device.person != actor.person {
                continue;
            }
            let mut choice = words.choice(&device.id.0, &device.name);
            // For the icon.
            choice.insert("kind".into(), json!(device.kind));
            if let Some(form) = self.identity.device_form(&device.id)? {
                choice.insert("form".into(), json!(form));
            }
            if let Some(room_name) = device.room_name {
                choice.insert("room_name".into(), json!(room_name));
            }
            choices.push(Value::Object(choice));
        }
        Ok(choices)
    }
}

/// How often each word occurs, ignoring case, among the ids, names and emails
/// that the tools find a device or a person by.
struct Words(HashMap<String, u32>);

impl Words {
    fn count(&mut self, word: &str) {
        *self.0.entry(word.to_lowercase()).or_default() += 1;
    }

    /// A choice. Its id is what the model gets when it is chosen, and must lead
    /// back to this one only: the name when nothing else is called so, or else
    /// the id of the device or person.
    fn choice(&self, own_id: &str, name: &str) -> Map<String, Value> {
        let word = name.to_lowercase();
        let only_this = self.0.get(&word) == Some(&1) && word != GUEST_NAME.to_lowercase();
        let id = if only_this { name } else { own_id };
        Map::from_iter([("id".into(), json!(id)), ("name".into(), json!(name))])
    }
}
