//! The permission check: who may do what.

use heem_core::ports::PortError;
use heem_core::ports::permission::{
    Action, Actor, Decision, Owner, PermissionCheck, Risk, Role as CheckRole,
};
use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::people::Role;

use super::Identity;

/// The areas of the household that only an admin changes. Anyone may read them.
const ADMIN_AREAS: [&str; 5] = ["settings", "people", "roles", "devices", "galleries"];

/// The permission area an event kind belongs to. A kind is `<subject>.<what
/// happened>`. The core names the subject in the singular (`setting.changed`,
/// `list.item_added`), the protected areas are plural, so the singular subjects
/// of the admin areas are mapped onto them. Any other subject is its own area.
pub fn area_of_kind(kind: &str) -> &str {
    let subject = kind.split('.').next().unwrap_or_default();
    match subject {
        "setting" => "settings",
        "person" => "people",
        "role" => "roles",
        "device" => "devices",
        "gallery" => "galleries",
        other => other,
    }
}

/// The first rules of the permission check.
///
/// An admin may do everything. A member may do everything with their own
/// things, and may read and change the household's things, except in the
/// admin areas, which are read-only for them. A guest is a member without
/// any own things.
#[derive(Clone, Copy, Debug, Default)]
pub struct Permissions;

fn deny(reason: &str) -> Decision {
    Decision::Deny {
        reason: reason.to_string(),
    }
}

#[async_trait::async_trait]
impl PermissionCheck for Permissions {
    async fn check(&self, actor: &Actor, action: &Action) -> Decision {
        if actor.role == Some(CheckRole::Admin) {
            return Decision::Allow;
        }
        match &action.owner {
            Owner::Person(owner) => {
                if actor.person.as_ref() == Some(owner) {
                    Decision::Allow
                } else if actor.person.is_none() {
                    deny("a guest may not use a person's things")
                } else {
                    deny("this belongs to another person")
                }
            }
            Owner::Household => {
                if action.verb != Risk::Read && ADMIN_AREAS.contains(&action.area.as_str()) {
                    deny(&format!("only an admin may change {}", action.area))
                } else {
                    Decision::Allow
                }
            }
        }
    }
}

impl Identity {
    /// Who a connection of this device acts as: the person and role, read now.
    pub fn actor(&self, device: &DeviceId, person: Option<&PersonId>) -> Result<Actor, PortError> {
        let person = match person {
            Some(id) => self.person_by_id(id)?.filter(|person| !person.removed),
            None => None,
        };
        Ok(Actor {
            device: device.clone(),
            role: person.as_ref().map(|person| match person.role {
                Role::Admin => CheckRole::Admin,
                Role::Member => CheckRole::Member,
            }),
            person: person.map(|person| person.id),
        })
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::*;

    fn actor(person: Option<&str>, role: Option<CheckRole>) -> Actor {
        Actor {
            device: DeviceId("device".into()),
            person: person.map(|id| PersonId(id.into())),
            role,
        }
    }

    fn action(area: &str, verb: Risk, owner: Owner) -> Action {
        Action {
            area: area.into(),
            verb,
            owner,
        }
    }

    #[test]
    fn event_kinds_map_onto_areas() {
        assert_eq!(area_of_kind("setting.changed"), "settings");
        assert_eq!(area_of_kind("device.renamed"), "devices");
        assert_eq!(area_of_kind("list.item_added"), "list");
    }

    #[test]
    fn rules_by_role() {
        let admin = actor(Some("a"), Some(CheckRole::Admin));
        let member = actor(Some("m"), Some(CheckRole::Member));
        let guest = actor(None, None);
        let own = |id: &str| Owner::Person(PersonId(id.into()));
        let cases = [
            (&admin, "lists", Risk::Change, own("m"), true),
            (&admin, "devices", Risk::Change, Owner::Household, true),
            (&member, "lists", Risk::Change, own("m"), true),
            (&member, "lists", Risk::Read, own("a"), false),
            (&member, "lists", Risk::Change, Owner::Household, true),
            (&member, "lists", Risk::Money, Owner::Household, true),
            (&member, "devices", Risk::Read, Owner::Household, true),
            (&member, "devices", Risk::Change, Owner::Household, false),
            (&member, "people", Risk::Change, Owner::Household, false),
            (&member, "settings", Risk::Change, Owner::Household, false),
            (&member, "galleries", Risk::Change, Owner::Household, false),
            (&guest, "lists", Risk::Change, Owner::Household, true),
            (&guest, "roles", Risk::Change, Owner::Household, false),
            (&guest, "lists", Risk::Read, own("m"), false),
        ];
        for (who, area, verb, owner, allowed) in cases {
            let decision = block_on(Permissions.check(who, &action(area, verb, owner.clone())));
            match (allowed, decision) {
                (true, Decision::Allow) => {}
                (false, Decision::Deny { reason }) => assert!(!reason.is_empty()),
                (allowed, decision) => {
                    panic!("{who:?} {area} {verb:?} {owner:?}: wanted {allowed}, got {decision:?}")
                }
            }
        }
    }
}
