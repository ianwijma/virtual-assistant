use std::sync::Mutex;

use crate::ports::permission::{Action, Actor, Decision, Owner, PermissionCheck, Risk, Role};

/// A [`PermissionCheck`] that allows everything, or follows the simple role rules.
///
/// Role rules: an admin may do anything. A member may act on the household and
/// on their own things. A guest, or anyone without a role, may only read.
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
        if self.allow_all || action.verb == Risk::Read {
            return Decision::Allow;
        }
        let allowed = match (actor.role, &actor.person) {
            (Some(Role::Admin), _) => true,
            (Some(Role::Member), person) => match &action.owner {
                Owner::Household => true,
                Owner::Person(owner) => person.as_ref() == Some(owner),
            },
            (None, _) => false,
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
