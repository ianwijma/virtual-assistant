//! The assistants of the household, kept in the database.

pub mod cloud_voice_settings;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_modules::AssistantModules;
use heem_protocol::assistants::{AssignedAssistant, AssignedWakePhrase};
use heem_protocol::ids::{AssistantId, DeviceId, PersonId};
use rusqlite::{OptionalExtension, Row, params};

use crate::db::Database;
use crate::identity::secrets::new_id;

/// The devices an assistant is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantDevices {
    /// Every device, also devices that are added later.
    Every,
    /// Only these devices.
    Named(BTreeSet<DeviceId>),
}

impl AssistantDevices {
    /// The assistant is on this device.
    pub fn contains(&self, device: &DeviceId) -> bool {
        match self {
            Self::Every => true,
            Self::Named(devices) => devices.contains(device),
        }
    }
}

/// One wake phrase of an assistant, with its other spellings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssistantWakePhrase {
    /// The phrase as the household typed it.
    pub phrase: String,
    /// Other spellings of it, for an accent the usual spelling fails on.
    pub other_spellings: Vec<String>,
}

impl AssistantWakePhrase {
    /// The phrase as typed first, then its other spellings.
    pub fn spellings(&self) -> Vec<String> {
        let mut spellings = vec![self.phrase.clone()];
        spellings.extend(self.other_spellings.iter().cloned());
        spellings
    }
}

/// The figure of an assistant and the choice made for each of its options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssistantFigure {
    /// The figure, for example `axolotl`.
    pub figure_id: String,
    /// The choice made for each option: option name to choice name.
    pub choices: BTreeMap<String, String>,
}

/// An assistant that is about to be made.
#[derive(Clone, Debug)]
pub struct NewAssistant {
    /// The name of the assistant.
    pub name: String,
    /// The language it speaks, for example `en`.
    pub language: String,
    /// It serves guests.
    pub serves_guests: bool,
    /// The person it belongs to. `None` means the whole household.
    pub owner: Option<PersonId>,
    /// The person's own assistant also answers the rest of the household.
    pub shared_with_household: bool,
    /// The assistant's personality and purpose, part of its instructions.
    pub personality: Option<String>,
    /// How it talks, part of its instructions. `None` means as the household chose.
    pub way_of_talking: Option<String>,
    /// The AI provider, for example `openrouter`.
    pub provider_name: String,
    /// The model at that provider.
    pub model_name: String,
    /// The devices it is on.
    pub devices: AssistantDevices,
    /// The modules it has.
    pub modules: AssistantModules,
    /// The phrases that wake it, in order.
    pub wake_phrases: Vec<AssistantWakePhrase>,
    /// The text-to-speech voice. `None` means the household's default voice.
    pub voice_id: Option<String>,
    /// The figure. `None` means no figure: a sound wave is shown.
    pub figure: Option<AssistantFigure>,
}

impl NewAssistant {
    /// The default assistant: for the whole household, serves guests, has every
    /// module and is on every device.
    pub fn default_household(
        name: impl Into<String>,
        provider_name: impl Into<String>,
        model_name: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            language: "en".to_string(),
            serves_guests: true,
            owner: None,
            shared_with_household: false,
            personality: None,
            way_of_talking: None,
            provider_name: provider_name.into(),
            model_name: model_name.into(),
            devices: AssistantDevices::Every,
            modules: AssistantModules::All,
            wake_phrases: Vec::new(),
            voice_id: None,
            figure: None,
        }
    }
}

/// An assistant, as it is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Assistant {
    /// The assistant's id.
    pub id: AssistantId,
    /// The name of the assistant.
    pub name: String,
    /// The language it speaks.
    pub language: String,
    /// It serves guests.
    pub serves_guests: bool,
    /// The person it belongs to. `None` means the whole household.
    pub owner: Option<PersonId>,
    /// The person's own assistant also answers the rest of the household.
    pub shared_with_household: bool,
    /// The assistant's personality and purpose, part of its instructions.
    pub personality: Option<String>,
    /// How it talks, part of its instructions. `None` means as the household chose.
    pub way_of_talking: Option<String>,
    /// The AI provider.
    pub provider_name: String,
    /// The model at that provider.
    pub model_name: String,
    /// The devices it is on.
    pub devices: AssistantDevices,
    /// The modules it has.
    pub modules: AssistantModules,
    /// The phrases that wake it, in order.
    pub wake_phrases: Vec<AssistantWakePhrase>,
    /// The text-to-speech voice. `None` means the household's default voice.
    pub voice_id: Option<String>,
    /// The figure. `None` means no figure: a sound wave is shown.
    pub figure: Option<AssistantFigure>,
}

