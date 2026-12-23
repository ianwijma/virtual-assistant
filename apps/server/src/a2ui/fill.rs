//! The choices of the pickers on a card. The server fills them in just before
//! it sends the card, so the model neither lists nor sees them: it only gets the
//! names a person chose.

use std::collections::HashSet;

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

    fn people(&self, actor: &Actor, allow_guest: bool) -> Result<Vec<Value>, PortError> {
        let mut choices = Choices::default();
        if actor.person.is_some() {
            for member in self.identity.household_members(&self.settings)? {
                let Some(name) = member.name else {
                    continue;
                };
                let mut choice = choices.named(&name);
                choice.insert("person".into(), json!(member.person));
                choice.insert("has_photo".into(), json!(member.has_photo));
                if let Some(accent) = member.accent {
                    choice.insert("accent".into(), accent);
                }
                choices.list.push(Value::Object(choice));
            }
        }
        let guests = allow_guest
            && guests_allowed_by(&self.settings, &SettingOwner::Household)
            && guests_allowed_by(&self.settings, &SettingOwner::Device(actor.device.clone()));
        // A guest is the last choice.
        if guests {
            let mut choice = choices.named(GUEST_NAME);
            choice.insert("guest".into(), json!(true));
            choices.list.push(Value::Object(choice));
        }
        Ok(choices.list)
    }

    fn devices(&self, actor: &Actor) -> Result<Vec<Value>, PortError> {
        let mut choices = Choices::default();
        if actor.person.is_none() {
            return Ok(choices.list);
        }
        for device in self.identity.list_devices()? {
            if device.revoked || device.person != actor.person {
                continue;
            }
            let mut choice = choices.named(&device.name);
            if let Some(room_name) = device.room_name {
                choice.insert("room_name".into(), json!(room_name));
            }
            choices.list.push(Value::Object(choice));
        }
        Ok(choices.list)
    }
}

/// The choices of one picker, each with an id of its own.
#[derive(Default)]
struct Choices {
    list: Vec<Value>,
    taken: HashSet<String>,
}

impl Choices {
    /// A new choice. Its id is what the model gets when it is chosen, so it is
    /// the name, with a number when two share one.
    fn named(&mut self, name: &str) -> Map<String, Value> {
        let mut id = name.to_string();
        let mut number = 2;
        while !self.taken.insert(id.clone()) {
            id = format!("{name} ({number})");
            number += 1;
        }
        Map::from_iter([("id".into(), json!(id)), ("name".into(), json!(name))])
    }
}
