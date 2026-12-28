//! What an assistant is told of who talks to it, and where (decision 2443). The one place
//! for it: something more that the server knows of a person becomes a field of
//! [`WhoTalks`] and a sentence in [`WhoTalks::section`].

use heem_core::ports::PortError;
use heem_protocol::ids::{DeviceId, PersonId};

use crate::identity::Identity;

// The wording is in docs/design/technical/harness/core.md.
const WHO_HEADING: &str = "Who you are talking to:";
const NAME_NOT_SET: &str = "They are a member of this household. Their name is not set.";
const OWN_DEVICE: &str = "They are signed in, and this is their own device.";
const NOT_CERTAIN: &str =
    "It is not certain who is speaking now. Ask for their name when it matters.";
const NOT_KNOWN: &str = "You do not know who this is. They have the rights of a guest.";

/// Who a turn is from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Talker {
    /// It is certain that this member of the household talks.
    Member {
        /// Their name, when one is set.
        person_name: Option<String>,
        /// The device is their own, and not one of the household.
        is_own_device: bool,
    },
    /// The turn runs for a member, and another voice may have spoken it.
    NotCertain,
    /// A guest, or somebody who typed on a device of the household.
    NotKnown,
}

/// What the server knows of who talks, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WhoTalks {
    /// Who it is.
    pub talker: Talker,
    /// The room the device is in, when it is in one.
    pub room_name: Option<String>,
}

impl WhoTalks {
    /// What is known of this turn's person and device, read now. What cannot be read is
    /// left out.
    pub fn read(
        identity: &Identity,
        device: &DeviceId,
        person: Option<&PersonId>,
        speaker_is_known: bool,
    ) -> Self {
        let device = or_nothing(identity.device_by_id(device));
        let talker = match person {
            None => Talker::NotKnown,
            Some(_) if !speaker_is_known => Talker::NotCertain,
            Some(person) => Talker::Member {
                person_name: or_nothing(identity.person_name(person)),
                is_own_device: device
                    .as_ref()
                    .is_some_and(|device| device.person.as_ref() == Some(person)),
            },
        };
        Self {
            talker,
            room_name: device.and_then(|device| device.room),
        }
    }

    /// The part of the model's instructions that says it.
    pub fn section(&self) -> String {
        let mut sentences = Vec::new();
        match &self.talker {
            Talker::Member {
                person_name,
                is_own_device,
            } => {
                sentences.push(match person_name {
                    Some(name) => format!("They are {name}, a member of this household."),
                    None => NAME_NOT_SET.to_string(),
                });
                if *is_own_device {
                    sentences.push(OWN_DEVICE.to_string());
                }
            }
            Talker::NotCertain => sentences.push(NOT_CERTAIN.to_string()),
            Talker::NotKnown => sentences.push(NOT_KNOWN.to_string()),
        }
        if let Some(room_name) = &self.room_name {
            sentences.push(format!("The device is in this room: {room_name}."));
        }
        let mut section = WHO_HEADING.to_string();
        for sentence in sentences {
            section.push_str("\n- ");
            section.push_str(&sentence);
        }
        section
    }
}

fn or_nothing<T>(read: Result<Option<T>, PortError>) -> Option<T> {
    read.unwrap_or_else(|error| {
        tracing::warn!(%error, "cannot read who talks to an assistant");
        None
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use heem_core::fakes::FakeClock;
    use heem_protocol::ids::Timestamp;

    use super::*;
    use crate::db::Database;

    #[test]
    fn a_member_is_named_only_when_it_is_certain_who_talks() {
        let database = Database::open_in_memory().unwrap();
        database
            .with(|c| {
                c.execute_batch(
                    "INSERT INTO people (person_id, email, role, invited_at)
                     VALUES ('ana', 'ana@example.org', 'member', 1);
                     INSERT INTO devices (device_id, device_kind, person_id, device_name,
                         capabilities_json, credential_hash, registered_at)
                     VALUES ('laptop', 'personal', 'ana', 'Laptop', '{}', 'laptop', 0),
                            ('tablet', 'household', NULL, 'Tablet', '{}', 'tablet', 0);",
                )
            })
            .unwrap();
        let identity = Identity::new(database, Arc::new(FakeClock::new(Timestamp(1))));
        let ana = PersonId("ana".to_string());
        let tablet = DeviceId("tablet".to_string());
        identity.set_device_room(&tablet, Some("Kitchen")).unwrap();
        let section = |device: &str, person: Option<&PersonId>, certain: bool| {
            WhoTalks::read(&identity, &DeviceId(device.to_string()), person, certain).section()
        };

        assert_eq!(
            section("laptop", Some(&ana), true),
            "Who you are talking to:\n\
             - They are a member of this household. Their name is not set.\n\
             - They are signed in, and this is their own device."
        );
        identity.set_person_name(&ana, "Ana").unwrap();
        assert_eq!(
            section("tablet", Some(&ana), true),
            "Who you are talking to:\n\
             - They are Ana, a member of this household.\n\
             - The device is in this room: Kitchen."
        );
        for person in [Some(&ana), None] {
            assert!(!section("tablet", person, false).contains("Ana"));
        }
    }
}