/// The assistants kept in the database.
pub struct AssistantStore {
    db: Database,
    clock: Arc<dyn Clock>,
}

/// The columns of an assistant, in the order `read_assistant` reads them.
const ASSISTANT_COLUMNS: &str = "assistant_id, name, language, serves_guests, owner_person_id,
     provider_name, model_name, on_every_device, has_every_module,
     shared_with_household, personality_text, voice_id, figure_id, way_of_talking_text";

/// An assistant row, before its devices, modules, wake phrases and figure are read.
struct StoredAssistant {
    assistant: Assistant,
    on_every_device: bool,
    has_every_module: bool,
    figure_id: Option<String>,
}

fn read_assistant(row: &Row<'_>) -> rusqlite::Result<StoredAssistant> {
    Ok(StoredAssistant {
        assistant: Assistant {
            id: AssistantId(row.get(0)?),
            name: row.get(1)?,
            language: row.get(2)?,
            serves_guests: row.get(3)?,
            owner: row.get::<_, Option<String>>(4)?.map(PersonId),
            shared_with_household: row.get(9)?,
            personality: row.get(10)?,
            way_of_talking: row.get(13)?,
            provider_name: row.get(5)?,
            model_name: row.get(6)?,
            devices: AssistantDevices::Every,
            modules: AssistantModules::All,
            wake_phrases: Vec::new(),
            voice_id: row.get(11)?,
            figure: None,
        },
        on_every_device: row.get(7)?,
        has_every_module: row.get(8)?,
        figure_id: row.get(12)?,
    })
}

