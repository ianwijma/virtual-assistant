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
