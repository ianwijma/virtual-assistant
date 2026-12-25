//! The vault messages of the admin panel. Admins only. No reply carries a
//! secret's value.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::{
    AdminRefusedReason, ListSecretNames, RemoveSecret, SecretNames, SecretRemoved, SecretSaved,
    SetSecret,
};

use super::Admin;
use super::permit::admin_only;
use crate::feedback::is_github_token_of_another;

impl Admin {
    pub(super) fn handle_vault(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        if !admin_only(actor) {
            self.deny(actor, envelope.id, "only an admin may use the vault");
            return Ok(true);
        }
        let re = envelope.id;
        // The GitHub token of another admin: it may be replaced here, and nothing else.
        let person = actor.person.as_ref().map(|person| person.0.as_str());
        let is_of_another = |secret_name: &str| is_github_token_of_another(secret_name, person);
        match envelope.kind.as_str() {
            "vault.list_names" => {
                if self.decode::<ListSecretNames>(envelope).is_some() {
                    let secret_names = self.vault.names();
                    self.reply(actor, re, &SecretNames { secret_names });
                }
            }
            "vault.set" => {
                if let Some(message) = self.decode::<SetSecret>(envelope) {
                    if message.secret_name.trim().is_empty() {
                        self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
                    } else if is_of_another(&message.secret_name)
                        && self.vault.get(&message.secret_name).is_none()
                    {
                        self.deny(actor, re, "a GitHub token is added by the admin it is for");
                    } else {
                        match self.vault.set(&message.secret_name, &message.secret_value) {
                            Ok(()) => self.reply(actor, re, &SecretSaved {}),
                            Err(error) => self.refuse(
                                actor,
                                re,
                                AdminRefusedReason::ServiceFailed,
                                Some(error.to_string()),
                            ),
                        }
                    }
                }
            }
            "vault.remove" => {
                if let Some(message) = self.decode::<RemoveSecret>(envelope) {
                    if is_of_another(&message.secret_name) {
                        self.deny(
                            actor,
                            re,
                            "a GitHub token is removed by the admin it belongs to",
                        );
                        return Ok(true);
                    }
                    match self.vault.remove(&message.secret_name) {
                        Ok(was_stored) => self.reply(actor, re, &SecretRemoved { was_stored }),
                        Err(error) => self.refuse(
                            actor,
                            re,
                            AdminRefusedReason::ServiceFailed,
                            Some(error.to_string()),
                        ),
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::admin::{ListSecretNames, RemoveSecret, SetSecret};

    use super::super::testing::Harness;

    #[tokio::test]
    async fn the_github_token_of_another_admin_is_replaced_but_not_added_or_removed() {
        let harness = Harness::new();
        let vault = &harness.admin.vault;
        let theirs = || "github_token_cas".to_string();
        let set = || SetSecret {
            secret_name: theirs(),
            secret_value: "new".into(),
        };
        harness.send(&harness.as_admin, set()).await;
        assert_eq!(harness.next().kind, "permission.denied");
        assert_eq!(vault.get(&theirs()), None);

        vault.set(&theirs(), "old").unwrap();
        harness.send(&harness.as_admin, set()).await;
        assert_eq!(harness.next().kind, "vault.saved");
        assert_eq!(vault.get(&theirs()).as_deref(), Some("new"));

        let remove = |secret_name: String| RemoveSecret { secret_name };
        harness.send(&harness.as_admin, remove(theirs())).await;
        assert_eq!(harness.next().kind, "permission.denied");
        assert!(vault.get(&theirs()).is_some());

        // Their own is removed as any secret.
        vault.set("github_token_ann", "own").unwrap();
        let own = remove("github_token_ann".into());
        harness.send(&harness.as_admin, own).await;
        assert_eq!(harness.next().kind, "vault.removed");
    }

    #[tokio::test]
    async fn a_stored_secret_is_listed_by_name_and_its_value_is_never_sent() {
        let harness = Harness::new();
        let set = || SetSecret {
            secret_name: "openrouter_key".into(),
            secret_value: "sk-very-secret".into(),
        };
        harness.send(&harness.as_member, set()).await;
        assert_eq!(harness.next().kind, "permission.denied");
        assert!(harness.admin.vault.names().is_empty());

        harness.send(&harness.as_admin, set()).await;
        let saved = harness.next();
        harness.send(&harness.as_admin, ListSecretNames {}).await;
        let listed = harness.next();
        assert_eq!(listed.body["secret_names"][0], "openrouter_key");
        for reply in [saved, listed] {
            assert!(!reply.to_json().unwrap().contains("sk-very-secret"));
        }
    }
}
