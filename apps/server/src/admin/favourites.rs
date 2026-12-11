//! The voices and the models a person starred. Admins only, each their own.
//! They are kept in the tables of the `31-favourite-voices-and-models`
//! migration.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_protocol::Envelope;
use heem_protocol::admin::AdminRefusedReason;
use heem_protocol::favourites::{
    AddFavourite, Favourite, FavouritesListed, ListFavourites, RemoveFavourite,
};
use heem_protocol::ids::PersonId;
use rusqlite::params;

use super::Admin;
use super::permit::admin_only;
use crate::conversation::providers::LISTED_PROVIDERS;

/// A favourite names a voice, or a model of a provider the server lists.
fn is_valid(favourite: &Favourite) -> bool {
    match favourite {
        Favourite::Voice { voice_id } => !voice_id.trim().is_empty(),
        Favourite::Model {
            provider_name,
            model_name,
        } => {
            !model_name.trim().is_empty()
                && LISTED_PROVIDERS
                    .iter()
                    .any(|(name, _)| *name == provider_name.as_str())
        }
    }
}

impl Admin {
    pub(super) fn handle_favourites(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        let Some(person) = actor.person.as_ref().filter(|_| admin_only(actor)) else {
            self.deny(actor, re, "only an admin may keep favourites");
            return Ok(true);
        };
        match envelope.kind.as_str() {
            "favourites.list" => {
                if self.decode::<ListFavourites>(envelope).is_none() {
                    return Ok(true);
                }
            }
            "favourites.add" => {
                let Some(message) = self.decode::<AddFavourite>(envelope) else {
                    return Ok(true);
                };
                if !is_valid(&message.favourite) {
                    self.refuse(actor, re, AdminRefusedReason::InvalidValue, None);
                    return Ok(true);
                }
                self.add_favourite(person, &message.favourite)?;
            }
            "favourites.remove" => {
                let Some(message) = self.decode::<RemoveFavourite>(envelope) else {
                    return Ok(true);
                };
                self.remove_favourite(person, &message.favourite)?;
            }
            _ => return Ok(false),
        }
        let favourites = self.favourites_of(person)?;
        self.reply(actor, re, &FavouritesListed { favourites });
        Ok(true)
    }

    /// The favourites of the actor's person. None when nobody is known.
    pub(super) fn favourites_of_actor(&self, actor: &Actor) -> Result<Vec<Favourite>, PortError> {
        match &actor.person {
            Some(person) => self.favourites_of(person),
            None => Ok(Vec::new()),
        }
    }

