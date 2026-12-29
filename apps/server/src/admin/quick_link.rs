//! The quick link: a signed-in device makes a one-time link that opens the
//! admin panel in a browser, signed in as the same person. Only the hash of
//! the token is stored. The link works once and for two minutes. The browser
//! sends the token as `signin.link` before it is signed in; the connection
//! calls [`Admin::redeem_admin_link`] and treats the answer like an accepted
//! code.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::{
    AdminLinkCreated, AdminLinkRead, AdminRefusedReason, CreateAdminLink, ReadAdminLink,
};
use heem_protocol::ids::{Credential, PersonId, Timestamp};
use rusqlite::{OptionalExtension, params};

use super::Admin;
use crate::identity::secrets::{hash_credential, new_credential};

/// How long a link works: 2 minutes.
pub const LINK_VALID_MS: i64 = 2 * 60 * 1000;

impl Admin {
    pub(super) fn handle_quick_link(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        if self.decode::<CreateAdminLink>(envelope).is_none() {
            return Ok(true);
        }
        let Some(person) = &actor.person else {
            self.deny(actor, re, "only a person's device may make a link");
            return Ok(true);
        };
        let Some(host) = self.registry.host_of_device(&actor.device) else {
            self.refuse(
                actor,
                re,
                AdminRefusedReason::ServiceFailed,
                Some("the address this device connected to is not known".to_string()),
            );
            return Ok(true);
        };
        let token = new_credential();
        let hash = hash_credential(&token);
        let now = self.clock.now().0;
        let valid_until = now + LINK_VALID_MS;
        self.database.with(|c| {
            c.execute("DELETE FROM admin_links WHERE valid_until < ?1", [now])?;
            c.execute(
                "INSERT INTO admin_links
                     (link_token_hash, person_id, issued_by_device, issued_at, valid_until)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![hash, person.0, actor.device.0, now, valid_until],
            )
        })?;
        self.reply(
            actor,
            re,
            &AdminLinkCreated {
                // After the `#`: a browser sends that part to nobody, so the
                // token is in no request log.
                url: format!("https://{host}/#admin_link={}", token.0),
                valid_until: Timestamp(valid_until),
            },
        );
        Ok(true)
    }

    /// Say who a link is for, to a browser that is signed in already. The link stays
    /// good: the person decides whether to use it.
    pub(super) fn handle_read_link(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        let Some(message) = self.decode::<ReadAdminLink>(envelope) else {
            return Ok(true);
        };
        let hash = hash_credential(&Credential(message.link_token));
        let now = self.clock.now().0;
        let link_person = self.database.with(|c| {
            c.query_row(
                "SELECT person_id FROM admin_links \
                 WHERE link_token_hash = ?1 AND valid_until >= ?2",
                params![hash, now],
                |row| row.get(0).map(PersonId),
            )
            .optional()
        })?;
        let (Some(link_person), Some(signed_in)) = (link_person, &actor.person) else {
            self.refuse(actor, re, AdminRefusedReason::NotFound, None);
            return Ok(true);
        };
        self.reply(
            actor,
            re,
            &AdminLinkRead {
                is_for_signed_in_person: link_person == *signed_in,
                link_person_name: self.name_or_email(&link_person)?,
                signed_in_person_name: self.name_or_email(signed_in)?,
            },
        );
        Ok(true)
    }

    fn name_or_email(&self, person: &PersonId) -> Result<String, PortError> {
        if let Some(name) = self.identity.person_name(person)? {
            return Ok(name);
        }
        let found = self.identity.person_by_id(person)?;
        Ok(found.map(|person| person.email).unwrap_or_default())
    }

    /// Use a link's token. The link is deleted, so it works once. Gives the
    /// email address of the person it signs in, or `None` when the token is
    /// unknown, used, expired, or its person was removed.
    pub fn redeem_admin_link(&self, token: &str) -> Result<Option<String>, PortError> {
        let hash = hash_credential(&Credential(token.to_string()));
        let now = self.clock.now().0;
        let person_id: Option<String> = self.database.with(|c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM admin_links WHERE valid_until < ?1", [now])?;
            let person_id: Option<String> = tx
                .query_row(
                    "SELECT person_id FROM admin_links WHERE link_token_hash = ?1",
                    [&hash],
                    |row| row.get(0),
                )
                .optional()?;
            tx.execute(
                "DELETE FROM admin_links WHERE link_token_hash = ?1",
                [&hash],
            )?;
            tx.commit()?;
            Ok(person_id)
        })?;
        let Some(person_id) = person_id else {
            return Ok(None);
        };
        Ok(self
            .identity
            .person_by_id(&PersonId(person_id))?
            .filter(|person| !person.removed)
            .map(|person| person.email))
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::permission::Role as CoreRole;
    use heem_protocol::ids::DeviceId;
    use heem_protocol::people::Role;
    use heem_protocol::session::Capabilities;
    use heem_protocol::signin::DeviceKind;

    use super::*;
    use crate::admin::testing::Harness;
    use crate::identity::NewDevice;

    #[tokio::test]
    async fn link_works_once_and_not_after_its_time() {
        let harness = Harness::new();
        let identity = &harness.admin.identity;
        identity.create_first_admin("ann@example.org").unwrap();
        let bob = identity
            .invite_person("bob@example.org", Role::Member)
            .unwrap();
        identity
            .register_device(NewDevice {
                id: DeviceId("d1".into()),
                kind: DeviceKind::Personal,
                person: Some(bob.id.clone()),
                name: "phone".into(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap();
        let member = Actor {
            device: DeviceId("d1".into()),
            person: Some(bob.id.clone()),
            role: Some(CoreRole::Member),
        };

        harness.send(&member, CreateAdminLink {}).await;
        let created: AdminLinkCreated = harness.next().decode().unwrap().unwrap();
        assert_eq!(created.valid_until, Timestamp(1000 + LINK_VALID_MS));
        let token = created
            .url
            .strip_prefix("https://heem.local/#admin_link=")
            .unwrap()
            .to_string();

        // A browser of somebody else is told who it is for, and it stays good.
        let read = || ReadAdminLink {
            link_token: token.clone(),
        };
        harness.send(&harness.as_admin, read()).await;
        let told: AdminLinkRead = harness.next().decode().unwrap().unwrap();
        assert!(!told.is_for_signed_in_person);
        assert_eq!(told.link_person_name, "bob@example.org");
        harness.send(&member, read()).await;
        let told: AdminLinkRead = harness.next().decode().unwrap().unwrap();
        assert!(told.is_for_signed_in_person);

        assert_eq!(
            harness.admin.redeem_admin_link(&token).unwrap().as_deref(),
            Some("bob@example.org")
        );
        assert_eq!(harness.admin.redeem_admin_link(&token).unwrap(), None);

        // A link past its time is refused.
        harness.send(&member, CreateAdminLink {}).await;
        let created: AdminLinkCreated = harness.next().decode().unwrap().unwrap();
        let token = created.url.rsplit('=').next().unwrap().to_string();
        harness.clock.advance(LINK_VALID_MS as u64 + 1);
        assert_eq!(harness.admin.redeem_admin_link(&token).unwrap(), None);
        assert_eq!(harness.admin.redeem_admin_link("nonsense").unwrap(), None);
    }
}
