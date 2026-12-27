//! The lists of the device store: one table for the lists and one for their lines.
use heem_core::ports::PortError;
use heem_protocol::ids::{ChangeId, ListId, PersonId, Timestamp, Version};
use heem_protocol::sync::Change;
use rusqlite::params;
use std::sync::atomic::Ordering;

use super::refused_changes::settle_in;
use super::{DeviceStore, from_sql_integer, insert_outbox_change, port_error, to_sql_integer};

/// A list as the device keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredList {
    /// The list's id.
    pub list_id: ListId,
    /// The person who owns a private list. `None`: the household.
    pub owner_person_id: Option<PersonId>,
    /// The person who made the list, when known.
    pub created_by_person_id: Option<PersonId>,
    /// What the list is called.
    pub list_name: String,
    /// `checklist` or `note`.
    pub list_kind: String,
    /// The position in the log of the last event about the list.
    pub list_version: Version,
}

/// One line of a list as the device keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredListItem {
    /// The line's id.
    pub item_id: String,
    /// The text of the line.
    pub item_text: String,
    /// The line is ticked. Kept while the list is a note.
    pub ticked: bool,
    /// The order in the list.
    pub position: u32,
    /// The person who added it.
    pub added_by_person_id: Option<PersonId>,
    /// When it was added.
    pub added_at: Timestamp,
    /// The position in the log of the last event about the line.
    pub item_version: Version,
}

/// Somebody a private list is shared with, as the device keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredListShare {
    pub list_id: ListId,
    pub shared_with_person_id: PersonId,
    /// The person whose list it is.
    pub owner_person_id: PersonId,
    /// They may also change the lines, and not only look.
    pub may_change: bool,
}

/// A list that its owner stopped sharing with the person signed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredEndedShare {
    pub list_id: ListId,
    pub owner_person_id: PersonId,
    /// What the list was called when it went.
    pub list_name: String,
}

fn list_shares_in(connection: &rusqlite::Connection) -> Result<Vec<StoredListShare>, PortError> {
    let mut statement = connection
        .prepare(
            "SELECT list_id, shared_with_person_id, owner_person_id, may_change
             FROM list_shares ORDER BY list_id, shared_with_person_id",
        )
        .map_err(port_error)?;
    statement
        .query_map([], |row| {
            Ok(StoredListShare {
                list_id: ListId(row.get(0)?),
                shared_with_person_id: PersonId(row.get(1)?),
                owner_person_id: PersonId(row.get(2)?),
                may_change: row.get(3)?,
            })
        })
        .map_err(port_error)?
        .collect::<Result<_, _>>()
        .map_err(port_error)
}

fn upsert_list_row(connection: &rusqlite::Connection, list: &StoredList) -> Result<(), PortError> {
    let version = to_sql_integer(list.list_version.0)?;
    connection
        .execute(
            "INSERT INTO lists (list_id, owner_person_id, list_name, list_kind, list_version,
                                created_by_person_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (list_id) DO UPDATE SET
                owner_person_id = excluded.owner_person_id,
                list_name = excluded.list_name,
                list_kind = excluded.list_kind,
                list_version = excluded.list_version,
                created_by_person_id = excluded.created_by_person_id",
            params![
                list.list_id.0,
                list.owner_person_id.as_ref().map(|person| &person.0),
                list.list_name,
                list.list_kind,
                version,
                list.created_by_person_id.as_ref().map(|person| &person.0)
            ],
        )
        .map(|_| ())
        .map_err(port_error)
}

fn upsert_list_item_row(
    connection: &rusqlite::Connection,
    list: &ListId,
    item: &StoredListItem,
) -> Result<(), PortError> {
    let version = to_sql_integer(item.item_version.0)?;
    connection
        .execute(
            "INSERT INTO list_items (list_id, item_id, item_text, ticked, position,
                                     added_by_person_id, added_at_ms, item_version)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (list_id, item_id) DO UPDATE SET
                item_text = excluded.item_text,
                ticked = excluded.ticked,
                position = excluded.position,
                item_version = excluded.item_version",
            params![
                list.0,
                item.item_id,
                item.item_text,
                item.ticked,
                item.position,
                item.added_by_person_id.as_ref().map(|person| &person.0),
                item.added_at.0,
                version
            ],
        )
        .map(|_| ())
        .map_err(port_error)
}