    fn favourites_of(&self, person: &PersonId) -> Result<Vec<Favourite>, PortError> {
        self.database.with(|c| {
            let mut favourites = c
                .prepare(
                    "SELECT voice_id FROM favourite_voices WHERE person_id = ?1
                     ORDER BY added_at, voice_id",
                )?
                .query_map([&person.0], |row| {
                    Ok(Favourite::Voice {
                        voice_id: row.get(0)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let models = c
                .prepare(
                    "SELECT provider_name, model_name FROM favourite_models WHERE person_id = ?1
                     ORDER BY added_at, provider_name, model_name",
                )?
                .query_map([&person.0], |row| {
                    Ok(Favourite::Model {
                        provider_name: row.get(0)?,
                        model_name: row.get(1)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            favourites.extend(models);
            Ok(favourites)
        })
    }

    fn add_favourite(&self, person: &PersonId, favourite: &Favourite) -> Result<(), PortError> {
        let added_at = self.clock.now().0;
        self.database.with(|c| {
            match favourite {
                Favourite::Voice { voice_id } => c.execute(
                    "INSERT INTO favourite_voices (person_id, voice_id, added_at)
                     VALUES (?1, ?2, ?3) ON CONFLICT DO NOTHING",
                    params![person.0, voice_id, added_at],
                ),
                Favourite::Model {
                    provider_name,
                    model_name,
                } => c.execute(
                    "INSERT INTO favourite_models (person_id, provider_name, model_name, added_at)
                     VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
                    params![person.0, provider_name, model_name, added_at],
                ),
            }
            .map(|_| ())
        })
    }

    fn remove_favourite(&self, person: &PersonId, favourite: &Favourite) -> Result<(), PortError> {
        self.database.with(|c| {
            match favourite {
                Favourite::Voice { voice_id } => c.execute(
                    "DELETE FROM favourite_voices WHERE person_id = ?1 AND voice_id = ?2",
                    params![person.0, voice_id],
                ),
                Favourite::Model {
                    provider_name,
                    model_name,
                } => c.execute(
                    "DELETE FROM favourite_models
                     WHERE person_id = ?1 AND provider_name = ?2 AND model_name = ?3",
                    params![person.0, provider_name, model_name],
                ),
            }
            .map(|_| ())
        })
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::permission::{Actor, Role};
    use heem_protocol::admin::{ListVoices, ListedModel, ListedVoice};
    use heem_protocol::favourites::{AddFavourite, Favourite, ListFavourites, RemoveFavourite};
    use heem_protocol::ids::{DeviceId, PersonId};
    use serde_json::json;

    use super::super::testing::Harness;

    /// Put an admin in the household.
    fn admin(harness: &Harness, name: &str) -> Actor {
        harness
            .admin
            .database
            .with(|c| {
                c.execute(
                    "INSERT INTO people (person_id, email, role, invited_at)
                     VALUES (?1, ?1 || '@example.org', 'admin', 1)",
                    [name],
                )
            })
            .unwrap();
        Actor {
            device: DeviceId("d1".into()),
            person: Some(PersonId(name.into())),
            role: Some(Role::Admin),
        }
    }

    fn voice() -> Favourite {
        Favourite::Voice {
            voice_id: "ljspeech".into(),
        }
    }

    fn model() -> Favourite {
        Favourite::Model {
            provider_name: "openrouter".into(),
            model_name: "a/b".into(),
        }
    }

    #[tokio::test]
    async fn a_favourite_is_kept_for_the_person_who_starred_it() {
        let harness = Harness::new();
        let ann = admin(&harness, "ann");
        let cor = admin(&harness, "cor");
        harness.admin.set_voices(vec![ListedVoice {
            voice_id: "ljspeech".into(),
            name: "LJ Speech".into(),
            provider_name: "piper".into(),
            language: "en".into(),
            installed: true,
            download_bytes: None,
            favourite: false,
        }]);

        // Starring twice keeps one.
        for favourite in [voice(), model(), model()] {
            harness.send(&ann, AddFavourite { favourite }).await;
            assert_eq!(harness.next().kind, "favourites.listed");
        }
        harness.send(&ann, ListFavourites {}).await;
        assert_eq!(
            harness.next().body,
            json!({ "favourites": [
                { "type": "voice", "voice_id": "ljspeech" },
                { "type": "model", "provider_name": "openrouter", "model_name": "a/b" },
            ] })
        );
        harness.send(&cor, ListFavourites {}).await;
        assert_eq!(harness.next().body, json!({ "favourites": [] }));

        // The lists carry the stars of the person who asks.
        harness.send(&ann, ListVoices {}).await;
        assert_eq!(harness.next().body["voices"][0]["favourite"], true);
        harness.send(&cor, ListVoices {}).await;
        assert_eq!(harness.next().body["voices"][0]["favourite"], false);
        let listed = || {
            vec![ListedModel {
                model_name: "a/b".into(),
                display_name: "B".into(),
                favourite: false,
            }]
        };
        let starred = |actor, provider| {
            let mut models = listed();
            harness
                .admin
                .mark_favourite_models(actor, provider, &mut models)
                .unwrap();
            models[0].favourite
        };
        assert!(starred(&ann, "openrouter"));
        assert!(!starred(&ann, "ollama"));
        assert!(!starred(&cor, "openrouter"));

        harness
            .send(&ann, RemoveFavourite { favourite: voice() })
            .await;
        assert_eq!(
            harness.next().body["favourites"].as_array().unwrap().len(),
            1
        );
    }

    #[tokio::test]
    async fn a_member_and_an_unknown_provider_are_refused() {
        let harness = Harness::new();
        harness.send(&harness.as_member, ListFavourites {}).await;
        assert_eq!(harness.next().kind, "permission.denied");

        let ann = admin(&harness, "ann");
        let favourite = Favourite::Model {
            provider_name: "nobody".into(),
            model_name: "a/b".into(),
        };
        harness.send(&ann, AddFavourite { favourite }).await;
        assert_eq!(harness.next().body["reason"], "invalid_value");
    }
}
