//! The changes the server refused (`refused_changes`), kept until the person
//! chooses. A change moves here from the outbox in one transaction, so a stop
//! in between loses nothing.
//!
//! A record has one row. Two refused changes to different parts of it, such as
//! the name and the kind of a list, are kept together, the newest of each part.

use heem_core::ports::PortError;
use heem_protocol::device_copy::DeviceChangeRefusal;
use heem_protocol::ids::{ChangeId, LogId, PersonId, Timestamp, Version};
use heem_protocol::sync::{Change, LogEvent, NOT_ALLOWED, RefusedChange};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use super::{
    DeviceStore, OutboxRow, SavedEventRow, from_sql_integer, json_error, log_id_text, parse_log_id,
    port_error, to_sql_integer,
};
use crate::refused_values::{Fields, OwnValue, Record, RecordHistory};

/// The refused change of one record.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredRefusedChange {
    /// The newest refused change of the record.
    pub change_id: ChangeId,
    pub log: LogId,
    pub record_key: String,
    /// The record's name as the person knew it.
    pub record_name: Option<String>,
    /// What the person wanted.
    pub own: OwnValue,
    pub refused_at: Timestamp,
    pub refusal: DeviceChangeRefusal,
    /// The value that stands. None when the record was removed, or when the
    /// person may not see it.
    pub standing: Option<Fields>,
    /// The version that stands, when the record changed first.
    pub standing_version: Option<Version>,
}

fn refusal_text(refusal: DeviceChangeRefusal) -> &'static str {
    match refusal {
        DeviceChangeRefusal::ChangedFirst => "changed_first",
        DeviceChangeRefusal::NotAllowed => "not_allowed",
        DeviceChangeRefusal::NotPossible => "not_possible",
    }
}

fn refusal_of(text: &str) -> DeviceChangeRefusal {
    match text {
        "changed_first" => DeviceChangeRefusal::ChangedFirst,
        "not_allowed" => DeviceChangeRefusal::NotAllowed,
        _ => DeviceChangeRefusal::NotPossible,
    }
}

/// Why the server refused the change. A record with a version was changed, or
/// removed, first.
fn refusal_in(answer: &RefusedChange) -> DeviceChangeRefusal {
    match answer.reason.as_deref() {
        Some(NOT_ALLOWED) => DeviceChangeRefusal::NotAllowed,
        None if answer.version > Version(0) => DeviceChangeRefusal::ChangedFirst,
        _ => DeviceChangeRefusal::NotPossible,
    }
}

