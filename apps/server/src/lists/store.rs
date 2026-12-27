//! The lists tables. A list event goes into the event log and into these tables together.

use std::sync::Arc;

use heem_core::lists::{
    FIRST_SHOPPING_LIST, LIST_CREATED, LIST_DELETED, LIST_EVENT_PREFIX, LIST_ITEM_ADDED,
    LIST_ITEM_CHANGED, LIST_ITEM_REMOVED, LIST_KIND_CHANGED, LIST_MOVED_IN, LIST_MOVED_OUT,
    LIST_RENAMED, ListCreated, ListDeleted, ListItemAdded, ListItemChanged, ListItemRemoved,
    ListKindChanged, ListMovedIn, ListMovedOut, ListRenamed, MovedListItem, item_key, kind_name,
    list_key, parse_kind, valid_id,
};
use heem_core::lists::{SharePerson, is_item_change};
use heem_core::ports::PortError;
use heem_core::ports::clock::Clock;
use heem_core::ports::event_log::{Appended, NewEvent};
use heem_core::ports::lists::{ListItem, ListKind, ListSummary};
use heem_core::ports::permission::Owner;
use heem_protocol::ids::{ChangeId, ListId, LogId, PersonId, Seq, Timestamp, Version};
use heem_protocol::sync::ShareStarted;
use rusqlite::{OptionalExtension, Transaction, params};

