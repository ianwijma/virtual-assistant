//! The assistants of the household, kept in the database.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_modules::AssistantModules;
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
    /// The AI provider, for example `openrouter`.
    pub provider_name: String,
    /// The model at that provider.
    pub model_name: String,
    /// The devices it is on.
    pub devices: AssistantDevices,
    /// The modules it has.
    pub modules: AssistantModules,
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
            provider_name: provider_name.into(),
            model_name: model_name.into(),
            devices: AssistantDevices::Every,
            modules: AssistantModules::All,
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
    /// The AI provider.
    pub provider_name: String,
    /// The model at that provider.
    pub model_name: String,
    /// The devices it is on.
    pub devices: AssistantDevices,
    /// The modules it has.
    pub modules: AssistantModules,
}

/// The assistants kept in the database.
pub struct AssistantStore {
    db: Database,
    clock: Arc<dyn Clock>,
}

/// The columns of an assistant, in the order `read_assistant` reads them.
const ASSISTANT_COLUMNS: &str = "assistant_id, name, language, serves_guests, owner_person_id,
     provider_name, model_name, on_every_device, has_every_module,
     shared_with_household, personality_text";

/// An assistant row, before its devices and modules are read.
struct StoredAssistant {
    assistant: Assistant,
    on_every_device: bool,
    has_every_module: bool,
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
            provider_name: row.get(5)?,
            model_name: row.get(6)?,
            devices: AssistantDevices::Every,
            modules: AssistantModules::All,
        },
        on_every_device: row.get(7)?,
        has_every_module: row.get(8)?,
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
            let mut statement = connection
                .prepare("SELECT device_id FROM assistant_devices WHERE assistant_id = ?1")?;
            let devices = statement
                .query_map([&assistant.id.0], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<BTreeSet<_>>>()?;
            assistant.devices =
                AssistantDevices::Named(devices.into_iter().map(DeviceId).collect());
        }
        if !row.has_every_module {
            let mut statement = connection
                .prepare("SELECT module_name FROM assistant_modules WHERE assistant_id = ?1")?;
            let modules = statement
                .query_map([&assistant.id.0], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<BTreeSet<_>>>()?;
            assistant.modules = AssistantModules::Named(modules);
        }
        assistants.push(assistant);
    }
    Ok(assistants)
}

impl AssistantStore {
    /// Assistants on top of the database. `clock` stamps what is stored.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    /// Make an assistant. It gets a new id.
    pub fn create(&self, new: NewAssistant) -> Result<Assistant, PortError> {
        let id = AssistantId(new_id());
        let created_at = self.clock.now().0;
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO assistants (assistant_id, name, language, serves_guests,
                    owner_person_id, provider_name, model_name, on_every_device,
                    has_every_module, created_at, shared_with_household, personality_text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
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
                ],
            )?;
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
            transaction.commit()
        })?;
        Ok(Assistant {
            id,
            name: new.name,
            language: new.language,
            serves_guests: new.serves_guests,
            owner: new.owner,
            shared_with_household: new.shared_with_household,
            personality: new.personality,
            provider_name: new.provider_name,
            model_name: new.model_name,
            devices: new.devices,
            modules: new.modules,
        })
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
        let result = self.db.with(|connection| {
            let transaction = connection.transaction()?;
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
            Ok(Some(removed > 0))
        })?;
        result.ok_or_else(|| PortError::refused("the last assistant cannot be removed"))
    }
}