/// Keep the refused change with this id, which is still in the outbox. A change
/// that is no value of the person's own, such as a pause, is not kept. When the
/// person wants nothing any more that does not stand already, the record's row
/// goes.
pub(super) fn keep_refused(
    transaction: &Transaction<'_>,
    answer: &RefusedChange,
    refused_at: Timestamp,
) -> Result<(), PortError> {
    let row = transaction
        .query_row(
            "SELECT change_id, log_id, record_key, based_on_version, event_kind, \
             event_fields_json, creates_record FROM outbox_changes WHERE change_id = ?1",
            params![answer.change.0],
            OutboxRow::read,
        )
        .optional()
        .map_err(port_error)?;
    let Some(change) = row.map(OutboxRow::into_change).transpose()? else {
        return Ok(());
    };
    let Some(record) = change.record_key.as_deref().and_then(Record::of_key) else {
        return Ok(());
    };
    let history = history_in(transaction, &change.log, &record)?;
    let Some(mut own) = OwnValue::of(&change, &history) else {
        return Ok(());
    };
    // A newer value of the person's own that is still in the outbox stands above this
    // one. It gets a card itself when it is refused too.
    for later in later_changes_in(transaction, &change)? {
        let Some(newer) = OwnValue::of(&later, &history) else {
            continue;
        };
        for name in newer.fields.keys() {
            own.fields.remove(name);
        }
        if newer.removed || own.removed || own.fields.is_empty() {
            return Ok(());
        }
    }
    let record_key = record.key();
    let mut refusal = refusal_in(answer);
    let person = signed_in_person_in(transaction)?;
    if history.out_of_sight(person.as_ref())
        || share_has_ended(&change.log, &history, person.as_ref())
    {
        // The list left what this person can see, such as made private by its owner.
        refusal = DeviceChangeRefusal::NotAllowed;
    }
    let changed_first = refusal == DeviceChangeRefusal::ChangedFirst;
    // Only for a record that changed first is the other value kept at all.
    let standing = changed_first
        .then(|| answer.current.as_object())
        .flatten()
        .map(|current| record.fields_of(current));
    if let Some(standing) = &standing {
        history.keep_own_switches(&change, &mut own, standing);
    }
    let earlier = stored_in(transaction, "record_key", &record_key)?;
    let record_name = match &earlier {
        Some(earlier) => earlier.record_name.clone(),
        None => history.name_seen_by(&change, changed_first.then_some(answer.version)),
    };
    let mut own = own.over(earlier.map(|earlier| earlier.own));
    let nothing_left = if own.removed {
        // The record is gone, or cannot be removed as it is not there.
        standing.is_none() && refusal != DeviceChangeRefusal::NotAllowed
    } else {
        if let Some(standing) = &standing {
            own.fields
                .retain(|name, value| standing.get(name) != Some(value));
        }
        own.fields.is_empty()
    };
    delete_in(transaction, "record_key", &record_key)?;
    if nothing_left {
        return Ok(());
    }
    transaction
        .execute(
            "INSERT INTO refused_changes \
             (record_key, log_id, change_id, record_name, own_removed, own_fields_json, \
             refused_at_ms, refusal, standing_fields_json, standing_version) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                record_key,
                log_id_text(&change.log),
                change.change.0,
                record_name,
                own.removed,
                fields_text(&own.fields)?,
                refused_at.0,
                refusal_text(refusal),
                standing.as_ref().map(fields_text).transpose()?,
                changed_first
                    .then(|| to_sql_integer(answer.version.0))
                    .transpose()?,
            ],
        )
        .map_err(port_error)?;
    Ok(())
}

/// The changes to the same record made after this one that are still in the outbox.
fn later_changes_in(connection: &Connection, change: &Change) -> Result<Vec<Change>, PortError> {
    let mut statement = connection
        .prepare(
            "SELECT change_id, log_id, record_key, based_on_version, event_kind, \
             event_fields_json, creates_record FROM outbox_changes WHERE record_key = ?1 \
             AND outbox_position > \
                 (SELECT MAX(outbox_position) FROM outbox_changes WHERE change_id = ?2) \
             ORDER BY outbox_position",
        )
        .map_err(port_error)?;
    let rows = statement
        .query_map(params![change.record_key, change.change.0], OutboxRow::read)
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)?;
    rows.into_iter().map(OutboxRow::into_change).collect()
}

/// A new value of the person's own for the same record takes the place of the
/// parts of the refused one it sets. The other parts keep waiting.
pub(super) fn forget_replaced(connection: &Connection, change: &Change) -> Result<(), PortError> {
    let Some(record) = change.record_key.as_deref().and_then(Record::of_key) else {
        return Ok(());
    };
    let Some(mut stored) = stored_in(connection, "record_key", &record.key())? else {
        return Ok(());
    };
    let history = history_in(connection, &change.log, &record)?;
    let Some(new) = OwnValue::of(change, &history) else {
        return Ok(());
    };
    for name in new.fields.keys() {
        stored.own.fields.remove(name);
    }
    if new.removed || stored.own.removed || stored.own.fields.is_empty() {
        return delete_in(connection, "record_key", &stored.record_key);
    }
    connection
        .execute(
            "UPDATE refused_changes SET own_fields_json = ?2 WHERE record_key = ?1",
            params![stored.record_key, fields_text(&stored.own.fields)?],
        )
        .map_err(port_error)?;
    Ok(())
}

/// The person chose for this refused change, in the caller's transaction.
pub(super) fn settle_in(connection: &Connection, change_id: &ChangeId) -> Result<(), PortError> {
    delete_in(connection, "change_id", &change_id.0)
}