use crate::db::event_log::append_in;
use crate::db::shares::{ShareChange, end_all_shares_in, may_change_in, owner_is_here, share_in};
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
    ///
    /// A `list.moved_out` moves the list to the log it names (see `move_list`). Only the
    /// server writes `list.moved_in`, so one pushed is refused.
    ///
    /// A change of a list that is no longer in `log`, from the person who moved it, is
    /// written to the log the list is in now. From anyone else it is refused.
    pub fn record(&self, log: &LogId, mut event: NewEvent) -> Result<Appended, PortError> {
        if event.kind == LIST_MOVED_IN {
            return Ok(invalid());
        }
        if event.kind == LIST_MOVED_OUT {
            return self.move_list(log, &event);
        }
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
            let moved_to = log_after_move(&transaction, log, &event)?;
            let origin = log;
            let log = moved_to.as_ref().unwrap_or(log);
            // Checked in the transaction of the write, so a change that arrives while its
            // share ends is either in the list before the end, or not at all.
            if !may_write_in(&transaction, log, &event)? {
                return Ok(invalid());
            }
            // A change is accepted once, wherever its list was then. A resend of a change
            // that any log the list has been in already holds is a duplicate, even after
            // the list moved (and moved back), so it cannot bring back what was removed in
            // the meantime.
            if event.kind != LIST_CREATED
                && let Some(change) = &event.change
                && let Some(record_key) = event.record_key.as_deref()
                && let Some(list) = list_of_key(record_key)
                && let Some(seq) = transaction
                    .query_row(
                        "SELECT seq FROM events WHERE change_id = ?1 AND log != ?2 AND log IN (
                             SELECT from_log FROM list_moves WHERE list_id = ?3
                             UNION SELECT to_log FROM list_moves WHERE list_id = ?3)",
                        params![change.0, log_key(log), list.0],
                        |row| row.get::<_, i64>(0),
                    )
                    .optional()?
            {
                return Ok(Appended::Duplicate(Seq(seq as u64)));
            }
            // The log the edit's base version comes from: the one the device names, or for
            // an edit redirected after a move, the log the list left. A `Version(0)` base
            // is settled below against the log the edit goes to.
            let base_log = if event.based_on == Some(Version(0)) {
                None
            } else {
                base_log_of(&event).or_else(|| moved_to.as_ref().map(|_| origin.clone()))
            };
            // Only the household's log, the sender's own log and the log of the list itself,
            // which the sender may change, may be named: another person's log must not
            // confirm a guessed version.
            let named_forbidden = base_log_of(&event).is_some_and(|named| match &named {
                LogId::Household => false,
                LogId::Person(person) => named != *log && event.by.as_ref() != Some(person),
            });
            if event.change.is_some()
                && event.kind == LIST_ITEM_CHANGED
                && event.based_on == Some(Version(0))
                && let Some(record_key) = event.record_key.as_deref()
                && let Some(added_by) =
                    serde_json::from_value::<ListItemChanged>(event.data.clone())
                        .ok()
                        .and_then(|changed| changed.added_by_change)
                && let Some(added_at) = unchanged_since_add(
                    &transaction,
                    log,
                    record_key,
                    &added_by,
                    event.by.as_ref(),
                )?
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
                && let Some(latest) = unchanged_since_change(
                    &transaction,
                    log,
                    record_key,
                    &named,
                    event.by.as_ref(),
                )?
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
                    // A base version from another log, or from this log before the list
                    // left it and came back, says nothing about the version the record has
                    // here. It stands only when the record was at that version in its log
                    // when the list last left it and nothing has changed it since.
                    let from_elsewhere = base_log.as_ref().is_some_and(|from| from != log);
                    let may_have_returned = base_log.as_ref() == Some(log) && current != based_on;
                    let mut stands = !from_elsewhere && current == based_on;
                    if (from_elsewhere || may_have_returned)
                        && !named_forbidden
                        && let Some(from) = &base_log
                        && let Some(list) = list_of_key(record_key)
                        && current != Version(0)
                        && base_still_holds(&transaction, log, from, &list, record_key, based_on)?
                    {
                        stands = true;
                        event.based_on = Some(current);
                    }
                    if !stands || named_forbidden {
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

    /// Move a list to the log `list.moved_out` names, in one transaction: the
    /// `list.moved_out` goes to `log`, a `list.moved_in` with the items goes to the
    /// target log, the list's owner changes and the move is kept.
    ///
    /// Only the person who made a household list may make it private, and not the
    /// household's first "Shopping" list. Only the owner of a private list may share it
    /// with the household. Anything else is refused and nothing is written.
    fn move_list(&self, log: &LogId, event: &NewEvent) -> Result<Appended, PortError> {
        let Ok(moved) = serde_json::from_value::<ListMovedOut>(event.data.clone()) else {
            return Ok(invalid());
        };
        let (Some(by), Some(record_key)) = (event.by.as_ref(), event.record_key.as_deref()) else {
            return Ok(invalid());
        };
        if !valid_id(&moved.list_id.0) || record_key != list_key(&moved.list_id) {
            return Ok(invalid());
        }
        let at = self.clock.now();
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            if is_resend(&transaction, log, event)? {
                return append_in(&transaction, log, at, event);
            }
            let Some(list) = transaction
                .query_row(
                    "SELECT list_name, list_kind, created_by_person_id, created_at FROM lists
                     WHERE list_id = ?1 AND owner_person_id IS ?2",
                    params![moved.list_id.0, owner_of_log(log).map(|p| &p.0)],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, i64>(3)?,
                        ))
                    },
                )
                .optional()?
            else {
                return Ok(invalid());
            };
            let (list_name, list_kind, created_by, created_at) = list;
            let allowed = match (log, &moved.to_log) {
                (LogId::Household, LogId::Person(owner)) => {
                    owner == by
                        && created_by.as_deref() == Some(by.0.as_str())
                        && moved.list_id.0 != FIRST_SHOPPING_LIST
                }
                (LogId::Person(owner), LogId::Household) => owner == by,
                _ => false,
            };
            if !allowed {
                return Ok(invalid());
            }
            let appended = append_in(&transaction, log, at, event)?;
            if !matches!(appended, Appended::Stored(_)) {
                return Ok(appended);
            }
            let items: Vec<MovedListItem> = {
                let mut statement = transaction.prepare(
                    "SELECT item_id, item_text, ticked, added_by_person_id, added_at
                     FROM list_items WHERE list_id = ?1 ORDER BY position",
                )?;
                statement
                    .query_map(params![moved.list_id.0], |row| {
                        Ok(MovedListItem {
                            item_id: row.get(0)?,
                            item_text: row.get(1)?,
                            ticked: row.get::<_, i64>(2)? != 0,
                            added_by: row.get::<_, Option<String>>(3)?.map(PersonId),
                            added_at: Timestamp(row.get(4)?),
                        })
                    })?
                    .collect::<rusqlite::Result<_>>()?
            };
            // The arrival carries the move's change id, so an edit the device made
            // right after the move, naming the move, finds the arrival as its base.
            let arrived = NewEvent {
                change: event.change.clone(),
                kind: LIST_MOVED_IN.to_string(),
                record_key: Some(list_key(&moved.list_id)),
                based_on: None,
                creates_record: false,
                by: Some(by.clone()),
                data: serde_json::to_value(ListMovedIn {
                    list_id: moved.list_id.clone(),
                    list_name,
                    list_kind,
                    created_by: created_by.map(PersonId),
                    created_at: Timestamp(created_at),
                    items: items.clone(),
                })
                .unwrap_or_default(),
            };
            let Appended::Stored(arrived_at) =
                append_in(&transaction, &moved.to_log, at, &arrived)?
            else {
                return Ok(invalid());
            };
            // The items start at the version of the arrival in their new log.
            for item in &items {
                transaction.execute(
                    "INSERT INTO record_versions (log, record_key, version) VALUES (?1, ?2, ?3)
                     ON CONFLICT (log, record_key) DO UPDATE SET version = excluded.version",
                    params![
                        log_key(&moved.to_log),
                        item_key(&moved.list_id, &item.item_id),
                        arrived_at.0 as i64
                    ],
                )?;
            }
            transaction.execute(
                "UPDATE lists SET owner_person_id = ?2 WHERE list_id = ?1",
                params![moved.list_id.0, owner_of_log(&moved.to_log).map(|p| &p.0)],
            )?;
            transaction.execute(
                "INSERT INTO list_moves (list_id, from_log, to_log, moved_by_person_id, moved_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    moved.list_id.0,
                    log_key(log),
                    log_key(&moved.to_log),
                    by.0,
                    at.0
                ],
            )?;
            // Everyone has the list now: its shares with chosen persons end.
            if let LogId::Person(owner) = log {
                let key = list_key(&moved.list_id);
                end_all_shares_in(&transaction, owner, &key, true, Some(by), at)?;
            }
            transaction.commit()?;
            Ok(appended)
        })
    }

    /// The lists in the household, the private lists of `person`, and those that others
    /// share with them.
    pub fn visible_lists(&self, person: Option<&PersonId>) -> Result<Vec<ListSummary>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(concat!(
                "SELECT list_id, list_name, list_kind, owner_person_id FROM lists
                 WHERE owner_person_id IS NULL OR owner_person_id = ?1
                    OR EXISTS (SELECT 1 FROM shares
                               WHERE shares.owner = lists.owner_person_id
                                 AND shares.record_key = 'list:' || lists.list_id
                                 AND shares.shared_with = ?1 AND ",
                owner_is_here!(),
                ") ORDER BY created_at, list_id"
            ))?;
            statement
                .query_map(params![person.map(|p| &p.0)], summary_row)?
                .collect()
        })
    }

    /// The owner shares their private list with one person, or changes what that person
    /// may do. Refused for a list that is not the owner's, and for somebody who is not in
    /// the household.
    pub fn share(
        &self,
        list: &ListId,
        owner: &PersonId,
        with: &PersonId,
        may_change: bool,
    ) -> Result<ShareChange, PortError> {
        if owner == with || self.members()?.iter().all(|member| member.person != *with) {
            return Err(PortError::refused(
                "a list is shared with somebody else of the household",
            ));
        }
        let at = self.clock.now();
        let share = ShareStarted {
            owner: owner.clone(),
            record_key: list_key(list),
            shared_with: with.clone(),
            may_change,
        };
        // One transaction, so no share is left of a list that moves away just now.
        let change = self.db.with(|connection| {
            let transaction = connection.transaction()?;
            if !list_in_log(&transaction, &LogId::Person(owner.clone()), list)? {
                return Ok(None);
            }
            let change = share_in(&transaction, &share, at)?;
            transaction.commit()?;
            Ok(Some(change))
        })?;
        change.ok_or_else(|| {
            PortError::refused("only a private list can be shared, and only by its owner")
        })
    }

    /// End the share of a list with one person. `by` is who ends it: the owner, or that
    /// person. False when the list was not shared with them.
    pub fn end_share(
        &self,
        list: &ListId,
        owner: &PersonId,
        with: &PersonId,
        by: &PersonId,
    ) -> Result<bool, PortError> {
        let at = self.clock.now();
        self.db.end_share(owner, &list_key(list), with, by, at)
    }

    /// What a person may do with a list of `owner`, as [`Database::may_change_shared`].
    pub fn may_change_shared(
        &self,
        list: &ListId,
        owner: &PersonId,
        person: &PersonId,
    ) -> Result<Option<bool>, PortError> {
        self.db.may_change_shared(owner, &list_key(list), person)
    }

    /// Whether a person sees this list now: it is the household's, theirs, or shared with
    /// them.
    pub fn is_visible_to(&self, list: &ListId, person: &PersonId) -> Result<bool, PortError> {
        Ok(match self.list(list)?.map(|found| found.owner) {
            None => false,
            Some(Owner::Household) => true,
            Some(Owner::Person(owner)) => {
                owner == *person || self.may_change_shared(list, &owner, person)?.is_some()
            }
        })
    }

    /// The people of the household who are not removed.
    pub fn members(&self) -> Result<Vec<SharePerson>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT person_id, person_name FROM people
                 WHERE removed_at IS NULL ORDER BY invited_at, rowid",
            )?;
            statement
                .query_map([], |row| {
                    Ok(SharePerson {
                        person: PersonId(row.get(0)?),
                        name: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                    })
                })?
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
        self.db.with(|connection| list_items_in(connection, list))
    }

    /// The items of a list as `person` may see them: `None` when the list does not
    /// exist or is private to someone else who does not share it. The check and the read of the items
    /// happen in one transaction, so a list made private in between shows nothing.
    pub fn items_visible_to(
        &self,
        list: &ListId,
        person: Option<&PersonId>,
    ) -> Result<Option<Vec<ListItem>>, PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let owner: Option<Option<String>> = transaction
                .query_row(
                    "SELECT owner_person_id FROM lists WHERE list_id = ?1",
                    params![list.0],
                    |row| row.get(0),
                )
                .optional()?;
            let allowed = match owner {
                None => false,
                Some(None) => true,
                Some(Some(owner)) => match person {
                    None => false,
                    Some(person) if person.0 == owner => true,
                    Some(person) => {
                        let owner = PersonId(owner);
                        may_change_in(&transaction, &owner, &list_key(list), person)?.is_some()
                    }
                },
            };
            if !allowed {
                return Ok(None);
            }
            Ok(Some(list_items_in(&transaction, list)?))
        })
    }
}

