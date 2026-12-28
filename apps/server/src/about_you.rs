//! What the assistants know about a person: what the person wrote on their page "About
//! you", or agreed to in a conversation. See docs/design/technical/harness/memory.md.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_modules::about_person::{AboutPersonKeeper, ThingToKeep};
use heem_protocol::about_you::{AboutYou, LONGEST_FACT, MOST_FACTS, PersonDetails, RememberedFact};
use heem_protocol::ids::{AssistantId, PersonId, Timestamp};
use rusqlite::{Connection, OptionalExtension, params};

use crate::db::Database;
use crate::identity::secrets::new_id;

/// What came of a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeepOutcome {
    /// It is kept.
    Kept,
    /// The text is empty, too long or on more than one line, or the list is full.
    Refused(String),
    /// There is no such fact of this person.
    NotFound,
}

/// The things that are known about people, in the database.
#[derive(Clone)]
pub struct AboutPeople {
    db: Database,
    clock: Arc<dyn Clock>,
}

/// A text as it is kept: trimmed, on one line, not too long. The error says why not.
fn fitting(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.chars().any(char::is_control) {
        return Err("it must be on one line".to_string());
    }
    if text.chars().count() > LONGEST_FACT {
        return Err(format!("it has at most {LONGEST_FACT} characters"));
    }
    Ok(text.to_string())
}

/// The same for a text that may be left out: a blank one is none.
fn fitting_or_none(text: Option<&str>) -> Result<Option<String>, String> {
    let text = fitting(text.unwrap_or_default())?;
    Ok((!text.is_empty()).then_some(text))
}

fn details_in(connection: &Connection, person: &PersonId) -> rusqlite::Result<PersonDetails> {
    let row = connection
        .query_row(
            "SELECT called_name, birthday, food_to_avoid FROM person_details WHERE person_id = ?1",
            [&person.0],
            |row| {
                Ok(PersonDetails {
                    called_name: row.get(0)?,
                    birthday: row
                        .get::<_, Option<String>>(1)?
                        .and_then(|day| day.parse().ok()),
                    food_to_avoid: row.get(2)?,
                })
            },
        )
        .optional()?;
    Ok(row.unwrap_or_default())
}

fn save_details_in(
    connection: &Connection,
    person: &PersonId,
    details: &PersonDetails,
    now: Timestamp,
) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO person_details
             (person_id, called_name, birthday, food_to_avoid, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (person_id) DO UPDATE SET
             called_name = excluded.called_name,
             birthday = excluded.birthday,
             food_to_avoid = excluded.food_to_avoid,
             changed_at = excluded.changed_at",
        params![
            person.0,
            details.called_name,
            details.birthday.map(|day| day.to_string()),
            details.food_to_avoid,
            now.0
        ],
    )?;
    Ok(())
}

