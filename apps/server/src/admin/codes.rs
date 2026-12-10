//! Sign-in codes made without a mail. An admin makes one for any person's
//! address; a signed-in personal device makes one for its own person, to sign
//! in another device. The code works like an emailed one: ten minutes, and a
//! new one replaces the earlier one of the same source. It is entered with
//! `signin.code`. No mail is sent.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::{
    AdminRefusedReason, IssueSignInCode, IssueSignInCodeForDevice, SignInCodeIssued,
};
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::ids::Timestamp;

use super::Admin;
use super::permit::admin_only;
use crate::identity::normalize_email;
use crate::pairing::codes::{ADMIN_ISSUED, FROM_DEVICE, VALID_MS};

impl Admin {
    /// Make a code for an address and answer with it.
    /// `true` when the code was made.
    fn issue_code(&self, actor: &Actor, envelope: &Envelope, email: &str, source: &str) -> bool {
        match self.sign_in_codes.issue_numbered(email, source) {
            Some((code, _)) => {
                let valid_until = Timestamp(self.clock.now().0 + VALID_MS);
                self.reply(actor, envelope.id, &SignInCodeIssued { code, valid_until });
                true
            }
            None => {
                self.refuse(
                    actor,
                    envelope.id,
                    AdminRefusedReason::ServiceFailed,
                    Some("too many sign-in codes are waiting".to_string()),
                );
                false
            }
        }
    }

    pub(super) fn handle_codes(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            "signin.code_issue" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may make a sign-in code");
                    return Ok(true);
                }
                let Some(message) = self.decode::<IssueSignInCode>(envelope) else {
                    return Ok(true);
                };
                let email = normalize_email(&message.email);
                let known = self
                    .identity
                    .person_by_email(&email)?
                    .filter(|person| !person.removed);
                if let Some(person) = known {
                    // Signing in as another person is a change to them, noted
                    // once the code was made.
                    if self.issue_code(actor, envelope, &email, ADMIN_ISSUED) {
                        self.access_log.note(
                            actor,
                            &person.id,
                            AdminAccessKind::Change,
                            "signin.code_issue",
                        );
                    }
                } else {
                    self.refuse(actor, re, AdminRefusedReason::NotFound, None);
                }
            }
            "signin.code_for_device" => {
                if self.decode::<IssueSignInCodeForDevice>(envelope).is_none() {
                    return Ok(true);
                }
                let person = match &actor.person {
                    Some(person) => self.identity.person_by_id(person)?,
                    None => None,
                };
                match person.filter(|person| !person.removed) {
                    Some(person) => {
                        self.issue_code(actor, envelope, &person.email, FROM_DEVICE);
                    }
                    None => self.deny(actor, re, "only a person's device may make a sign-in code"),
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::permission::Role as CoreRole;
    use heem_protocol::ids::DeviceId;
    use heem_protocol::people::Role;
    use heem_protocol::permission::PermissionDenied;

    use super::*;
    use crate::admin::testing::Harness;

    #[tokio::test]
    async fn admin_code_signs_in_and_member_is_refused() {
        let harness = Harness::new();
        let identity = &harness.admin.identity;
        let ann = identity
            .create_first_admin("ann@example.org")
            .unwrap()
            .unwrap();
        let bob = identity
            .invite_person("bob@example.org", Role::Member)
            .unwrap();
        let as_actor = |person: &heem_protocol::ids::PersonId, role| Actor {
            device: DeviceId("d1".into()),
            person: Some(person.clone()),
            role: Some(role),
        };
        let admin = as_actor(&ann.id, CoreRole::Admin);
        let member = as_actor(&bob.id, CoreRole::Member);

        harness
            .send(
                &admin,
                IssueSignInCode {
                    email: " Bob@Example.org ".into(),
                },
            )
            .await;
        let issued: SignInCodeIssued = harness.next().decode().unwrap().unwrap();
        assert_eq!(issued.valid_until, Timestamp(1000 + VALID_MS));
        assert!(
            harness
                .admin
                .sign_in_codes
                .check("bob@example.org", &issued.code)
        );
        // It works once.
        assert!(
            !harness
                .admin
                .sign_in_codes
                .check("bob@example.org", &issued.code)
        );

        // An unknown address gets no code.
        harness
            .send(
                &admin,
                IssueSignInCode {
                    email: "nobody@example.org".into(),
                },
            )
            .await;
        let refused: heem_protocol::admin::AdminRefused = harness.next().decode().unwrap().unwrap();
        assert_eq!(refused.reason, AdminRefusedReason::NotFound);

        harness
            .send(
                &member,
                IssueSignInCode {
                    email: "ann@example.org".into(),
                },
            )
            .await;
        let _: PermissionDenied = harness.next().decode().unwrap().unwrap();

        // A member makes a code for their own address.
        harness.send(&member, IssueSignInCodeForDevice {}).await;
        let issued: SignInCodeIssued = harness.next().decode().unwrap().unwrap();
        assert!(
            harness
                .admin
                .sign_in_codes
                .check("bob@example.org", &issued.code)
        );
    }
}