impl DeviceStore {
    /// Save a list, or replace the one with the same id. Its lines stay.
    #[cfg(test)]
    pub fn upsert_list(&self, list: &StoredList) -> Result<(), PortError> {
        upsert_list_row(&*self.lock()?, list)
    }

    /// Save a line of a list, or replace the one with the same id.
    #[cfg(test)]
    pub fn upsert_list_item(&self, list: &ListId, item: &StoredListItem) -> Result<(), PortError> {
        upsert_list_item_row(&*self.lock()?, list, item)
    }

    /// How many times the sign-in has been forgotten or switched. A fold reads
    /// it before it reads events, and hands it back to `write_lists_if_current`.
    pub fn reset_generation(&self) -> u64 {
        self.reset_generation.load(Ordering::SeqCst)
    }

    /// Save lists and their lines in one transaction, only when no reset has
    /// happened since `generation` was read. The `deleted_lists` go with their lines,
    /// and the `removed_items` go from their lists. False when nothing was written.
    pub fn write_lists_if_current(
        &self,
        generation: u64,
        lists: &[(StoredList, Vec<StoredListItem>)],
        deleted_lists: &[ListId],
        removed_items: &[(ListId, String)],
    ) -> Result<bool, PortError> {
        self.write_lists(generation, lists, deleted_lists, removed_items, &[], None)
    }

    /// The rows and the changes that carry out the person's choice for a refused
    /// change, and the end of that refused change, in one transaction.
    pub fn write_lists_for_choice(
        &self,
        generation: u64,
        lists: &[(StoredList, Vec<StoredListItem>)],
        deleted_lists: &[ListId],
        removed_items: &[(ListId, String)],
        changes: &[Change],
        refused: &ChangeId,
    ) -> Result<bool, PortError> {
        self.write_lists(
            generation,
            lists,
            deleted_lists,
            removed_items,
            changes,
            Some(refused),
        )
    }

    /// A write the device makes itself: the same rows as
    /// [`Self::write_lists_if_current`], and the `change` for the server in the
    /// outbox, in one transaction. So the page sees the change at once, also
    /// with no connection, and a restart before the relay sends it loses nothing.
    pub fn write_lists_locally(
        &self,
        generation: u64,
        lists: &[(StoredList, Vec<StoredListItem>)],
        deleted_lists: &[ListId],
        removed_items: &[(ListId, String)],
        change: &Change,
    ) -> Result<bool, PortError> {
        self.write_lists(
            generation,
            lists,
            deleted_lists,
            removed_items,
            std::slice::from_ref(change),
            None,
        )
    }

    fn write_lists(
        &self,
        generation: u64,
        lists: &[(StoredList, Vec<StoredListItem>)],
        deleted_lists: &[ListId],
        removed_items: &[(ListId, String)],
        changes: &[Change],
        for_choice: Option<&ChangeId>,
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        // Resets bump the generation while holding this lock, so the check and
        // the writes cannot interleave with one.
        if self.reset_generation() != generation {
            return Ok(false);
        }
        let transaction = connection.transaction().map_err(port_error)?;
        for list in deleted_lists {
            // The lines go with the list (ON DELETE CASCADE).
            transaction
                .execute("DELETE FROM lists WHERE list_id = ?1", params![list.0])
                .map_err(port_error)?;
        }
        for (list, item) in removed_items {
            transaction
                .execute(
                    "DELETE FROM list_items WHERE list_id = ?1 AND item_id = ?2",
                    params![list.0, item],
                )
                .map_err(port_error)?;
        }
        for (list, items) in lists {
            upsert_list_row(&transaction, list)?;
            for item in items {
                upsert_list_item_row(&transaction, &list.list_id, item)?;
            }
        }
        for change in changes {
            insert_outbox_change(&transaction, change)?;
        }
        if let Some(refused) = for_choice {
            settle_in(&transaction, refused)?;
        }
        transaction.commit().map_err(port_error)?;
        drop(connection);
        if !changes.is_empty() {
            self.outbox_changed();
        }
        Ok(true)
    }