fn list_items_in(
    connection: &rusqlite::Connection,
    list: &ListId,
) -> rusqlite::Result<Vec<ListItem>> {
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
}

/// Whether the person of this event may write it to `log`. In another person's log they
/// change only the items of a list whose owner lets them. An event without a person comes
/// from the server itself.
fn may_write_in(
    transaction: &Transaction<'_>,
    log: &LogId,
    event: &NewEvent,
) -> rusqlite::Result<bool> {
    let (LogId::Person(owner), Some(by)) = (log, &event.by) else {
        return Ok(true);
    };
    if by == owner {
        return Ok(true);
    }
    let Some(record_key) = event.record_key.as_deref() else {
        return Ok(false);
    };
    if !is_item_change(&event.kind) {
        return Ok(false);
    }
    Ok(may_change_in(transaction, owner, record_key, by)? == Some(true))
}

/// The list a record key is about: `list:<id>` or `list:<id>/item:<item>`.
fn list_of_key(record_key: &str) -> Option<ListId> {
    let rest = record_key.strip_prefix("list:")?;
    let list = rest.split_once("/item:").map_or(rest, |(list, _)| list);
    Some(ListId(list.to_string()))
}

/// Where a change of a list that has left `log` goes now. `Some` only for a change from a
/// device whose person moved the list out of `log`, when the list is in the household log
/// or in that person's own log. `None`: the change stays with `log`.
fn log_after_move(
    transaction: &Transaction<'_>,
    log: &LogId,
    event: &NewEvent,
) -> rusqlite::Result<Option<LogId>> {
    let (Some(by), Some(record_key)) = (event.by.as_ref(), event.record_key.as_deref()) else {
        return Ok(None);
    };
    if event.change.is_none() || event.kind == LIST_CREATED {
        return Ok(None);
    }
    let Some(list) = list_of_key(record_key) else {
        return Ok(None);
    };
    if list_in_log(transaction, log, &list)? {
        return Ok(None);
    }
    let moved_by_this_person: Option<i64> = transaction
        .query_row(
            "SELECT 1 FROM list_moves
             WHERE list_id = ?1 AND from_log = ?2 AND moved_by_person_id = ?3",
            params![list.0, log_key(log), by.0],
            |row| row.get(0),
        )
        .optional()?;
    if moved_by_this_person.is_none() {
        return Ok(None);
    }
    let owner: Option<Option<String>> = transaction
        .query_row(
            "SELECT owner_person_id FROM lists WHERE list_id = ?1",
            params![list.0],
            |row| row.get(0),
        )
        .optional()?;
    Ok(match owner {
        Some(None) => Some(LogId::Household),
        Some(Some(person)) if person == by.0 => Some(LogId::Person(PersonId(person))),
        _ => None,
    })
}

