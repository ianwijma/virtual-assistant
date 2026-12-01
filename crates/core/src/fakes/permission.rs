use std::sync::Mutex;

use crate::ports::permission::{Action, Actor, Decision, Owner, PermissionCheck, Risk, Role};

/// A [`PermissionCheck`] that allows everything, or follows the simple role rules.
///
/// Role rules: anyone may read household things. A thing owned by a person may be
/// read by that person and by an admin. A guest reads household things only. Other actions: an admin may do
/// anything, a member may act on the household and on their own things, and a
/// guest, or anyone without a role, may do nothing.
pub struct FakePermissionCheck {
    allow_all: bool,
    checks: Mutex<Vec<(Actor, Action)>>,
}

impl FakePermissionCheck {
    /// Allows every action.
    pub fn allow_all() -> Self {
        Self {
            allow_all: true,
            checks: Mutex::new(Vec::new()),
        }
    }

    /// Follows the role rules.
    pub fn by_role() -> Self {
        Self {
            allow_all: false,
            checks: Mutex::new(Vec::new()),
        }
    }

    /// Every check made so far, in order.
    pub fn checks(&self) -> Vec<(Actor, Action)> {
        self.checks.lock().unwrap().clone()
    }
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl PermissionCheck for FakePermissionCheck {
    async fn check(&self, actor: &Actor, action: &Action) -> Decision {
        self.checks
            .lock()
            .unwrap()
            .push((actor.clone(), action.clone()));
        if self.allow_all {
            return Decision::Allow;
        }
        let allowed = if action.verb == Risk::Read {
            match (&action.owner, actor.role) {
                (Owner::Household, _) => true,
                // An admin may read another person's data. The check is logged.
                (Owner::Person(_), Some(Role::Admin)) => true,
                (Owner::Person(owner), Some(Role::Member)) => actor.person.as_ref() == Some(owner),
                (Owner::Person(_), None) => false,
            }
        } else {
            match (actor.role, &actor.person) {
                (Some(Role::Admin), _) => true,
                (Some(Role::Member), person) => match &action.owner {
                    Owner::Household => true,
                    Owner::Person(owner) => person.as_ref() == Some(owner),
                },
                (None, _) => false,
            }
        };
        if allowed {
            Decision::Allow
        } else {
            Decision::Deny {
                reason: "not allowed".to_string(),
            }
        }
    }
}