    /// Keep who the lists are shared with, and the shares that just ended for the person
    /// signed in, only when no reset has happened since `generation` was read. A list the
    /// device holds (again) has no ended share: call this after the lists are written.
    /// True when something changed.
    pub fn write_list_shares_if_current(
        &self,
        generation: u64,
        shares: &[StoredListShare],
        ended: &[StoredEndedShare],
    ) -> Result<bool, PortError> {
        let mut connection = self.lock()?;
        if self.reset_generation() != generation {
            return Ok(false);
        }
        let transaction = connection.transaction().map_err(port_error)?;
        let mut changed = false;
        if list_shares_in(&transaction)? != shares {
            changed = true;
            transaction
                .execute("DELETE FROM list_shares", [])
                .map_err(port_error)?;
            for share in shares {
                transaction
                    .execute(
                        "INSERT INTO list_shares
                            (list_id, shared_with_person_id, owner_person_id, may_change)
                         VALUES (?1, ?2, ?3, ?4)",
                        params![
                            share.list_id.0,
                            share.shared_with_person_id.0,
                            share.owner_person_id.0,
                            share.may_change
                        ],
                    )
                    .map_err(port_error)?;
            }
        }
        for share in ended {
            transaction
                .execute(
                    "INSERT OR REPLACE INTO ended_list_shares (list_id, owner_person_id, list_name)
                     VALUES (?1, ?2, ?3)",
                    params![share.list_id.0, share.owner_person_id.0, share.list_name],
                )
                .map_err(port_error)?;
        }
        let back = transaction
            .execute(
                "DELETE FROM ended_list_shares WHERE list_id IN (SELECT list_id FROM lists)",
                [],
            )
            .map_err(port_error)?;
        transaction.commit().map_err(port_error)?;
        Ok(changed || !ended.is_empty() || back > 0)
    }

    /// Who the lists are shared with, by list and person.
    pub fn list_shares(&self) -> Result<Vec<StoredListShare>, PortError> {
        list_shares_in(&*self.lock()?)
    }

    /// The ended shares that were not told yet.
    pub fn ended_list_shares(&self) -> Result<Vec<StoredEndedShare>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT list_id, owner_person_id, list_name FROM ended_list_shares ORDER BY list_id",
            )
            .map_err(port_error)?;
        statement
            .query_map([], |row| {
                Ok(StoredEndedShare {
                    list_id: ListId(row.get(0)?),
                    owner_person_id: PersonId(row.get(1)?),
                    list_name: row.get(2)?,
                })
            })
            .map_err(port_error)?
            .collect::<Result<_, _>>()
            .map_err(port_error)
    }

    /// The ends of the shares of these lists were shown.
    pub fn forget_ended_list_shares(&self, lists: &[ListId]) -> Result<(), PortError> {
        let connection = self.lock()?;
        for list in lists {
            connection
                .execute(
                    "DELETE FROM ended_list_shares WHERE list_id = ?1",
                    params![list.0],
                )
                .map_err(port_error)?;
        }
        Ok(())
    }

    /// Every list, in the order of their ids.
    pub fn stored_lists(&self) -> Result<Vec<StoredList>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT list_id, owner_person_id, list_name, list_kind, list_version,
                        created_by_person_id
                 FROM lists ORDER BY list_id",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, Option<String>>(5)?,
                ))
            })
            .map_err(port_error)?;
        let mut lists = Vec::new();
        for row in rows {
            let (list_id, owner, list_name, list_kind, version, created_by) =
                row.map_err(port_error)?;
            lists.push(StoredList {
                list_id: ListId(list_id),
                owner_person_id: owner.map(PersonId),
                created_by_person_id: created_by.map(PersonId),
                list_name,
                list_kind,
                list_version: Version(from_sql_integer(version)?),
            });
        }
        Ok(lists)
    }

    /// The lines of one list, in order.
    pub fn stored_list_items(&self, list: &ListId) -> Result<Vec<StoredListItem>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT item_id, item_text, ticked, position, added_by_person_id, added_at_ms,
                        item_version
                 FROM list_items WHERE list_id = ?1 ORDER BY position",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map(params![list.0], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, bool>(2)?,
                    row.get::<_, u32>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })
            .map_err(port_error)?;
        let mut items = Vec::new();
        for row in rows {
            let (item_id, item_text, ticked, position, added_by, added_at, version) =
                row.map_err(port_error)?;
            items.push(StoredListItem {
                item_id,
                item_text,
                ticked,
                position,
                added_by_person_id: added_by.map(PersonId),
                added_at: Timestamp(added_at),
                item_version: Version(from_sql_integer(version)?),
            });
        }
        Ok(items)
    }
}