/// Fill in the devices and modules of the assistants read from their rows.
fn complete(
    connection: &rusqlite::Connection,
    rows: Vec<StoredAssistant>,
) -> rusqlite::Result<Vec<Assistant>> {
    let mut assistants = Vec::new();
    for row in rows {
        let mut assistant = row.assistant;
        if !row.on_every_device {
            let mut statement = connection.prepare_cached(
                "SELECT device_id FROM assistant_devices WHERE assistant_id = ?1",
            )?;
            let devices = statement
                .query_map([&assistant.id.0], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<BTreeSet<_>>>()?;
            assistant.devices =
                AssistantDevices::Named(devices.into_iter().map(DeviceId).collect());
        }
        if !row.has_every_module {
            let mut statement = connection.prepare_cached(
                "SELECT module_name FROM assistant_modules WHERE assistant_id = ?1",
            )?;
            let modules = statement
                .query_map([&assistant.id.0], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<BTreeSet<_>>>()?;
            assistant.modules = AssistantModules::Named(modules);
        }
        let mut phrases = connection.prepare_cached(
            "SELECT phrase_number, phrase_text FROM assistant_wake_phrases
             WHERE assistant_id = ?1 ORDER BY phrase_number",
        )?;
        let phrases = phrases
            .query_map([&assistant.id.0], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for (phrase_number, phrase) in phrases {
            let mut statement = connection.prepare_cached(
                "SELECT spelling_text FROM assistant_wake_phrase_spellings
                 WHERE assistant_id = ?1 AND phrase_number = ?2 ORDER BY spelling_number",
            )?;
            let other_spellings = statement
                .query_map(params![assistant.id.0, phrase_number], |r| {
                    r.get::<_, String>(0)
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            assistant.wake_phrases.push(AssistantWakePhrase {
                phrase,
                other_spellings,
            });
        }
        if let Some(figure_id) = row.figure_id {
            let mut statement = connection.prepare_cached(
                "SELECT option_name, choice_name FROM assistant_figure_choices
                 WHERE assistant_id = ?1",
            )?;
            let choices = statement
                .query_map([&assistant.id.0], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?
                .collect::<rusqlite::Result<BTreeMap<_, _>>>()?;
            assistant.figure = Some(AssistantFigure { figure_id, choices });
        }
        assistants.push(assistant);
    }
    Ok(assistants)
}

/// Write the wake phrases, figure choices, devices and modules of an assistant.
fn insert_parts(
    transaction: &rusqlite::Transaction<'_>,
    id: &AssistantId,
    new: &NewAssistant,
) -> rusqlite::Result<()> {
    for (index, wake_phrase) in new.wake_phrases.iter().enumerate() {
        let phrase_number = index as i64 + 1;
        transaction.execute(
            "INSERT INTO assistant_wake_phrases (assistant_id, phrase_number, phrase_text)
             VALUES (?1, ?2, ?3)",
            params![id.0, phrase_number, wake_phrase.phrase],
        )?;
        for (spelling_index, spelling) in wake_phrase.other_spellings.iter().enumerate() {
            transaction.execute(
                "INSERT INTO assistant_wake_phrase_spellings
                    (assistant_id, phrase_number, spelling_number, spelling_text)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id.0, phrase_number, spelling_index as i64 + 1, spelling],
            )?;
        }
    }
    if let Some(figure) = &new.figure {
        for (option, choice) in &figure.choices {
            transaction.execute(
                "INSERT INTO assistant_figure_choices (assistant_id, option_name, choice_name)
                 VALUES (?1, ?2, ?3)",
                params![id.0, option, choice],
            )?;
        }
    }
    if let AssistantDevices::Named(devices) = &new.devices {
        for device in devices {
            transaction.execute(
                "INSERT INTO assistant_devices (assistant_id, device_id) VALUES (?1, ?2)",
                params![id.0, device.0],
            )?;
        }
    }
    if let AssistantModules::Named(modules) = &new.modules {
        for module in modules {
            transaction.execute(
                "INSERT INTO assistant_modules (assistant_id, module_name) VALUES (?1, ?2)",
                params![id.0, module],
            )?;
        }
    }
    Ok(())
}

impl Assistant {
    fn from_new(id: AssistantId, new: NewAssistant) -> Self {
        Self {
            id,
            name: new.name,
            language: new.language,
            serves_guests: new.serves_guests,
            owner: new.owner,
            shared_with_household: new.shared_with_household,
            personality: new.personality,
            way_of_talking: new.way_of_talking,
            provider_name: new.provider_name,
            model_name: new.model_name,
            devices: new.devices,
            modules: new.modules,
            wake_phrases: new.wake_phrases,
            voice_id: new.voice_id,
            figure: new.figure,
        }
    }
}

impl From<Assistant> for NewAssistant {
    /// The assistant's fields, to change some of them and store it again.
    fn from(assistant: Assistant) -> Self {
        Self {
            name: assistant.name,
            language: assistant.language,
            serves_guests: assistant.serves_guests,
            owner: assistant.owner,
            shared_with_household: assistant.shared_with_household,
            personality: assistant.personality,
            way_of_talking: assistant.way_of_talking,
            provider_name: assistant.provider_name,
            model_name: assistant.model_name,
            devices: assistant.devices,
            modules: assistant.modules,
            wake_phrases: assistant.wake_phrases,
            voice_id: assistant.voice_id,
            figure: assistant.figure,
        }
    }
}

impl AssistantStore {
    /// Assistants on top of the database. `clock` stamps what is stored.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    /// Make an assistant. It gets a new id.
    pub fn create(&self, new: NewAssistant) -> Result<Assistant, PortError> {
        self.create_with(new, |_, _| Ok(()))
    }

    /// Make an assistant; `also` writes more in the same transaction, so a
    /// failure leaves no assistant.
    pub fn create_with(
        &self,
        new: NewAssistant,
        also: impl FnOnce(&rusqlite::Transaction<'_>, &AssistantId) -> rusqlite::Result<()>,
    ) -> Result<Assistant, PortError> {
        let id = AssistantId(new_id());
        let created_at = self.clock.now().0;
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO assistants (assistant_id, name, language, serves_guests,
                    owner_person_id, provider_name, model_name, on_every_device,
                    has_every_module, created_at, shared_with_household, personality_text,
                    voice_id, figure_id, way_of_talking_text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    id.0,
                    new.name,
                    new.language,
                    new.serves_guests,
                    new.owner.as_ref().map(|person| &person.0),
                    new.provider_name,
                    new.model_name,
                    matches!(new.devices, AssistantDevices::Every),
                    matches!(new.modules, AssistantModules::All),
                    created_at,
                    new.shared_with_household,
                    new.personality,
                    new.voice_id,
                    new.figure.as_ref().map(|figure| &figure.figure_id),
                    new.way_of_talking,
                ],
            )?;
            insert_parts(&transaction, &id, &new)?;
            also(&transaction, &id)?;
            transaction.commit()
        })?;
        Ok(Assistant::from_new(id, new))
    }

    /// Replace everything an assistant is set to: its fields, wake phrases,
    /// devices, modules and figure. `None` when there is none with this id.
    pub fn update(
        &self,
        id: &AssistantId,
        new: NewAssistant,
    ) -> Result<Option<Assistant>, PortError> {
        Ok(match self.update_with(id, new, None, |_, _| Ok(()))? {
            Guarded::Done(assistant) => Some(assistant),
            Guarded::NotFound | Guarded::NotOwned => None,
        })
    }

    /// Replace an assistant; `also` writes more in the same transaction, so a
    /// failure leaves the assistant unchanged. With `required_owner`, the
    /// owner is read in the same transaction and a different one is refused.
    pub fn update_with(
        &self,
        id: &AssistantId,
        new: NewAssistant,
        required_owner: Option<&PersonId>,
        also: impl FnOnce(&rusqlite::Transaction<'_>, &AssistantId) -> rusqlite::Result<()>,
    ) -> Result<Guarded<Assistant>, PortError> {
        self.update_merging(id, required_owner, |_| new, also)
    }

    /// Like `update_with`, but the assistant to store is computed by `merge`
    /// from the row read inside the same transaction, so what the caller keeps
    /// from the stored row is never older than the write.
    pub fn update_merging(
        &self,
        id: &AssistantId,
        required_owner: Option<&PersonId>,
        merge: impl FnOnce(&Assistant) -> NewAssistant,
        also: impl FnOnce(&rusqlite::Transaction<'_>, &AssistantId) -> rusqlite::Result<()>,
    ) -> Result<Guarded<Assistant>, PortError> {
        let found = self.db.with(|connection| {
            let transaction = connection.transaction()?;
            match owner_check(&transaction, id, required_owner)? {
                Guarded::Done(()) => {}
                Guarded::NotFound => return Ok(Guarded::NotFound),
                Guarded::NotOwned => return Ok(Guarded::NotOwned),
            }
            let row = transaction
                .query_row(
                    &format!("SELECT {ASSISTANT_COLUMNS} FROM assistants WHERE assistant_id = ?1"),
                    [&id.0],
                    read_assistant,
                )
                .optional()?;
            let Some(current) = complete(&transaction, row.into_iter().collect())?
                .into_iter()
                .next()
            else {
                return Ok(Guarded::NotFound);
            };
            let new = merge(&current);
            let changed = transaction.execute(
                "UPDATE assistants SET name = ?2, language = ?3, serves_guests = ?4,
                    owner_person_id = ?5, provider_name = ?6, model_name = ?7,
                    on_every_device = ?8, has_every_module = ?9, shared_with_household = ?10,
                    personality_text = ?11, voice_id = ?12, figure_id = ?13,
                    way_of_talking_text = ?14
                 WHERE assistant_id = ?1",
                params![
                    id.0,
                    new.name,
                    new.language,
                    new.serves_guests,
                    new.owner.as_ref().map(|person| &person.0),
                    new.provider_name,
                    new.model_name,
                    matches!(new.devices, AssistantDevices::Every),
                    matches!(new.modules, AssistantModules::All),
                    new.shared_with_household,
                    new.personality,
                    new.voice_id,
                    new.figure.as_ref().map(|figure| &figure.figure_id),
                    new.way_of_talking,
                ],
            )?;
            if changed == 0 {
                return Ok(Guarded::NotFound);
            }
            for table in [
                "assistant_wake_phrase_spellings",
                "assistant_wake_phrases",
                "assistant_figure_choices",
                "assistant_devices",
                "assistant_modules",
            ] {
                transaction.execute(
                    &format!("DELETE FROM {table} WHERE assistant_id = ?1"),
                    [&id.0],
                )?;
            }
            insert_parts(&transaction, id, &new)?;
            also(&transaction, id)?;
            transaction.commit()?;
            Ok(Guarded::Done(Assistant::from_new(id.clone(), new)))
        })?;
        Ok(found)
    }

    /// What a device is told about its assistants: the ones assigned to it and
    /// the ones on every device.
    pub fn assigned_to(&self, device: &DeviceId) -> Result<Vec<AssignedAssistant>, PortError> {
        Ok(Self::assigned(&self.for_device(device)?))
    }

    /// What a device is told about the given assistants, which the caller read
    /// once (for example with `for_device`).
    pub fn assigned(assistants: &[Assistant]) -> Vec<AssignedAssistant> {
        assistants
            .iter()
            .map(|assistant| AssignedAssistant {
                assistant: assistant.id.clone(),
                name: assistant.name.clone(),
                wake_phrases: assistant
                    .wake_phrases
                    .iter()
                    .map(|phrase| AssignedWakePhrase {
                        spellings: phrase.spellings(),
                    })
                    .collect(),
            })
            .collect()
    }

    /// One assistant. `None` when there is none with this id.
    pub fn get(&self, id: &AssistantId) -> Result<Option<Assistant>, PortError> {
        self.db.with(|connection| {
            let row = connection
                .query_row(
                    &format!("SELECT {ASSISTANT_COLUMNS} FROM assistants WHERE assistant_id = ?1"),
                    [&id.0],
                    read_assistant,
                )
                .optional()?;
            Ok(complete(connection, row.into_iter().collect())?
                .into_iter()
                .next())
        })
    }

    /// Every assistant, oldest first.
    pub fn list(&self) -> Result<Vec<Assistant>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(&format!(
                "SELECT {ASSISTANT_COLUMNS} FROM assistants ORDER BY created_at, rowid"
            ))?;
            let rows = statement
                .query_map([], read_assistant)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            complete(connection, rows)
        })
    }

    /// The assistants on a device: the ones assigned to it and the ones on every device.
    pub fn for_device(&self, device: &DeviceId) -> Result<Vec<Assistant>, PortError> {
        Ok(self
            .list()?
            .into_iter()
            .filter(|assistant| assistant.devices.contains(device))
            .collect())
    }

    /// Remove an assistant. `false` when there is none with this id. The last
    /// remaining assistant is not removed: that is refused.
    pub fn remove(&self, id: &AssistantId) -> Result<bool, PortError> {
        Ok(matches!(self.remove_checked(id, None)?, Guarded::Done(())))
    }

    /// Remove an assistant. With `required_owner`, the owner is read in the
    /// same transaction and a different one is refused.
    pub fn remove_checked(
        &self,
        id: &AssistantId,
        required_owner: Option<&PersonId>,
    ) -> Result<Guarded<()>, PortError> {
        let result = self.db.with(|connection| {
            let transaction = connection.transaction()?;
            match owner_check(&transaction, id, required_owner)? {
                Guarded::Done(()) => {}
                Guarded::NotFound => return Ok(Some(Guarded::NotFound)),
                Guarded::NotOwned => return Ok(Some(Guarded::NotOwned)),
            }
            let count: i64 =
                transaction.query_row("SELECT count(*) FROM assistants", [], |r| r.get(0))?;
            let exists: bool = transaction.query_row(
                "SELECT EXISTS (SELECT 1 FROM assistants WHERE assistant_id = ?1)",
                [&id.0],
                |r| r.get(0),
            )?;
            if exists && count <= 1 {
                return Ok(None);
            }
            let removed =
                transaction.execute("DELETE FROM assistants WHERE assistant_id = ?1", [&id.0])?;
            transaction.commit()?;
            Ok(Some(if removed > 0 {
                Guarded::Done(())
            } else {
                Guarded::NotFound
            }))
        })?;
        result.ok_or_else(|| PortError::refused("the last assistant cannot be removed"))
    }
}

/// What a write that checks the owner did.
#[derive(Debug, PartialEq, Eq)]
pub enum Guarded<T> {
    Done(T),
    NotFound,
    /// The owner is not the required one.
    NotOwned,
}

/// Read the owner inside the transaction: `NotOwned` when `required_owner` is
/// given and the assistant has another owner.
fn owner_check(
    transaction: &rusqlite::Transaction<'_>,
    id: &AssistantId,
    required_owner: Option<&PersonId>,
) -> rusqlite::Result<Guarded<()>> {
    let Some(required) = required_owner else {
        return Ok(Guarded::Done(()));
    };
    let owner: Option<Option<String>> = transaction
        .query_row(
            "SELECT owner_person_id FROM assistants WHERE assistant_id = ?1",
            [&id.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(match owner {
        None => Guarded::NotFound,
        Some(owner) if owner.as_deref() == Some(required.0.as_str()) => Guarded::Done(()),
        Some(_) => Guarded::NotOwned,
    })
}
