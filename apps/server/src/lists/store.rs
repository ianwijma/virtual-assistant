//! The lists tables. A list event goes into the event log and into these tables together.

use std::sync::Arc;

use heem_core::lists::{
    LIST_CREATED, LIST_EVENT_PREFIX, LIST_ITEM_ADDED, LIST_ITEM_CHANGED, LIST_KIND_CHANGED,
    ListCreated, ListItemAdded, ListItemChanged, ListKindChanged, item_key, kind_name, list_key,
    parse_kind, valid_id,
};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::ports::lists::{ListItem, ListKind, ListSummary};
use heem_core::ports::permission::Owner;
use heem_protocol::ids::{ListId, LogId, PersonId, Timestamp, Version};
use rusqlite::{OptionalExtension, Transaction, params};

use crate::db::Database;
use crate::db::event_log::append_in;

/// The lists tables of the database.
pub struct SqliteListStore {
    db: Database,
    clock: Arc<dyn Clock>,
}

/// What a log says about who owns the lists in it.
fn owner_of_log(log: &LogId) -> Option<&PersonId> {
    match log {
        LogId::Household => None,
        LogId::Person(person) => Some(person),
    }
}

/// An event that does not fit the lists: nothing is written.
fn invalid() -> Appended {
    Appended::Refused {
        current: None,
        version: Version(0),
    }
}

impl SqliteListStore {
    /// A store over the database.
    pub fn new(db: Database, clock: Arc<dyn Clock>) -> Self {
        Self { db, clock }
    }

    /// Add a list event to `log` and to the tables, in one transaction.
    ///
    /// An event that is stale, a resend or does not fit the lists is returned as the
    /// event log says, and nothing is written.
    ///
    /// An edit from a device (`change` set) must say which version it saw
    /// (`based_on`). An edit made on the server (`change: None`, a tool) is a fresh
    /// change accepted now and needs none.
    pub fn record(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        let at = self.clock.now();
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let appended = append_in(&transaction, log, at, &event)?;
            if matches!(appended, Appended::Stored(_)) {
                let blind_edit = event.change.is_some()
                    && event.based_on.is_none()
                    && matches!(event.kind.as_str(), LIST_ITEM_CHANGED | LIST_KIND_CHANGED);
                if blind_edit || !apply(&transaction, log, at, &event)? {
                    // Dropping the transaction rolls the log entry back too.
                    return Ok(invalid());
                }
            }
            transaction.commit()?;
            Ok(appended)
        })
    }

    /// The lists in the household and the private lists of `person`.
    pub fn visible_lists(&self, person: Option<&PersonId>) -> Result<Vec<ListSummary>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT list_id, list_name, list_kind, owner_person_id FROM lists
                 WHERE owner_person_id IS NULL OR owner_person_id = ?1
                 ORDER BY created_at, list_id",
            )?;
            statement
                .query_map(params![person.map(|p| &p.0)], summary_row)?
                .collect()
        })
    }

    /// One list, wherever it lives.
    pub fn list(&self, list: &ListId) -> Result<Option<ListSummary>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT list_id, list_name, list_kind, owner_person_id FROM lists
                     WHERE list_id = ?1",
                    params![list.0],
                    summary_row,
                )
                .optional()
        })
    }

    /// The items of a list, in order.
    pub fn items(&self, list: &ListId) -> Result<Vec<ListItem>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT item_id, item_text, ticked, added_by_person_id, added_at FROM list_items
                 WHERE list_id = ?1 ORDER BY position",
            )?;
            statement
                .query_map(params![list.0], |row| {
                    Ok(ListItem {
                        id: row.get(0)?,
                        text: row.get(1)?,
                        done: row.get::<_, i64>(2)? != 0,
                        added_by: row.get::<_, Option<String>>(3)?.map(PersonId),
                        added_at: Timestamp(row.get(4)?),
                    })
                })?
                .collect()
        })
    }
}

fn summary_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ListSummary> {
    let kind: String = row.get(2)?;
    Ok(ListSummary {
        id: ListId(row.get(0)?),
        name: row.get(1)?,
        kind: parse_kind(&kind).unwrap_or(ListKind::Checklist),
        owner: match row.get::<_, Option<String>>(3)? {
            Some(person) => Owner::Person(PersonId(person)),
            None => Owner::Household,
        },
    })
}

