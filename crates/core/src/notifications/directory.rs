//! Who the people and devices of the household are, as notifications need to know.

use heem_protocol::ids::{DeviceId, PersonId};

use crate::ports::permission::Actor;
use crate::ports::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// The household's people and devices. The server fills it in.
pub trait Directory: SendOutsideWasm + SyncOutsideWasm {
    /// The person a device belongs to. None for a household device.
    fn person_of_device(&self, device: &DeviceId) -> Option<PersonId>;
    /// Whether the device belongs to the household, not to a person.
    fn is_household_device(&self, device: &DeviceId) -> bool;
    /// The phone of a person.
    fn phone_of(&self, person: &PersonId) -> Option<DeviceId>;
    /// The desktops of a person. Never a household device.
    fn desktops_of(&self, person: &PersonId) -> Vec<DeviceId>;
    /// The personal web apps of a person, open or closed. Never a household one.
    fn web_apps_of(&self, person: &PersonId) -> Vec<DeviceId>;
    /// The admins of the household.
    fn admins(&self) -> Vec<PersonId>;
    /// Every device that belongs to a person.
    fn devices_of(&self, person: &PersonId) -> Vec<DeviceId>;
    /// Every person of the household.
    fn people(&self) -> Vec<PersonId>;
    /// Whether the device was removed, or the person it belongs to. False when that is not
    /// certain, as when the directory cannot be read.
    fn device_is_removed(&self, _device: &DeviceId) -> bool {
        false
    }
    /// Whether the person was removed for good. False when that is not certain.
    fn person_is_removed(&self, _person: &PersonId) -> bool {
        false
    }
    /// Whether the person allowed this household device to show and say what their
    /// notifications hold. Without it the device only says who one is for.
    fn may_say_more(&self, _device: &DeviceId, _person: &PersonId) -> bool {
        false
    }
    /// The name of a person, to say who a notification is for.
    fn person_name(&self, _person: &PersonId) -> Option<String> {
        None
    }
    /// The person with this id or name, ignoring case.
    fn find_person(&self, name_or_id: &str) -> Option<PersonId>;
    /// The device with this id or name, ignoring case.
    fn find_device(&self, name_or_id: &str) -> Option<DeviceId>;
}

fn speaker_of(actor: &Actor) -> Result<&PersonId, PortError> {
    actor.person.as_ref().ok_or_else(|| {
        PortError::not_found("it is not known who is speaking: ask them for their name")
    })
}

/// Whether a tool's argument for a person or a device means who is speaking, as
/// [`person_meant`] and [`device_meant`] read it.
pub fn means_the_speaker(said: &str) -> bool {
    ["me", "myself", "my phone", "my computer"].contains(&said.trim().to_lowercase().as_str())
}

/// The person a tool's argument means: a name, an id, or `me` for who is speaking.
pub fn person_meant(
    directory: &dyn Directory,
    actor: &Actor,
    said: &str,
) -> Result<PersonId, PortError> {
    if ["me", "myself"].contains(&said.trim().to_lowercase().as_str()) {
        return speaker_of(actor).cloned();
    }
    directory.find_person(said).ok_or_else(|| {
        PortError::not_found(format!(
            "there is no single person called {said}: \
             ask the person who is meant, or use their id"
        ))
    })
}

/// The device a tool's argument means: a name, an id, `this device`, or `my phone` or
/// `my computer` for a device of who is speaking.
pub fn device_meant(
    directory: &dyn Directory,
    actor: &Actor,
    said: &str,
) -> Result<DeviceId, PortError> {
    match said.trim().to_lowercase().as_str() {
        "this device" => Ok(actor.device.clone()),
        "my phone" => directory.phone_of(speaker_of(actor)?).ok_or_else(|| {
            PortError::not_found(
                "the person has no phone signed in: say so, and ask which device to use",
            )
        }),
        "my computer" => {
            let mut computers = directory.desktops_of(speaker_of(actor)?);
            // The computer they talk through is the one they mean.
            if computers.contains(&actor.device) {
                return Ok(actor.device.clone());
            }
            match computers.len() {
                0 => Err(PortError::not_found(
                    "the person has no computer signed in: say so, and ask which device to use",
                )),
                1 => Ok(computers.remove(0)),
                _ => Err(PortError::not_found(
                    "the person has more than one computer: ask for the name of the one they mean",
                )),
            }
        }
        _ => directory.find_device(said).ok_or_else(|| {
            PortError::not_found(format!(
                "there is no single device called {said}: \
                 ask the person which device is meant, or use its id"
            ))
        }),
    }
}

