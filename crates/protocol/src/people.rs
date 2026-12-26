//! What an admin does with the people of the household.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::PersonId;

/// What a person may do in the household.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// May do everything.
    Admin,
    /// A person of the household.
    Member,
}

/// Device to server: invite a person by email.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct InvitePerson {
    /// The email address of the person.
    pub email: String,
    /// The role the person gets.
    pub role: Role,
}

impl Message for InvitePerson {
    const TYPE: &'static str = "people.invite";
}

/// Server to device: the person was invited.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PersonInvited {
    /// The id of the invited person.
    pub person: PersonId,
}

impl Message for PersonInvited {
    const TYPE: &'static str = "people.invited";
}

/// Device to server: the people of the household, for an admin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListPeople {}

impl Message for ListPeople {
    const TYPE: &'static str = "people.list";
}

/// One person of the household, as an admin sees them in the list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct ListedPerson {
    /// The id of the person.
    pub person: PersonId,
    /// The email address of the person.
    pub email: String,
    /// The name of the person. Absent when no name is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// What the person may do.
    pub role: Role,
}

/// Device to server: every member of the household, with name, accent and
/// whether they have a photo. Open to any signed-in device, personal or
/// household.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct HouseholdPeopleRead {}

impl Message for HouseholdPeopleRead {
    const TYPE: &'static str = "people.household_read";
}

/// One member of the household, as any signed-in device sees them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct HouseholdMember {
    /// The id of the person.
    pub person: PersonId,
    /// The name of the person. Absent when no name is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// The value of the person's `accent` setting. Absent when not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub accent: Option<serde_json::Value>,
    /// Whether the person has a photo.
    pub has_photo: bool,
}

/// Server to device: the members of the household who are not removed,
/// oldest first. Answers `people.household_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct HouseholdPeople {
    /// The members, oldest first.
    pub people: Vec<HouseholdMember>,
}

impl Message for HouseholdPeople {
    const TYPE: &'static str = "people.household";
}

/// Server to device: the people of the household who are not removed. Answers
/// `people.list`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct PeopleListed {
    /// The people, oldest first.
    pub people: Vec<ListedPerson>,
}

impl Message for PeopleListed {
    const TYPE: &'static str = "people.listed";
}