/// Whether the list exists and lives in this log.
fn list_in_log(
    transaction: &Transaction<'_>,
    log: &LogId,
    list: &ListId,
) -> rusqlite::Result<bool> {
    let found: Option<i64> = transaction
        .query_row(
            "SELECT 1 FROM lists WHERE list_id = ?1 AND owner_person_id IS ?2",
            params![list.0, owner_of_log(log).map(|p| &p.0)],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

fn item_exists(transaction: &Transaction<'_>, list: &ListId, item: &str) -> rusqlite::Result<bool> {
    let found: Option<i64> = transaction
        .query_row(
            "SELECT 1 FROM list_items WHERE list_id = ?1 AND item_id = ?2",
            params![list.0, item],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

/// Write a stored event into the tables. `false` when the event does not fit.
fn apply(
    transaction: &Transaction<'_>,
    log: &LogId,
    at: Timestamp,
    event: &NewEvent,
) -> rusqlite::Result<bool> {
    if !event.kind.starts_with(LIST_EVENT_PREFIX) {
        return Ok(false);
    }
    let Some(record_key) = event.record_key.as_deref() else {
        return Ok(false);
    };
    if !record_key.starts_with("list:") {
        return Ok(false);
    }
    let data = event.data.clone();
    let by = event.by.as_ref().map(|person| &person.0);
    match event.kind.as_str() {
        LIST_CREATED => {
            let Ok(created) = serde_json::from_value::<ListCreated>(data) else {
                return Ok(false);
            };
            let Some(kind) = parse_kind(&created.list_kind) else {
                return Ok(false);
            };
            if !valid_id(&created.list_id.0)
                || record_key != list_key(&created.list_id)
                || list_exists(transaction, &created.list_id)?
            {
                return Ok(false);
            }
            transaction.execute(
                "INSERT INTO lists (list_id, owner_person_id, list_name, list_kind,
                                    created_by_person_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    created.list_id.0,
                    owner_of_log(log).map(|p| &p.0),
                    created.list_name,
                    kind_name(kind),
                    by,
                    at.0
                ],
            )?;
            Ok(true)
        }
        LIST_ITEM_ADDED => {
            let Ok(added) = serde_json::from_value::<ListItemAdded>(data) else {
                return Ok(false);
            };
            if !valid_id(&added.list_id.0)
                || !valid_id(&added.item_id)
                || record_key != item_key(&added.list_id, &added.item_id)
                || !list_in_log(transaction, log, &added.list_id)?
                || item_exists(transaction, &added.list_id, &added.item_id)?
            {
                return Ok(false);
            }
            let position: i64 = transaction.query_row(
                "SELECT COALESCE(MAX(position), 0) + 1 FROM list_items WHERE list_id = ?1",
                params![added.list_id.0],
                |row| row.get(0),
            )?;
            transaction.execute(
                "INSERT INTO list_items (list_id, item_id, item_text, ticked, position,
                                         added_by_person_id, added_at)
                 VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6)",
                params![
                    added.list_id.0,
                    added.item_id,
                    added.item_text,
                    position,
                    by,
                    at.0
                ],
            )?;
            Ok(true)
        }
        LIST_ITEM_CHANGED => {
            let Ok(changed) = serde_json::from_value::<ListItemChanged>(data) else {
                return Ok(false);
            };
            if !valid_id(&changed.list_id.0)
                || !valid_id(&changed.item_id)
                || record_key != item_key(&changed.list_id, &changed.item_id)
                || !list_in_log(transaction, log, &changed.list_id)?
                || !item_exists(transaction, &changed.list_id, &changed.item_id)?
            {
                return Ok(false);
            }
            transaction.execute(
                "UPDATE list_items
                 SET item_text = COALESCE(?3, item_text), ticked = COALESCE(?4, ticked)
                 WHERE list_id = ?1 AND item_id = ?2",
                params![
                    changed.list_id.0,
                    changed.item_id,
                    changed.item_text,
                    changed.ticked
                ],
            )?;
            Ok(true)
        }
        LIST_KIND_CHANGED => {
            let Ok(changed) = serde_json::from_value::<ListKindChanged>(data) else {
                return Ok(false);
            };
            let Some(kind) = parse_kind(&changed.list_kind) else {
                return Ok(false);
            };
            if !valid_id(&changed.list_id.0)
                || record_key != list_key(&changed.list_id)
                || !list_in_log(transaction, log, &changed.list_id)?
            {
                return Ok(false);
            }
            transaction.execute(
                "UPDATE lists SET list_kind = ?2 WHERE list_id = ?1",
                params![changed.list_id.0, kind_name(kind)],
            )?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn list_exists(transaction: &Transaction<'_>, list: &ListId) -> rusqlite::Result<bool> {
    let found: Option<i64> = transaction
        .query_row(
            "SELECT 1 FROM lists WHERE list_id = ?1",
            params![list.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}