struct PersonEntry {
    id: PersonId,
    name: String,
    is_admin: bool,
}

struct DeviceEntry {
    id: DeviceId,
    name: String,
    owner: Option<PersonId>,
    is_phone: bool,
    is_desktop: bool,
    is_web_app: bool,
}

/// A [`Directory`] held in memory, built up by hand. For tests and the browser mock.
#[derive(Default)]
pub struct MemoryDirectory {
    people: Vec<PersonEntry>,
    devices: Vec<DeviceEntry>,
    /// The household devices that may say more, and for whom.
    say_more: Vec<(DeviceId, PersonId)>,
    removed_devices: Vec<DeviceId>,
    removed_people: Vec<PersonId>,
}

impl MemoryDirectory {
    /// An empty directory.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a person.
    pub fn add_person(mut self, id: PersonId, name: &str, is_admin: bool) -> Self {
        self.people.push(PersonEntry {
            id,
            name: name.to_owned(),
            is_admin,
        });
        self
    }

    /// Add a device. An owner of None makes it a household device.
    pub fn add_device(
        mut self,
        id: DeviceId,
        name: &str,
        owner: Option<PersonId>,
        is_phone: bool,
    ) -> Self {
        self.devices.push(DeviceEntry {
            id,
            name: name.to_owned(),
            owner,
            is_phone,
            is_desktop: false,
            is_web_app: false,
        });
        self
    }

    /// The person allows this household device to say more.
    pub fn allow_more(mut self, device: DeviceId, person: PersonId) -> Self {
        self.say_more.push((device, person));
        self
    }

    /// Add a device that was removed: no other question finds it.
    pub fn add_removed_device(mut self, id: DeviceId) -> Self {
        self.removed_devices.push(id);
        self
    }

    /// Add a person who was removed: no other question finds them.
    pub fn add_removed_person(mut self, id: PersonId) -> Self {
        self.removed_people.push(id);
        self
    }

    /// Add a person's desktop.
    pub fn add_desktop(mut self, id: DeviceId, name: &str, owner: PersonId) -> Self {
        self.devices.push(DeviceEntry {
            id,
            name: name.to_owned(),
            owner: Some(owner),
            is_phone: false,
            is_desktop: true,
            is_web_app: false,
        });
        self
    }

    /// Add a person's web app.
    pub fn add_web_app(mut self, id: DeviceId, name: &str, owner: PersonId) -> Self {
        self.devices.push(DeviceEntry {
            id,
            name: name.to_owned(),
            owner: Some(owner),
            is_phone: false,
            is_desktop: false,
            is_web_app: true,
        });
        self
    }
}

impl Directory for MemoryDirectory {
    fn person_of_device(&self, device: &DeviceId) -> Option<PersonId> {
        self.devices
            .iter()
            .find(|entry| &entry.id == device)
            .and_then(|entry| entry.owner.clone())
    }

    fn is_household_device(&self, device: &DeviceId) -> bool {
        self.devices
            .iter()
            .any(|entry| &entry.id == device && entry.owner.is_none())
    }

    fn phone_of(&self, person: &PersonId) -> Option<DeviceId> {
        self.devices
            .iter()
            .find(|entry| entry.is_phone && entry.owner.as_ref() == Some(person))
            .map(|entry| entry.id.clone())
    }

    fn desktops_of(&self, person: &PersonId) -> Vec<DeviceId> {
        self.devices
            .iter()
            .filter(|entry| entry.is_desktop && entry.owner.as_ref() == Some(person))
            .map(|entry| entry.id.clone())
            .collect()
    }

    fn web_apps_of(&self, person: &PersonId) -> Vec<DeviceId> {
        self.devices
            .iter()
            .filter(|entry| entry.is_web_app && entry.owner.as_ref() == Some(person))
            .map(|entry| entry.id.clone())
            .collect()
    }