impl AboutPeople {
    /// What is known, on top of the database. `clock` stamps what is kept.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    /// All that is known about a person. Nothing while the person is removed.
    pub fn read(&self, person: &PersonId) -> Result<AboutYou, PortError> {
        self.db.with(|c| {
            let is_removed: bool = c.query_row(
                "SELECT NOT EXISTS
                     (SELECT 1 FROM people WHERE person_id = ?1 AND removed_at IS NULL)",
                [&person.0],
                |row| row.get(0),
            )?;
            if is_removed {
                return Ok(AboutYou::default());
            }
            let mut statement = c.prepare(
                "SELECT fact_id, fact_text, kept_by_assistant_id IS NOT NULL, name, kept_at
                 FROM remembered_facts
                 LEFT JOIN assistants ON assistant_id = kept_by_assistant_id
                 WHERE person_id = ?1 ORDER BY kept_at, remembered_facts.rowid",
            )?;
            let facts = statement
                .query_map([&person.0], |row| {
                    Ok(RememberedFact {
                        fact_id: row.get(0)?,
                        fact_text: row.get(1)?,
                        kept_by_assistant: row.get(2)?,
                        assistant_name: row.get(3)?,
                        kept_at: Timestamp(row.get(4)?),
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(AboutYou {
                details: details_in(c, person)?,
                facts,
            })
        })
    }

    /// How many things are known about a person, also while they are removed. This is
    /// all an admin is told.
    pub fn count(&self, person: &PersonId) -> Result<u32, PortError> {
        self.db.with(|c| {
            c.query_row(
                "SELECT (SELECT COUNT(*) FROM remembered_facts WHERE person_id = ?1)
                      + COALESCE((SELECT (called_name IS NOT NULL) + (birthday IS NOT NULL)
                                       + (food_to_avoid IS NOT NULL)
                                  FROM person_details WHERE person_id = ?1), 0)",
                [&person.0],
                |row| row.get(0),
            )
        })
    }

    /// Save the fields. A blank one is cleared.
    pub fn save_details(
        &self,
        person: &PersonId,
        details: &PersonDetails,
    ) -> Result<KeepOutcome, PortError> {
        let texts = fitting_or_none(details.called_name.as_deref())
            .and_then(|name| Ok((name, fitting_or_none(details.food_to_avoid.as_deref())?)));
        let (called_name, food_to_avoid) = match texts {
            Ok(texts) => texts,
            Err(reason) => return Ok(KeepOutcome::Refused(reason)),
        };
        let details = PersonDetails {
            called_name,
            birthday: details.birthday,
            food_to_avoid,
        };
        let now = self.clock.now();
        self.db
            .with(|c| save_details_in(c, person, &details, now))?;
        Ok(KeepOutcome::Kept)
    }

    /// Add a sentence. `kept_by` is the assistant that keeps it in a conversation. A
    /// sentence that is there already is not added again.
    pub fn add_fact(
        &self,
        person: &PersonId,
        fact_text: &str,
        kept_by: Option<&AssistantId>,
    ) -> Result<KeepOutcome, PortError> {
        let fact_text = match fitting(fact_text) {
            Ok(text) if text.is_empty() => {
                return Ok(KeepOutcome::Refused("it is empty".to_string()));
            }
            Ok(text) => text,
            Err(reason) => return Ok(KeepOutcome::Refused(reason)),
        };
        let now = self.clock.now();
        self.db.with(|c| {
            let tx = c.transaction()?;
            let texts: Vec<String> = tx
                .prepare("SELECT fact_text FROM remembered_facts WHERE person_id = ?1")?
                .query_map([&person.0], |row| row.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if texts
                .iter()
                .any(|text| text.to_lowercase() == fact_text.to_lowercase())
            {
                return Ok(KeepOutcome::Kept);
            }
            if texts.len() >= MOST_FACTS {
                return Ok(KeepOutcome::Refused(format!(
                    "the list is full, with {MOST_FACTS} sentences: remove one first"
                )));
            }
            // The conversation that runs now is the newest of this person and assistant.
            tx.execute(
                "INSERT INTO remembered_facts
                     (fact_id, person_id, fact_text, kept_by_assistant_id, conversation_id, kept_at)
                 VALUES (?1, ?2, ?3, ?4,
                     (SELECT conversation_id FROM conversations
                      WHERE assistant_id = ?4 AND person_id = ?2
                      ORDER BY last_active_at DESC, rowid DESC LIMIT 1),
                     ?5)",
                params![
                    new_id(),
                    person.0,
                    fact_text,
                    kept_by.map(|assistant| &assistant.0),
                    now.0
                ],
            )?;
            tx.commit()?;
            Ok(KeepOutcome::Kept)
        })
    }

    /// Change a sentence of this person. It is their own from then on.
    pub fn change_fact(
        &self,
        person: &PersonId,
        fact_id: &str,
        fact_text: &str,
    ) -> Result<KeepOutcome, PortError> {
        let fact_text = match fitting(fact_text) {
            Ok(text) if text.is_empty() => {
                return Ok(KeepOutcome::Refused("it is empty".to_string()));
            }
            Ok(text) => text,
            Err(reason) => return Ok(KeepOutcome::Refused(reason)),
        };
        let changed = self.db.with(|c| {
            c.execute(
                "UPDATE remembered_facts
                 SET fact_text = ?3, kept_by_assistant_id = NULL, conversation_id = NULL
                 WHERE fact_id = ?1 AND person_id = ?2",
                params![fact_id, person.0, fact_text],
            )
        })?;
        Ok(kept_or_not_found(changed))
    }

    /// Remove a sentence of this person for good.
    pub fn remove_fact(&self, person: &PersonId, fact_id: &str) -> Result<KeepOutcome, PortError> {
        let removed = self.db.with(|c| {
            c.execute(
                "DELETE FROM remembered_facts WHERE fact_id = ?1 AND person_id = ?2",
                params![fact_id, person.0],
            )
        })?;
        Ok(kept_or_not_found(removed))
    }

    /// Change one of the fields, and leave the others.
    fn change_details(
        &self,
        person: &PersonId,
        change: impl FnOnce(&mut PersonDetails),
    ) -> Result<KeepOutcome, PortError> {
        let mut details = self.db.with(|c| details_in(c, person))?;
        change(&mut details);
        self.save_details(person, &details)
    }
}

fn kept_or_not_found(rows: usize) -> KeepOutcome {
    if rows == 0 {
        KeepOutcome::NotFound
    } else {
        KeepOutcome::Kept
    }
}

#[async_trait::async_trait]
impl AboutPersonKeeper for AboutPeople {
    async fn keep(
        &self,
        person: &PersonId,
        assistant: &AssistantId,
        thing: ThingToKeep,
    ) -> Result<(), PortError> {
        let outcome = match thing {
            ThingToKeep::CalledName(name) => {
                self.change_details(person, |details| details.called_name = Some(name))
            }
            ThingToKeep::Birthday(day) => {
                self.change_details(person, |details| details.birthday = Some(day))
            }
            // Added to what is there: an allergy is never written over.
            ThingToKeep::FoodToAvoid(food) => self.change_details(person, |details| {
                let known = details.food_to_avoid.take().unwrap_or_default();
                details.food_to_avoid = Some(
                    if known.to_lowercase().contains(&food.trim().to_lowercase()) {
                        known
                    } else if known.is_empty() {
                        food
                    } else {
                        format!("{known}, {}", food.trim())
                    },
                );
            }),
            ThingToKeep::Fact(fact_text) => self.add_fact(person, &fact_text, Some(assistant)),
        }?;
        match outcome {
            KeepOutcome::Kept => Ok(()),
            KeepOutcome::Refused(reason) => Err(PortError::refused(format!("not kept: {reason}"))),
            KeepOutcome::NotFound => Err(PortError::refused("not kept")),
        }
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use heem_core::fakes::FakeClock;

    use super::*;

    fn about_people() -> AboutPeople {
        let database = Database::open_in_memory().unwrap();
        database
            .with(|c| {
                c.execute_batch(
                    "INSERT INTO people (person_id, email, role, invited_at)
                     VALUES ('ana', 'ana@example.org', 'member', 1),
                            ('bob', 'bob@example.org', 'admin', 1);
                     INSERT INTO conversations
                         (conversation_id, assistant_id, person_id, started_at, last_active_at)
                     VALUES ('old', 'juno', 'ana', 1, 1), ('now', 'juno', 'ana', 2, 2),
                            ('other', 'juno', 'bob', 3, 3);",
                )
            })
            .unwrap();
        AboutPeople::new(database, Arc::new(FakeClock::new(Timestamp(5))))
    }

    fn person(id: &str) -> PersonId {
        PersonId(id.to_string())
    }

    #[test]
    fn only_the_person_changes_their_facts_and_a_removed_person_has_none() {
        let about = about_people();
        let (ana, bob) = (person("ana"), person("bob"));
        assert_eq!(
            about.add_fact(&ana, " I play chess. ", None).unwrap(),
            KeepOutcome::Kept
        );
        about.add_fact(&ana, "i play CHESS.", None).unwrap();
        let facts = about.read(&ana).unwrap().facts;
        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].fact_text, "I play chess.");
        assert!(about.read(&bob).unwrap().facts.is_empty());

        let id = &facts[0].fact_id;
        for outcome in [
            about.change_fact(&bob, id, "Changed").unwrap(),
            about.remove_fact(&bob, id).unwrap(),
        ] {
            assert_eq!(outcome, KeepOutcome::NotFound);
        }
        assert_eq!(about.count(&ana).unwrap(), 1);

        about
            .db
            .with(|c| {
                c.execute(
                    "UPDATE people SET removed_at = 9 WHERE person_id = 'ana'",
                    [],
                )
            })
            .unwrap();
        assert_eq!(about.read(&ana).unwrap(), AboutYou::default());
    }

    #[test]
    fn a_text_that_does_not_fit_and_a_full_list_are_refused() {
        let about = about_people();
        let ana = person("ana");
        for text in ["  ", "two\nlines", &"x".repeat(LONGEST_FACT + 1)] {
            assert!(matches!(
                about.add_fact(&ana, text, None).unwrap(),
                KeepOutcome::Refused(_)
            ));
        }
        for number in 0..MOST_FACTS {
            about
                .add_fact(&ana, &format!("Fact {number}"), None)
                .unwrap();
        }
        assert!(matches!(
            about.add_fact(&ana, "One more", None).unwrap(),
            KeepOutcome::Refused(_)
        ));
    }

    #[test]
    fn an_assistant_keeps_a_fact_with_its_conversation_and_adds_to_the_food() {
        let about = about_people();
        let ana = person("ana");
        let juno = AssistantId("juno".to_string());
        let keep = |thing| block_on(about.keep(&ana, &juno, thing)).unwrap();
        keep(ThingToKeep::Fact("I play chess.".to_string()));
        keep(ThingToKeep::FoodToAvoid("nuts".to_string()));
        keep(ThingToKeep::FoodToAvoid("meat".to_string()));
        keep(ThingToKeep::FoodToAvoid("Nuts".to_string()));
        keep(ThingToKeep::Birthday("1990-05-14".parse().unwrap()));

        let known = about.read(&ana).unwrap();
        assert!(known.facts[0].kept_by_assistant);
        assert_eq!(known.details.food_to_avoid.as_deref(), Some("nuts, meat"));
        assert_eq!(about.count(&ana).unwrap(), 3);
        let conversation: String = about
            .db
            .with(|c| {
                c.query_row("SELECT conversation_id FROM remembered_facts", [], |row| {
                    row.get(0)
                })
            })
            .unwrap();
        assert_eq!(conversation, "now");
    }
}
