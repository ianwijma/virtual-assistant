//! The people messages of the admin panel. A person reads their own record;
//! the rest is for admins. Removing a person marks them removed and closes
//! their devices' open connections. Their devices are not revoked, and a
//! removed person's devices are refused while removed (see
//! `identity/devices.rs`), so a restore brings everything back, except the
//! GitHub token of an admin: that is deleted with the removal, or with the role.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::{
    AdminRefusedReason, GetPerson, ListRemovedPeople, PersonChanged, PersonFound, PersonRecord,
    RemovePerson, RemovedPeopleListed, RestorePerson, SetPersonName, SetPersonRole,
};
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::ids::PersonId;
use heem_protocol::people::Role;

use super::Admin;
use super::permit::{admin_only, admin_or_self};
use crate::identity::{LONGEST_NAME, Person, PersonChange, name_fits};

impl Admin {
    fn person_record(&self, person: Person) -> Result<PersonRecord, PortError> {
        Ok(PersonRecord {
            has_photo: self.has_photo(&person.id)?,
            devices: self.identity.devices_of_person(&person.id)?,
            name: self.identity.person_name(&person.id)?,
            known_things_count: self.about_people.count(&person.id)?,
            person: person.id,
            email: person.email,
            role: person.role,
            removed: person.removed,
        })
    }

    /// Answer a change: the new record, or the reason it was refused.
    fn reply_person_change(
        &self,
        actor: &Actor,
        envelope: &Envelope,
        change: PersonChange,
    ) -> Result<(), PortError> {
        match change {
            PersonChange::Changed(person) => {
                let changed_person = person.id.clone();
                let is_admin = person.role == Role::Admin && !person.removed;
                let person = self.person_record(person)?;
                self.registry.people_changed();
                self.access_log.note(
                    actor,
                    &changed_person,
                    AdminAccessKind::Change,
                    &envelope.kind,
                );
                // Only an admin has a GitHub token here, and nobody else could
                // remove it. The change itself is made, so a failure is told.
                if !is_admin && let Err(error) = self.feedback.forget_github_token(&changed_person)
                {
                    self.refuse(
                        actor,
                        envelope.id,
                        AdminRefusedReason::ServiceFailed,
                        Some(format!("their GitHub token is still stored: {error}")),
                    );
                    return Ok(());
                }
                self.reply(actor, envelope.id, &PersonChanged { person });
            }
            PersonChange::NotFound => {
                self.refuse(actor, envelope.id, AdminRefusedReason::NotFound, None)
            }
            PersonChange::LastAdmin => {
                self.refuse(actor, envelope.id, AdminRefusedReason::LastAdmin, None)
            }
        }
        Ok(())
    }

