//! Who may use an admin message. A refusal is sent as `permission.denied`.

use heem_core::ports::PortError;
use heem_core::ports::permission::{Actor, Role};
use heem_protocol::ids::{DeviceId, PersonId};

use crate::identity::Identity;

/// Only an admin.
pub fn admin_only(actor: &Actor) -> bool {
    actor.role == Some(Role::Admin)
}

/// An admin, or the person themselves.
pub fn admin_or_self(actor: &Actor, person: &PersonId) -> bool {
    admin_only(actor) || actor.person.as_ref() == Some(person)
}

/// An admin, or the person the device belongs to.
pub fn admin_or_own_device(
    identity: &Identity,
    actor: &Actor,
    device: &DeviceId,
) -> Result<bool, PortError> {
    if admin_only(actor) {
        return Ok(true);
    }
    let Some(person) = &actor.person else {
        return Ok(false);
    };
    Ok(identity
        .device_record(device)?
        .is_some_and(|device| device.person.as_ref() == Some(person)))
}

/// An admin, or the person an active (not removed) device belongs to. A
/// member is refused for their removed device as for an unknown one.
pub fn admin_or_active_own_device(
    identity: &Identity,
    actor: &Actor,
    device: &DeviceId,
) -> Result<bool, PortError> {
    if admin_only(actor) {
        return Ok(true);
    }
    let Some(person) = &actor.person else {
        return Ok(false);
    };
    Ok(identity
        .device_record(device)?
        .is_some_and(|device| device.person.as_ref() == Some(person) && !device.revoked))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(person: &str, role: Role) -> Actor {
        Actor {
            device: DeviceId("device".into()),
            person: Some(PersonId(person.into())),
            role: Some(role),
        }
    }

    #[test]
    fn rights_split_between_admin_and_member() {
        let admin = actor("ann", Role::Admin);
        let member = actor("bob", Role::Member);
        let ann = PersonId("ann".into());
        let bob = PersonId("bob".into());
        assert!(admin_only(&admin));
        assert!(!admin_only(&member));
        assert!(admin_or_self(&admin, &bob));
        assert!(admin_or_self(&member, &bob));
        assert!(!admin_or_self(&member, &ann));
    }
}