    fn admins(&self) -> Vec<PersonId> {
        self.people
            .iter()
            .filter(|entry| entry.is_admin)
            .map(|entry| entry.id.clone())
            .collect()
    }

    fn devices_of(&self, person: &PersonId) -> Vec<DeviceId> {
        self.devices
            .iter()
            .filter(|entry| entry.owner.as_ref() == Some(person))
            .map(|entry| entry.id.clone())
            .collect()
    }

    fn people(&self) -> Vec<PersonId> {
        self.people.iter().map(|entry| entry.id.clone()).collect()
    }

    fn device_is_removed(&self, device: &DeviceId) -> bool {
        self.removed_devices.contains(device)
    }

    fn person_is_removed(&self, person: &PersonId) -> bool {
        self.removed_people.contains(person)
    }

    fn person_name(&self, person: &PersonId) -> Option<String> {
        self.people
            .iter()
            .find(|entry| &entry.id == person)
            .map(|entry| entry.name.clone())
    }

    fn may_say_more(&self, device: &DeviceId, person: &PersonId) -> bool {
        self.say_more
            .iter()
            .any(|(allowed, by)| allowed == device && by == person)
    }

    fn find_person(&self, name_or_id: &str) -> Option<PersonId> {
        self.people
            .iter()
            .find(|entry| {
                entry.id.0.eq_ignore_ascii_case(name_or_id)
                    || entry.name.eq_ignore_ascii_case(name_or_id)
            })
            .map(|entry| entry.id.clone())
    }

    fn find_device(&self, name_or_id: &str) -> Option<DeviceId> {
        self.devices
            .iter()
            .find(|entry| {
                entry.id.0.eq_ignore_ascii_case(name_or_id)
                    || entry.name.eq_ignore_ascii_case(name_or_id)
            })
            .map(|entry| entry.id.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn me_and_my_devices_are_those_of_who_is_speaking() {
        let person = |name: &str| PersonId(name.to_owned());
        let device = |name: &str| DeviceId(name.to_owned());
        let directory = MemoryDirectory::new()
            .add_person(person("ada"), "Ada", true)
            .add_person(person("bob"), "Bob", false)
            .add_device(device("ada-phone"), "Pixel", Some(person("ada")), true)
            .add_desktop(device("ada-desk"), "Desk", person("ada"))
            .add_desktop(device("bob-desk"), "Tower", person("bob"))
            .add_desktop(device("bob-laptop"), "Laptop", person("bob"))
            .add_device(device("tablet"), "Kitchen", None, false);
        let says = |who: Option<&str>, on: &str, said: &str| {
            let actor = Actor {
                device: device(on),
                person: who.map(person),
                role: None,
            };
            device_meant(&directory, &actor, said).map(|found| found.0)
        };

        assert_eq!(
            says(Some("ada"), "tablet", "My phone").unwrap(),
            "ada-phone"
        );
        assert_eq!(
            says(Some("ada"), "tablet", "my computer").unwrap(),
            "ada-desk"
        );
        assert_eq!(says(None, "tablet", "this device").unwrap(), "tablet");
        assert_eq!(says(None, "tablet", "pixel").unwrap(), "ada-phone");
        // No phone, two computers, and a voice nobody knows: each is asked about.
        assert!(says(Some("bob"), "tablet", "my phone").is_err());
        assert!(says(Some("bob"), "tablet", "my computer").is_err());
        assert!(says(None, "tablet", "my phone").is_err());
        // The computer they talk through is the one they mean.
        assert_eq!(
            says(Some("bob"), "bob-laptop", "my computer").unwrap(),
            "bob-laptop"
        );

        let guest = Actor {
            device: device("tablet"),
            person: None,
            role: None,
        };
        let bob = Actor {
            person: Some(person("bob")),
            ..guest.clone()
        };
        assert_eq!(person_meant(&directory, &bob, "me").unwrap(), person("bob"));
        assert!(person_meant(&directory, &guest, "me").is_err());
        assert_eq!(
            person_meant(&directory, &guest, "ada").unwrap(),
            person("ada")
        );
    }
}