fn fields_text(fields: &Fields) -> Result<String, PortError> {
    serde_json::to_string(fields).map_err(json_error)
}

/// `column` is one of this module's own words, never a value from outside.
fn delete_in(connection: &Connection, column: &str, value: &str) -> Result<(), PortError> {
    connection
        .execute(
            &format!("DELETE FROM refused_changes WHERE {column} = ?1"),
            params![value],
        )
        .map(|_| ())
        .map_err(port_error)
}

const COLUMNS: &str = "change_id, log_id, record_key, record_name, own_removed, own_fields_json, \
                       refused_at_ms, refusal, standing_fields_json, standing_version";

/// A row as read, before its texts are parsed.
struct RefusedRow {
    change_id: String,
    log_id: String,
    record_key: String,
    record_name: Option<String>,
    own_removed: bool,
    own_fields_json: String,
    refused_at_ms: i64,
    refusal: String,
    standing_fields_json: Option<String>,
    standing_version: Option<i64>,
}

impl RefusedRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            change_id: row.get(0)?,
            log_id: row.get(1)?,
            record_key: row.get(2)?,
            record_name: row.get(3)?,
            own_removed: row.get(4)?,
            own_fields_json: row.get(5)?,
            refused_at_ms: row.get(6)?,
            refusal: row.get(7)?,
            standing_fields_json: row.get(8)?,
            standing_version: row.get(9)?,
        })
    }

    fn into_stored(self) -> Result<StoredRefusedChange, PortError> {
        Ok(StoredRefusedChange {
            change_id: ChangeId(self.change_id),
            log: parse_log_id(&self.log_id)?,
            record_key: self.record_key,
            record_name: self.record_name,
            own: OwnValue {
                removed: self.own_removed,
                fields: serde_json::from_str(&self.own_fields_json).map_err(json_error)?,
            },
            refused_at: Timestamp(self.refused_at_ms),
            refusal: refusal_of(&self.refusal),
            standing: self
                .standing_fields_json
                .map(|text| serde_json::from_str(&text).map_err(json_error))
                .transpose()?,
            standing_version: self
                .standing_version
                .map(from_sql_integer)
                .transpose()?
                .map(Version),
        })
    }
}

fn stored_in(
    connection: &Connection,
    column: &str,
    value: &str,
) -> Result<Option<StoredRefusedChange>, PortError> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM refused_changes WHERE {column} = ?1"),
            params![value],
            RefusedRow::read,
        )
        .optional()
        .map_err(port_error)?
        .map(RefusedRow::into_stored)
        .transpose()
}

fn all_in(connection: &Connection) -> Result<Vec<StoredRefusedChange>, PortError> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT {COLUMNS} FROM refused_changes ORDER BY refused_at_ms DESC, rowid DESC"
        ))
        .map_err(port_error)?;
    let rows = statement
        .query_map([], RefusedRow::read)
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)?;
    rows.into_iter().map(RefusedRow::into_stored).collect()
}

/// The person the device is signed in as. None for a household device.
fn signed_in_person_in(connection: &Connection) -> Result<Option<PersonId>, PortError> {
    let person: Option<String> = connection
        .query_row(
            "SELECT person_id FROM signed_in_person WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(port_error)?;
    Ok(person.filter(|id| !id.is_empty()).map(PersonId))
}

/// Whether a list, or a line of one, in another person's log is not shared with this person
/// any more: the end of a share drops every saved event of its list. Only lists are shared,
/// so an empty history of anything else, such as a setting, says nothing.
fn share_has_ended(log: &LogId, history: &RecordHistory, own_person: Option<&PersonId>) -> bool {
    let of_another = match (log, own_person) {
        (LogId::Person(owner), Some(own)) => owner != own,
        _ => false,
    };
    of_another
        && matches!(history.record, Record::List(_) | Record::Line(..))
        && history.events.is_empty()
}

/// The saved events of one record, and of the list a line is in, in log order.
pub(super) fn history_in(
    connection: &Connection,
    log: &LogId,
    record: &Record,
) -> Result<RecordHistory, PortError> {
    let (whole, lines_from, lines_to) = record.key_range();
    let mut statement = connection
        .prepare(
            "SELECT seq, event_kind, record_key, by_person_id, stored_at_ms, event_fields_json \
             FROM saved_log_events WHERE log_id = ?1 \
             AND (record_key = ?2 OR (record_key >= ?3 AND record_key < ?4)) ORDER BY seq",
        )
        .map_err(port_error)?;
    let rows = statement
        .query_map(
            params![log_id_text(log), whole, lines_from, lines_to],
            SavedEventRow::read,
        )
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)?;
    let events = rows
        .into_iter()
        .map(SavedEventRow::into_event)
        .collect::<Result<Vec<LogEvent>, _>>()?;
    Ok(RecordHistory {
        record: record.clone(),
        events,
    })
}

