//! The lists tables. A list event goes into the event log and into these tables together.

use std::sync::Arc;

use heem_core::lists::{
    LIST_CREATED, LIST_DELETED, LIST_EVENT_PREFIX, LIST_ITEM_ADDED, LIST_ITEM_CHANGED,
    LIST_ITEM_REMOVED, LIST_KIND_CHANGED, LIST_RENAMED, ListCreated, ListDeleted, ListItemAdded,
    ListItemChanged, ListItemRemoved, ListKindChanged, ListRenamed, item_key, kind_name, list_key,
    parse_kind, valid_id,
};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::ports::lists::{ListItem, ListKind, ListSummary};
use heem_core::ports::permission::Owner;
use heem_protocol::ids::{ChangeId, ListId, LogId, PersonId, Timestamp, Version};
use rusqlite::{OptionalExtension, Transaction, params};

use crate::db::event_log::append_in;
use crate::db::{Database, log_key};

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

/// The kinds that change something that exists. A device must say which version it saw.
fn is_versioned_edit(kind: &str) -> bool {
    matches!(
        kind,
        LIST_ITEM_CHANGED | LIST_KIND_CHANGED | LIST_RENAMED | LIST_DELETED | LIST_ITEM_REMOVED
    )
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
    ///
    /// A device edit of an item that says `Version(0)` was made on the item as the
    /// device added it, which the device never saw from the server. It stands only when
    /// the add the edit names (`added_by_change`) is the add the server accepted, and the
    /// item has not changed since. Otherwise it is refused like any stale edit.
    ///
    /// A device edit of an item or a list must be based on exactly the version the
    /// record has now. A claimed future version is as stale as an old one.
    ///
    /// A `list.created` for a list that exists is refused with that list as it stands.
    pub fn record(&self, log: &LogId, mut event: NewEvent) -> Result<Appended, PortError> {
        if event.kind == LIST_ITEM_CHANGED
            && serde_json::from_value::<ListItemChanged>(event.data.clone())
                .is_ok_and(|changed| changed.item_text.is_none() && changed.ticked.is_none())
        {
            // An edit that changes nothing leaves no event and no version.
            return Ok(invalid());
        }
        let at = self.clock.now();
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            if event.change.is_some()
                && event.kind == LIST_ITEM_CHANGED
                && event.based_on == Some(Version(0))
                && let Some(record_key) = event.record_key.as_deref()
                && let Some(added_by) =
                    serde_json::from_value::<ListItemChanged>(event.data.clone())
                        .ok()
                        .and_then(|changed| changed.added_by_change)
                && let Some(added_at) =
                    unchanged_since_add(&transaction, log, record_key, &added_by)?
            {
                event.based_on = Some(added_at);
            }
            // The same for the other edits: a `Version(0)` edit that names the device's
            // own latest change to the record stands while that change is still the latest.
            if event.change.is_some()
                && event.based_on == Some(Version(0))
                && matches!(
                    event.kind.as_str(),
                    LIST_KIND_CHANGED | LIST_RENAMED | LIST_DELETED | LIST_ITEM_REMOVED
                )
                && let Some(record_key) = event.record_key.as_deref()
                && let Some(named) = based_on_change_of(&event)
                && let Some(latest) = unchanged_since_change(&transaction, log, record_key, &named)?
            {
                event.based_on = Some(latest);
            }
            // A resend is answered by the event log as a duplicate, before any of this.
            if !is_resend(&transaction, log, &event)? {
                if event.change.is_some()
                    && is_versioned_edit(&event.kind)
                    && let Some(based_on) = event.based_on
                    && let Some(record_key) = event.record_key.as_deref()
                {
                    let current = current_version(&transaction, log, record_key)?;
                    if current != based_on {
                        return Ok(Appended::Refused {
                            current: current_row(&transaction, log, record_key)?,
                            version: current,
                        });
                    }
                }
                if event.change.is_some()
                    && event.kind == LIST_ITEM_ADDED
                    && let Some(record_key) = event.record_key.as_deref()
                    && let Ok(added) = serde_json::from_value::<ListItemAdded>(event.data.clone())
                    && record_key == item_key(&added.list_id, &added.item_id)
                    && list_in_log(&transaction, log, &added.list_id)?
                    && item_exists(&transaction, &added.list_id, &added.item_id)?
                {
                    return Ok(Appended::Refused {
                        current: current_row(&transaction, log, record_key)?,
                        version: current_version(&transaction, log, record_key)?,
                    });
                }
                if event.kind == LIST_CREATED
                    && let Ok(created) = serde_json::from_value::<ListCreated>(event.data.clone())
                    && list_exists(&transaction, &created.list_id)?
                {
                    let key = list_key(&created.list_id);
                    return Ok(Appended::Refused {
                        current: current_row(&transaction, log, &key)?,
                        version: current_version(&transaction, log, &key)?,
                    });
                }
            }
            let mut appended = append_in(&transaction, log, at, &event)?;
            if let Appended::Refused { current, .. } = &mut appended
                && let Some(record_key) = event.record_key.as_deref()
                && let Some(row) = current_row(&transaction, log, record_key)?
            {
                *current = Some(row);
            }
            if matches!(appended, Appended::Stored(_)) {
                let blind_edit = event.change.is_some()
                    && event.based_on.is_none()
                    && is_versioned_edit(&event.kind);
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

/// The version of a record in a log now, `Version(0)` when it has none.
fn current_version(
    transaction: &Transaction<'_>,
    log: &LogId,
    record_key: &str,
) -> rusqlite::Result<Version> {
    let current: Option<i64> = transaction
        .query_row(
            "SELECT version FROM record_versions WHERE log = ?1 AND record_key = ?2",
            params![log_key(log), record_key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(Version(current.unwrap_or(0) as u64))
}

/// Whether the log already holds an event with this event's change id.
fn is_resend(
    transaction: &Transaction<'_>,
    log: &LogId,
    event: &NewEvent,
) -> rusqlite::Result<bool> {
    let Some(change) = &event.change else {
        return Ok(false);
    };
    let found: Option<i64> = transaction
        .query_row(
            "SELECT seq FROM events WHERE log = ?1 AND change_id = ?2",
            params![log_key(log), change.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

/// The version an item has right after its add, when nothing changed it since: the
/// position of the `list.item_added` event that came with the change id `added_by`, if
/// that is also the item's current version.
fn unchanged_since_add(
    transaction: &Transaction<'_>,
    log: &LogId,
    record_key: &str,
    added_by: &ChangeId,
) -> rusqlite::Result<Option<Version>> {
    let key = log_key(log);
    let current = current_version(transaction, log, record_key)?.0 as i64;
    let current = Some(current);
    let added: Option<i64> = transaction
        .query_row(
            "SELECT seq FROM events
             WHERE log = ?1 AND record_key = ?2 AND change_id = ?3",
            // The named change is the device's latest change to the item: its add,
            // or an edit of it that came after the add.
            params![key, record_key, added_by.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(match (current, added) {
        (Some(current), Some(added)) if current == added => Some(Version(added as u64)),
        _ => None,
    })
}

/// The change id a list or item edit names as the device's own latest change to the record.
fn based_on_change_of(event: &NewEvent) -> Option<ChangeId> {
    let data = event.data.clone();
    match event.kind.as_str() {
        LIST_KIND_CHANGED => {
            serde_json::from_value::<ListKindChanged>(data)
                .ok()?
                .based_on_change
        }
        LIST_RENAMED => {
            serde_json::from_value::<ListRenamed>(data)
                .ok()?
                .based_on_change
        }
        LIST_DELETED => {
            serde_json::from_value::<ListDeleted>(data)
                .ok()?
                .based_on_change
        }
        LIST_ITEM_REMOVED => {
            serde_json::from_value::<ListItemRemoved>(data)
                .ok()?
                .based_on_change
        }
        _ => None,
    }
}

/// The version a record has right after the event that came with the change id `named`,
/// when nothing changed it since: that event's position, if it is also the record's
/// current version.
fn unchanged_since_change(
    transaction: &Transaction<'_>,
    log: &LogId,
    record_key: &str,
    named: &ChangeId,
) -> rusqlite::Result<Option<Version>> {
    let current = current_version(transaction, log, record_key)?.0 as i64;
    let found: Option<i64> = transaction
        .query_row(
            "SELECT seq FROM events WHERE log = ?1 AND record_key = ?2 AND change_id = ?3",
            params![log_key(log), record_key, named.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found
        .filter(|seq| *seq == current)
        .map(|seq| Version(seq as u64)))
}

/// The row the tables hold now for a list or item record key, as the refusal's current
/// value. `None` when the key is not a list key, the row is gone, or its list does not
/// belong to `log` (a refusal must not show another log's row).
fn current_row(
    transaction: &Transaction<'_>,
    log: &LogId,
    record_key: &str,
) -> rusqlite::Result<Option<serde_json::Value>> {
    let Some(rest) = record_key.strip_prefix("list:") else {
        return Ok(None);
    };
    let list_part = rest.split_once("/item:").map_or(rest, |(list, _)| list);
    if !list_in_log(transaction, log, &ListId(list_part.to_string()))? {
        return Ok(None);
    }
    if let Some((list, item)) = rest.split_once("/item:") {
        return transaction
            .query_row(
                "SELECT item_text, ticked FROM list_items WHERE list_id = ?1 AND item_id = ?2",
                params![list, item],
                |row| {
                    Ok(serde_json::json!({
                        "list_id": list,
                        "item_id": item,
                        "item_text": row.get::<_, String>(0)?,
                        "ticked": row.get::<_, i64>(1)? != 0,
                    }))
                },
            )
            .optional();
    }
    transaction
        .query_row(
            "SELECT list_name, list_kind FROM lists WHERE list_id = ?1",
            params![rest],
            |row| {
                Ok(serde_json::json!({
                    "list_id": rest,
                    "list_name": row.get::<_, String>(0)?,
                    "list_kind": row.get::<_, String>(1)?,
                }))
            },
        )
        .optional()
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
        LIST_RENAMED => {
            let Ok(renamed) = serde_json::from_value::<ListRenamed>(data) else {
                return Ok(false);
            };
            if !valid_id(&renamed.list_id.0)
                || record_key != list_key(&renamed.list_id)
                || !list_in_log(transaction, log, &renamed.list_id)?
            {
                return Ok(false);
            }
            transaction.execute(
                "UPDATE lists SET list_name = ?2 WHERE list_id = ?1",
                params![renamed.list_id.0, renamed.list_name],
            )?;
            Ok(true)
        }
        LIST_DELETED => {
            let Ok(deleted) = serde_json::from_value::<ListDeleted>(data) else {
                return Ok(false);
            };
            if !valid_id(&deleted.list_id.0)
                || record_key != list_key(&deleted.list_id)
                || !list_in_log(transaction, log, &deleted.list_id)?
            {
                return Ok(false);
            }
            transaction.execute(
                "DELETE FROM list_items WHERE list_id = ?1",
                params![deleted.list_id.0],
            )?;
            transaction.execute(
                "DELETE FROM lists WHERE list_id = ?1",
                params![deleted.list_id.0],
            )?;
            Ok(true)
        }
        LIST_ITEM_REMOVED => {
            let Ok(removed) = serde_json::from_value::<ListItemRemoved>(data) else {
                return Ok(false);
            };
            if !valid_id(&removed.list_id.0)
                || !valid_id(&removed.item_id)
                || record_key != item_key(&removed.list_id, &removed.item_id)
                || !list_in_log(transaction, log, &removed.list_id)?
                || !item_exists(transaction, &removed.list_id, &removed.item_id)?
            {
                return Ok(false);
            }
            transaction.execute(
                "DELETE FROM list_items WHERE list_id = ?1 AND item_id = ?2",
                params![removed.list_id.0, removed.item_id],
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