/// The log a list or item edit says its base version comes from, if it says.
fn base_log_of(event: &NewEvent) -> Option<LogId> {
    serde_json::from_value(event.data.get("based_on_log")?.clone()).ok()
}

/// The place in `log` of the `n`th (counting from 1) event of `kind` on the list's own key.
fn nth_move_event(
    transaction: &Transaction<'_>,
    log: &str,
    list: &ListId,
    kind: &str,
    n: usize,
) -> rusqlite::Result<Option<i64>> {
    transaction
        .query_row(
            "SELECT seq FROM events WHERE log = ?1 AND record_key = ?2 AND kind = ?3
             ORDER BY seq LIMIT 1 OFFSET ?4",
            params![log, list_key(list), kind, n as i64 - 1],
            |row| row.get(0),
        )
        .optional()
}

/// Whether an edit based on `based_on` in `base_log` still stands in `log`, where the list
/// is now. Versions are numbered per log, so a version means something only with its log.
/// It stands when the record had that version in `base_log` at the moment the list last
/// left it, and nothing has changed the record in any log the list has been in since.
fn base_still_holds(
    transaction: &Transaction<'_>,
    log: &LogId,
    base_log: &LogId,
    list: &ListId,
    record_key: &str,
    based_on: Version,
) -> rusqlite::Result<bool> {
    if !list_in_log(transaction, log, list)? {
        return Ok(false);
    }
    let moves: Vec<(String, String)> = {
        let mut statement = transaction.prepare(
            "SELECT from_log, to_log FROM list_moves WHERE list_id = ?1 ORDER BY move_id",
        )?;
        statement
            .query_map(params![list.0], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    let base = log_key(base_log);
    // Any departure from the named log may be the one the device's copy comes from.
    for left in (0..moves.len()).filter(|&at| moves[at].0 == base) {
        if holds_after_leaving(transaction, list, record_key, based_on, &moves, left)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `base_still_holds` for the departure from the named log that is `moves[left]`.
fn holds_after_leaving(
    transaction: &Transaction<'_>,
    list: &ListId,
    record_key: &str,
    based_on: Version,
    moves: &[(String, String)],
    left: usize,
) -> rusqlite::Result<bool> {
    let base = moves[left].0.clone();
    // The nth move out of (or in to) a log is its nth `list.moved_out` (`list.moved_in`).
    let outs = |up_to: usize, of: &str| moves[..=up_to].iter().filter(|m| m.0 == of).count();
    let ins = |up_to: usize, of: &str| moves[..=up_to].iter().filter(|m| m.1 == of).count();
    let Some(left_at) =
        nth_move_event(transaction, &base, list, LIST_MOVED_OUT, outs(left, &base))?
    else {
        return Ok(false);
    };
    // The record's version in `base_log` when the list left: its latest event there, or
    // the arrival of the list, which sets the version of its items.
    let at_leaving: Option<i64> = transaction
        .query_row(
            "SELECT MAX(seq) FROM events WHERE log = ?1 AND seq < ?2
             AND (record_key = ?3 OR (record_key = ?4 AND kind = ?5))",
            params![base, left_at, record_key, list_key(list), LIST_MOVED_IN],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    if at_leaving != Some(based_on.0 as i64) {
        return Ok(false);
    }
    // Every stay of the list since then must have left the record alone.
    for (index, (_, stay)) in moves.iter().enumerate().skip(left) {
        let Some(arrived) =
            nth_move_event(transaction, stay, list, LIST_MOVED_IN, ins(index, stay))?
        else {
            return Ok(false);
        };
        let departed = if index + 1 < moves.len() {
            let Some(at) = nth_move_event(
                transaction,
                stay,
                list,
                LIST_MOVED_OUT,
                outs(index + 1, stay),
            )?
            else {
                return Ok(false);
            };
            at
        } else {
            i64::MAX
        };
        let changed: Option<i64> = transaction
            .query_row(
                "SELECT 1 FROM events WHERE log = ?1 AND record_key = ?2
                 AND seq > ?3 AND seq < ?4 LIMIT 1",
                params![stay, record_key, arrived, departed],
                |row| row.get(0),
            )
            .optional()?;
        if changed.is_some() {
            return Ok(false);
        }
    }
    Ok(true)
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
    by: Option<&PersonId>,
) -> rusqlite::Result<Option<Version>> {
    let key = log_key(log);
    let current = current_version(transaction, log, record_key)?.0 as i64;
    let current = Some(current);
    let added: Option<i64> = transaction
        .query_row(
            "SELECT seq FROM events
             WHERE log = ?1 AND record_key = ?2 AND change_id = ?3 AND by_person IS ?4",
            // The named change is the sender's own latest change to the item: its add,
            // or an edit of it that came after the add. Per person, not per device,
            // for the reason given at `unchanged_since_change`.
            params![key, record_key, added_by.0, by.map(|person| &person.0)],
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
    by: Option<&PersonId>,
) -> rusqlite::Result<Option<Version>> {
    let current = current_version(transaction, log, record_key)?.0 as i64;
    // The named change must be the sender's own: another person's change id does
    // not stand in for the version the sender saw.
    //
    // The check is per person, not per device, on purpose. What protects against a
    // lost update is that the named change is still the record's current version
    // (`seq == current` below): nothing else touched the record since, so an edit
    // placed on that version overwrites nothing, whichever device of the person made
    // the named change. A second device of the same person can only know a change id
    // it saw in the log, and the person sees the same lists on every device. So a second
    // device that names the person's latest change has read the record's current
    // version from the log: it overwrites nothing it has not seen, and it only acts for
    // the same person who could make the edit on either device (recording the pushing
    // device would add a table and a migration for no further protection). A
    // per-device check would also need the server to remember which device pushed
    // each list change, which it does not (it does for timers only), and would refuse
    // an edit made right after the person's other device changed the same record.
    let found: Option<i64> = transaction
        .query_row(
            "SELECT seq FROM events WHERE log = ?1 AND record_key = ?2 AND change_id = ?3 \
             AND by_person IS ?4",
            params![
                log_key(log),
                record_key,
                named.0,
                by.map(|person| &person.0)
            ],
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
            transaction.execute(
                "DELETE FROM list_moves WHERE list_id = ?1",
                params![deleted.list_id.0],
            )?;
            if let LogId::Person(owner) = log {
                end_all_shares_in(transaction, owner, record_key, false, event.by.as_ref(), at)?;
            }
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
