//! The permission check. A named part of the server (S2) fills it in.

use heem_protocol::ids::{DeviceId, PersonId};

use super::{SendOutsideWasm, SyncOutsideWasm};

/// What a person may do in the household.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Manages the household.
    Admin,
    /// An ordinary member.
    Member,
}

/// Who is acting. No person means a guest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    /// The device.
    pub device: DeviceId,
    /// The person, when known.
    pub person: Option<PersonId>,
    /// The person's role, when known.
    pub role: Option<Role>,
}

/// How risky an action is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    /// Only reads.
    Read,
    /// Changes something.
    Change,
    /// Sends a message.
    Message,
    /// Spends money.
    Money,
    /// Touches security.
    Security,
}

/// Who owns the thing an action is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    /// One person.
    Person(PersonId),
    /// The household.
    Household,
}

/// What is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Action {
    /// The area, for example `lists`.
    pub area: String,
    /// How risky the action is.
    pub verb: Risk,
    /// Who owns the thing.
    pub owner: Owner,
}

/// The answer of the check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Go ahead.
    Allow,
    /// Not allowed.
    Deny {
        /// Why, in one line.
        reason: String,
    },
}

/// Checks whether an actor may do an action.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait PermissionCheck: SendOutsideWasm + SyncOutsideWasm {
    /// Decide whether `actor` may do `action`.
    async fn check(&self, actor: &Actor, action: &Action) -> Decision;
}
