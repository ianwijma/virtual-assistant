//! The messages of the page "About you". Each is about the person who sends it, an admin
//! too: no message names another person.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::about_you::{
    AboutYouChangedMeanwhile, AddFact, ChangeFact, ReadAboutYou, RemoveFact, SavePersonDetails,
};
use heem_protocol::admin::AdminRefusedReason;

use super::Admin;
use crate::about_you::KeepOutcome;

impl Admin {
    pub(super) fn handle_about_you(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        let Some(person) = &actor.person else {
            self.deny(actor, re, "only a person has a page About you");
            return Ok(true);
        };
        let about = &self.about_people;
        let outcome = match envelope.kind.as_str() {
            "about_you.read" => self
                .decode::<ReadAboutYou>(envelope)
                .map(|_| Ok(KeepOutcome::Kept)),
            "about_you.save_details" => self
                .decode::<SavePersonDetails>(envelope)
                .map(|message| about.save_details(person, &message.seen_details, message.details)),
            "about_you.add_fact" => self
                .decode::<AddFact>(envelope)
                .map(|message| about.add_fact(person, &message.fact_text, None)),
            "about_you.change_fact" => self
                .decode::<ChangeFact>(envelope)
                .map(|message| about.change_fact(person, &message.fact_id, &message.fact_text)),
            "about_you.remove_fact" => self
                .decode::<RemoveFact>(envelope)
                .map(|message| about.remove_fact(person, &message.fact_id)),
            _ => return Ok(false),
        };
        match outcome.transpose()? {
            None => {}
            Some(KeepOutcome::Kept) => self.reply(actor, re, &about.read(person)?),
            Some(KeepOutcome::ChangedMeanwhile) => {
                let known = about.read(person)?;
                self.reply(actor, re, &AboutYouChangedMeanwhile { known });
            }
            Some(KeepOutcome::Refused(reason)) => {
                self.refuse(actor, re, AdminRefusedReason::InvalidValue, Some(reason));
            }
            Some(KeepOutcome::NotFound) => {
                self.refuse(actor, re, AdminRefusedReason::NotFound, None);
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::permission::Role as CoreRole;
    use heem_protocol::about_you::AboutYou;
    use heem_protocol::admin::{GetPerson, PersonFound};
    use heem_protocol::ids::DeviceId;
    use heem_protocol::people::Role;

    use super::*;
    use crate::admin::testing::Harness;

    #[tokio::test]
    async fn an_admin_sees_how_many_things_are_known_and_not_what() {
        let harness = Harness::new();
        let identity = &harness.admin.identity;
        let ann = identity
            .create_first_admin("ann@example.org")
            .unwrap()
            .unwrap();
        let bob = identity
            .invite_person("bob@example.org", Role::Member)
            .unwrap();
        let as_person = |person: &crate::identity::Person, role| Actor {
            device: DeviceId("d1".into()),
            person: Some(person.id.clone()),
            role: Some(role),
        };
        let admin = as_person(&ann, CoreRole::Admin);
        let member = as_person(&bob, CoreRole::Member);

        let fact = AddFact {
            fact_text: "I play chess.".into(),
        };
        harness.send(&member, fact).await;
        let known: AboutYou = harness.next().decode().unwrap().unwrap();
        assert_eq!(known.facts[0].fact_text, "I play chess.");

        // The admin's own page is empty, and their page of Bob holds only the number.
        harness.send(&admin, ReadAboutYou {}).await;
        let own: AboutYou = harness.next().decode().unwrap().unwrap();
        assert_eq!(own, AboutYou::default());
        harness
            .send(
                &admin,
                GetPerson {
                    person: bob.id.clone(),
                },
            )
            .await;
        let answer = harness.next();
        assert!(!answer.body.to_string().contains("chess"));
        let found: PersonFound = answer.decode().unwrap().unwrap();
        assert_eq!(found.person.known_things_count, 1);

        let guest = Actor {
            person: None,
            role: None,
            ..member
        };
        harness.send(&guest, ReadAboutYou {}).await;
        assert_eq!(harness.next().kind, "permission.denied");
    }
}