impl DeviceStore {
    /// The refused changes that wait for the person's choice, the newest first,
    /// each with what the device holds of its record's history. A value that is out of
    /// this person's sight is never given, also when a stop kept it in the table.
    pub fn refused_changes(&self) -> Result<Vec<(StoredRefusedChange, RecordHistory)>, PortError> {
        let connection = self.lock()?;
        let person = signed_in_person_in(&connection)?;
        let mut found = Vec::new();
        for mut stored in all_in(&connection)? {
            let Some(record) = Record::of_key(&stored.record_key) else {
                continue;
            };
            let history = history_in(&connection, &stored.log, &record)?;
            let ended = share_has_ended(&stored.log, &history, person.as_ref());
            if ended || history.out_of_sight(person.as_ref()) {
                stored.refusal = DeviceChangeRefusal::NotAllowed;
                stored.standing = None;
                stored.standing_version = None;
            }
            if ended {
                stored.record_name = None;
            }
            found.push((stored, history));
        }
        Ok(found)
    }

    /// Whether a refused change waits for the person's choice.
    pub fn has_refused_changes(&self) -> Result<bool, PortError> {
        self.lock()?
            .query_row("SELECT EXISTS (SELECT 1 FROM refused_changes)", [], |row| {
                row.get(0)
            })
            .map_err(port_error)
    }

    /// The person chose: the refused change goes. It may be gone already.
    pub fn forget_refused_change(&self, change_id: &ChangeId) -> Result<(), PortError> {
        settle_in(&*self.lock()?, change_id)
    }

    /// The record moved to another log and is not what the card shows any more: the
    /// card shows it as it is there now. `standing` is None when it is gone.
    pub fn show_as_it_stands(
        &self,
        change_id: &ChangeId,
        log: &LogId,
        standing: Option<&Fields>,
        version: Version,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "UPDATE refused_changes SET log_id = ?2, standing_fields_json = ?3, \
                 standing_version = ?4 WHERE change_id = ?1",
                params![
                    change_id.0,
                    log_id_text(log),
                    standing.map(fields_text).transpose()?,
                    to_sql_integer(version.0)?
                ],
            )
            .map(|_| ())
            .map_err(port_error)
    }

    /// A record that left what this person can see, such as a list its owner made
    /// private or does not share any more: the value that stands is dropped from its
    /// refused change. The end of a share takes the record's name too, which can be the
    /// text of a line. What the person wrote themselves stays.
    pub fn withdraw_values_out_of_sight(&self) -> Result<(), PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        let person = signed_in_person_in(&transaction)?;
        for stored in all_in(&transaction)? {
            let Some(record) = Record::of_key(&stored.record_key) else {
                continue;
            };
            let history = history_in(&transaction, &stored.log, &record)?;
            let ended = share_has_ended(&stored.log, &history, person.as_ref());
            if !ended && !history.out_of_sight(person.as_ref()) {
                continue;
            }
            transaction
                .execute(
                    "UPDATE refused_changes SET refusal = 'not_allowed', \
                     standing_fields_json = NULL, standing_version = NULL, \
                     record_name = CASE WHEN ?2 THEN NULL ELSE record_name END \
                     WHERE record_key = ?1",
                    params![stored.record_key, ended],
                )
                .map_err(port_error)?;
        }
        transaction.commit().map_err(port_error)
    }
}