    pub(super) fn handle_people(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            "people.get" => {
                let Some(message) = self.decode::<GetPerson>(envelope) else {
                    return Ok(true);
                };
                if !admin_or_self(actor, &message.person) {
                    self.deny(actor, re, "you may only read your own record");
                    return Ok(true);
                }
                match self.identity.person_by_id(&message.person)? {
                    Some(person) => {
                        self.access_log.note(
                            actor,
                            &person.id,
                            AdminAccessKind::Read,
                            "people.get",
                        );
                        let person = self.person_record(person)?;
                        self.reply(actor, re, &PersonFound { person });
                    }
                    None => self.refuse(actor, re, AdminRefusedReason::NotFound, None),
                }
            }
            "people.list_removed" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may list removed people");
                    return Ok(true);
                }
                if self.decode::<ListRemovedPeople>(envelope).is_some() {
                    let removed = self.identity.list_removed_people()?;
                    // One entry per other person shown.
                    for person in &removed {
                        self.access_log.note(
                            actor,
                            &person.id,
                            AdminAccessKind::Read,
                            "people.list_removed",
                        );
                    }
                    let people = removed
                        .into_iter()
                        .map(|person| self.person_record(person))
                        .collect::<Result<Vec<_>, _>>()?;
                    self.reply(actor, re, &RemovedPeopleListed { people });
                }
            }
            "people.set_role" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may change a role");
                    return Ok(true);
                }
                if let Some(message) = self.decode::<SetPersonRole>(envelope) {
                    let change = self
                        .identity
                        .set_person_role(&message.person, message.role)?;
                    self.reply_person_change(actor, envelope, change)?;
                }
            }
            "people.set_name" => {
                let Some(message) = self.decode::<SetPersonName>(envelope) else {
                    return Ok(true);
                };
                // A person changes their own page; an admin anyone's.
                if !admin_or_self(actor, &message.person) {
                    self.deny(actor, re, "you may only change your own name");
                    return Ok(true);
                }
                if !name_fits(&message.name) {
                    self.refuse(
                        actor,
                        re,
                        AdminRefusedReason::InvalidValue,
                        Some(format!(
                            "a name has at most {LONGEST_NAME} characters, on one line"
                        )),
                    );
                    return Ok(true);
                }
                let change = self
                    .identity
                    .set_person_name(&message.person, &message.name)?;
                self.reply_person_change(actor, envelope, change)?;
            }
            "people.remove" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may remove a person");
                    return Ok(true);
                }
                if let Some(message) = self.decode::<RemovePerson>(envelope) {
                    if actor.person.as_ref() == Some(&message.person) {
                        self.refuse(actor, re, AdminRefusedReason::NotToYourself, None);
                        return Ok(true);
                    }
                    let change = self.identity.remove_person(&message.person)?;
                    if matches!(change, PersonChange::Changed(_)) {
                        // First: their devices take and send nothing more.
                        self.end_sign_ins_of(&message.person)?;
                        self.end_conversations_of(&message.person);
                        // Household devices lose the text they still show of them.
                        self.settings.tell_say_more(&message.person);
                        // What they shared goes off the others' devices now.
                        if let Some(lists) = self.lists.get() {
                            lists.take_back_notices();
                        }
                        self.registry.wake_all();
                        // No reply of theirs waits for a device any longer.
                        if let Some(notifications) = self.notifications.get() {
                            notifications
                                .person_removed(&self.identity.devices_of_person(&message.person)?);
                        }
                    }
                    self.reply_person_change(actor, envelope, change)?;
                }
            }
            "people.restore" => {
                if !admin_only(actor) {
                    self.deny(actor, re, "only an admin may restore a person");
                    return Ok(true);
                }
                if let Some(message) = self.decode::<RestorePerson>(envelope) {
                    let change = self.identity.restore_person(&message.person)?;
                    if matches!(change, PersonChange::Changed(_)) {
                        self.settings.tell_say_more(&message.person);
                        // What they shared comes back on the others' devices.
                        self.registry.wake_all();
                    }
                    self.reply_person_change(actor, envelope, change)?;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// End every spoken conversation of a person, also on the devices of the household.
    /// Such a device connects again by itself, with nothing of the person.
    fn end_conversations_of(&self, person: &PersonId) {
        let Some(summoner) = self.summoner.get() else {
            return;
        };
        let devices = summoner.lock().unwrap().on_person_removed(person);
        for device in devices {
            self.registry.close_device(&device);
        }
    }

    /// End the open connections of every device of a person who was removed.
    fn end_sign_ins_of(&self, person: &PersonId) -> Result<(), PortError> {
        for device in self.identity.devices_of_person(person)? {
            self.registry.end_sign_in(&device, None);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::http::StatusCode;
    use heem_core::ports::permission::{Actor, Role as CoreRole};
    use heem_protocol::admin::AdminRefused;
    use heem_protocol::ids::{AssistantId, DeviceId};
    use heem_protocol::permission::PermissionDenied;
    use heem_protocol::session::Capabilities;
    use heem_protocol::signin::DeviceKind;

    use super::*;
    use crate::admin::testing::Harness;
    use crate::connection::Command;
    use crate::identity::NewDevice;
    use crate::summoning::{
        HeardBest, Speaker, Summoner, SummoningLog, SummoningLogEntry, SummoningSettings,
    };

    struct World {
        harness: Harness,
        ann: Person,
        bob: Person,
        /// Bob's device credential. Bob's device is `d1`, the connected one.
        bob_credential: String,
    }

    fn actor_of(person: &Person, role: CoreRole) -> Actor {
        Actor {
            device: DeviceId("d1".into()),
            person: Some(person.id.clone()),
            role: Some(role),
        }
    }

    fn world() -> World {
        let harness = Harness::new();
        let identity = &harness.admin.identity;
        let ann = identity
            .create_first_admin("ann@example.org")
            .unwrap()
            .unwrap();
        let bob = identity
            .invite_person("bob@example.org", Role::Member)
            .unwrap();
        let credential = identity
            .register_device(NewDevice {
                id: DeviceId("d1".into()),
                kind: DeviceKind::Personal,
                person: Some(bob.id.clone()),
                name: "phone".into(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap();
        World {
            harness,
            ann,
            bob,
            bob_credential: credential.0,
        }
    }

    #[tokio::test]
    async fn remove_closes_and_blocks_and_restore_brings_back() {
        let w = world();
        let admin = actor_of(&w.ann, CoreRole::Admin);
        let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let heard = told.clone();
        let registry = &w.harness.admin.registry;
        let ended = registry.replaced_signal(w.harness.connection);
        let ended_by_then = ended.clone();
        w.harness.admin.settings.on_say_more_written(move |person| {
            // Before anything else is done about them.
            assert!(*ended_by_then.borrow());
            heard.lock().unwrap().push(person.clone());
        });
        assert!(!*ended.borrow());
        w.harness
            .send(
                &admin,
                RemovePerson {
                    person: w.bob.id.clone(),
                },
            )
            .await;
        // What household devices show of Bob is looked at again.
        assert_eq!(*told.lock().unwrap(), std::slice::from_ref(&w.bob.id));
        // The device's connection has ended for the server.
        assert!(*ended.borrow());
        let changed: PersonChanged = w.harness.next().decode().unwrap().unwrap();
        assert!(changed.person.removed);
        assert_eq!(changed.person.devices, vec![DeviceId("d1".into())]);
        // The device is refused while the person is removed.
        let credential = heem_protocol::ids::Credential(w.bob_credential.clone());
        let identity = &w.harness.admin.identity;
        assert!(
            identity
                .device_by_credential(&credential)
                .unwrap()
                .is_none()
        );
        w.harness.send(&admin, ListRemovedPeople {}).await;
        let listed: RemovedPeopleListed = w.harness.next().decode().unwrap().unwrap();
        assert_eq!(listed.people.len(), 1);

        w.harness
            .send(
                &admin,
                RestorePerson {
                    person: w.bob.id.clone(),
                },
            )
            .await;
        let changed: PersonChanged = w.harness.next().decode().unwrap().unwrap();
        assert!(!changed.person.removed);
        assert!(
            identity
                .device_by_credential(&credential)
                .unwrap()
                .is_some()
        );
    }

    /// Writes nothing.
    struct NoLog;

    impl SummoningLog for NoLog {
        fn record(&self, _entry: SummoningLogEntry) {}
    }

    #[tokio::test]
    async fn removing_a_person_closes_the_household_device_they_speak_on() {
        let w = world();
        let admin = &w.harness.admin;
        let tablet = DeviceId("tablet".into());
        let (commands, mut told) = tokio::sync::mpsc::unbounded_channel();
        let connection = admin.registry.register(commands);
        admin.registry.set_device(connection, tablet.clone());
        let summoner = Arc::new(Mutex::new(Summoner::new(
            SummoningSettings::default(),
            admin.clock.clone(),
            Arc::new(NoLog),
            Box::new(HeardBest),
        )));
        admin.set_summoner(summoner.clone());
        let bob = w.bob.id.clone();
        summoner.lock().unwrap().on_typed(
            &tablet,
            AssistantId("heem".into()),
            Speaker::Person(bob.clone()),
        );

        let ann = actor_of(&w.ann, CoreRole::Admin);
        w.harness.send(&ann, RemovePerson { person: bob }).await;
        assert!(matches!(told.try_recv(), Ok(Command::Close)));
        assert_eq!(summoner.lock().unwrap().speaker(&tablet), None);
    }

    /// Bob, an admin with a GitHub token.
    fn bob_with_a_token(w: &World) -> String {
        w.harness
            .admin
            .identity
            .set_person_role(&w.bob.id, Role::Admin)
            .unwrap();
        let name = crate::feedback::github_token_secret_name(&w.bob.id.0);
        w.harness.admin.vault.set(&name, "ghp_bob").unwrap();
        name
    }

    #[tokio::test]
    async fn an_admin_who_becomes_a_member_loses_their_github_token() {
        let w = world();
        let ann = actor_of(&w.ann, CoreRole::Admin);
        let token_name = bob_with_a_token(&w);
        let role = |role| SetPersonRole {
            person: w.bob.id.clone(),
            role,
        };
        let vault = &w.harness.admin.vault;
        w.harness.send(&ann, role(Role::Admin)).await;
        assert_eq!(w.harness.next().kind, "people.changed");
        assert!(vault.get(&token_name).is_some());
        w.harness.send(&ann, role(Role::Member)).await;
        assert_eq!(w.harness.next().kind, "people.changed");
        assert_eq!(vault.get(&token_name), None);

        // A save that was still waiting for GitHub stores nothing any more.
        let late = actor_of(&w.bob, CoreRole::Admin);
        let saved = w.harness.admin.feedback.set_github_token(&late, "ghp_late");
        assert!(saved.await.is_err());
        assert_eq!(vault.get(&token_name), None);
    }

    #[tokio::test]
    async fn a_removed_admin_loses_their_github_token() {
        let w = world();
        let ann = actor_of(&w.ann, CoreRole::Admin);
        let token_name = bob_with_a_token(&w);
        let person = w.bob.id.clone();
        w.harness.send(&ann, RemovePerson { person }).await;
        assert_eq!(w.harness.next().kind, "people.changed");
        assert_eq!(w.harness.admin.vault.get(&token_name), None);
    }

    #[tokio::test]
    async fn an_admin_sets_a_name_and_a_blank_name_clears_it() {
        let w = world();
        let admin = actor_of(&w.ann, CoreRole::Admin);
        w.harness
            .send(
                &admin,
                SetPersonName {
                    person: w.bob.id.clone(),
                    name: "  Bob  ".into(),
                },
            )
            .await;
        let changed: PersonChanged = w.harness.next().decode().unwrap().unwrap();
        assert_eq!(changed.person.name.as_deref(), Some("Bob"));
        let identity = &w.harness.admin.identity;
        assert_eq!(
            identity.person_name(&w.bob.id).unwrap().as_deref(),
            Some("Bob")
        );
        w.harness
            .send(
                &admin,
                SetPersonName {
                    person: w.bob.id.clone(),
                    name: " ".into(),
                },
            )
            .await;
        let changed: PersonChanged = w.harness.next().decode().unwrap().unwrap();
        assert_eq!(changed.person.name, None);
        assert_eq!(identity.person_name(&w.bob.id).unwrap(), None);

        // The longest name fits, letters counted; more, or a second line, is refused.
        for (name, fits) in [
            ("é".repeat(80), true),
            ("a".repeat(81), false),
            ("Bob\nAdmin".to_string(), false),
        ] {
            w.harness
                .send(
                    &admin,
                    SetPersonName {
                        person: w.bob.id.clone(),
                        name: name.clone(),
                    },
                )
                .await;
            let answer = w.harness.next();
            assert_eq!(answer.kind == "people.changed", fits, "{name}");
            if !fits {
                let refused: AdminRefused = answer.decode().unwrap().unwrap();
                assert_eq!(refused.reason, AdminRefusedReason::InvalidValue);
            }
        }
        assert_eq!(
            identity.person_name(&w.bob.id).unwrap(),
            Some("é".repeat(80))
        );
    }

    #[tokio::test]
    async fn last_admin_cannot_be_demoted_or_removed() {
        let w = world();
        let admin = actor_of(&w.ann, CoreRole::Admin);
        w.harness
            .send(
                &admin,
                SetPersonRole {
                    person: w.ann.id.clone(),
                    role: Role::Member,
                },
            )
            .await;
        let refused: AdminRefused = w.harness.next().decode().unwrap().unwrap();
        assert_eq!(refused.reason, AdminRefusedReason::LastAdmin);
        // Removing yourself is refused first.
        w.harness
            .send(
                &admin,
                RemovePerson {
                    person: w.ann.id.clone(),
                },
            )
            .await;
        let refused: AdminRefused = w.harness.next().decode().unwrap().unwrap();
        assert_eq!(refused.reason, AdminRefusedReason::NotToYourself);
        // Another admin removing the last admin is refused too. Make bob an
        // admin, remove ann through bob after bob demotes nobody: with two
        // admins ann may be demoted, with one left she may not be removed.
        w.harness
            .send(
                &admin,
                SetPersonRole {
                    person: w.bob.id.clone(),
                    role: Role::Admin,
                },
            )
            .await;
        let _: PersonChanged = w.harness.next().decode().unwrap().unwrap();
        let as_bob = actor_of(&w.bob, CoreRole::Admin);
        w.harness
            .send(
                &as_bob,
                RemovePerson {
                    person: w.ann.id.clone(),
                },
            )
            .await;
        let _: PersonChanged = w.harness.next().decode().unwrap().unwrap();
        w.harness
            .send(
                &as_bob,
                SetPersonRole {
                    person: w.bob.id.clone(),
                    role: Role::Member,
                },
            )
            .await;
        let refused: AdminRefused = w.harness.next().decode().unwrap().unwrap();
        assert_eq!(refused.reason, AdminRefusedReason::LastAdmin);
    }

    #[tokio::test]
    async fn member_cannot_remove_or_read_another_person() {
        let w = world();
        let member = actor_of(&w.bob, CoreRole::Member);
        w.harness
            .send(
                &member,
                RemovePerson {
                    person: w.ann.id.clone(),
                },
            )
            .await;
        let _: PermissionDenied = w.harness.next().decode().unwrap().unwrap();
        w.harness
            .send(
                &member,
                GetPerson {
                    person: w.ann.id.clone(),
                },
            )
            .await;
        let _: PermissionDenied = w.harness.next().decode().unwrap().unwrap();
        w.harness
            .send(
                &member,
                GetPerson {
                    person: w.bob.id.clone(),
                },
            )
            .await;
        let found: PersonFound = w.harness.next().decode().unwrap().unwrap();
        assert!(!found.person.has_photo);
    }

    #[test]
    fn photos_are_stored_read_and_limited() {
        let w = world();
        let admin = &w.harness.admin;
        let bob = w.bob_credential.as_str();
        let ann_credential = admin
            .identity
            .register_device(NewDevice {
                id: DeviceId("d2".into()),
                kind: DeviceKind::Personal,
                person: Some(w.ann.id.clone()),
                name: "laptop".into(),
                room: None,
                capabilities: Capabilities::default(),
            })
            .unwrap()
            .0;
        let png = Some("image/png");

        // A member may not set another person's photo.
        assert_eq!(
            admin.store_photo(Some(bob), &w.ann.id.0, png, b"x"),
            Err(StatusCode::FORBIDDEN)
        );
        // No credential, no entry.
        assert_eq!(
            admin.read_photo(None, &w.bob.id.0),
            Err(StatusCode::UNAUTHORIZED)
        );
        assert_eq!(
            admin.read_photo(Some(bob), &w.bob.id.0),
            Err(StatusCode::NOT_FOUND)
        );
        // A member sets their own, and any device reads it.
        admin
            .store_photo(Some(bob), &w.bob.id.0, png, b"first")
            .unwrap();
        admin
            .store_photo(Some(bob), &w.bob.id.0, png, b"second")
            .unwrap();
        assert_eq!(
            admin
                .read_photo(Some(&ann_credential), &w.bob.id.0)
                .unwrap(),
            ("image/png".to_string(), b"second".to_vec())
        );
        assert!(admin.has_photo(&w.bob.id).unwrap());
        // An admin sets anyone's.
        admin
            .store_photo(
                Some(&ann_credential),
                &w.bob.id.0,
                Some("image/webp"),
                b"by ann",
            )
            .unwrap();
        assert_eq!(
            admin.read_photo(Some(bob), &w.bob.id.0).unwrap().1,
            b"by ann".to_vec()
        );
        // Only the latest file is kept.
        let files = std::fs::read_dir(admin.data_dir.join("photos"))
            .unwrap()
            .count();
        assert_eq!(files, 1);
        // Wrong type and too big.
        assert_eq!(
            admin.store_photo(Some(bob), &w.bob.id.0, Some("text/plain"), b"x"),
            Err(StatusCode::UNSUPPORTED_MEDIA_TYPE)
        );
        let big = vec![0u8; super::super::photos::MAX_PHOTO_BYTES + 1];
        assert_eq!(
            admin.store_photo(Some(bob), &w.bob.id.0, png, &big),
            Err(StatusCode::PAYLOAD_TOO_LARGE)
        );
    }
}
