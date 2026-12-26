//! The changes the server refused (`refused_changes`), kept until the person
//! chooses. A change moves here from the outbox in one transaction, so a stop
//! in between loses nothing.

use heem_core::ports::PortError;
use heem_protocol::device_copy::DeviceChangeRefusal;
use heem_protocol::ids::{ChangeId, Timestamp, Version};
use heem_protocol::sync::{Change, NOT_ALLOWED, RefusedChange};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use super::{
    DeviceStore, OutboxRow, from_sql_integer, json_error, log_id_text, port_error, to_sql_integer,
};
use crate::device_refused_changes::{own_value, standing_value};

/// One change the server refused.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredRefusedChange {
    /// The person's own change, as it was sent.
    pub change: Change,
    pub refused_at: Timestamp,
    pub refusal: DeviceChangeRefusal,
    /// The value that stands. None when the record was removed, or when the
    /// person may not see it.
    pub standing: Option<serde_json::Value>,
    /// The version that stands, when someone else changed the record first.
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
/// removed, by someone else first.
fn refusal_in(answer: &RefusedChange) -> DeviceChangeRefusal {
    match answer.reason.as_deref() {
        Some(NOT_ALLOWED) => DeviceChangeRefusal::NotAllowed,
        None if answer.version > Version(0) => DeviceChangeRefusal::ChangedFirst,
        _ => DeviceChangeRefusal::NotPossible,
    }
}

/// Keep the refused change with this id, which is still in the outbox. A change
/// that is no value of the person's own, such as a pause, is not kept, and
/// neither is one that wanted what stands already.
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
    let (Some(record_key), Some(own)) = (&change.record_key, own_value(&change)) else {
        return Ok(());
    };
    let refusal = refusal_in(answer);
    let changed_first = refusal == DeviceChangeRefusal::ChangedFirst;
    // Only for a record someone changed first is the other value kept at all.
    let standing = Some(&answer.current).filter(|current| changed_first && !current.is_null());
    if changed_first && standing_value(&own, standing) == own {
        return Ok(());
    }
    transaction
        .execute(
            "INSERT OR REPLACE INTO refused_changes \
             (change_id, log_id, record_key, event_kind, event_fields_json, based_on_version, \
             refused_at_ms, refusal, standing_fields_json, standing_version) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                change.change.0,
                log_id_text(&change.log),
                record_key,
                change.kind,
                serde_json::to_string(&change.data).map_err(json_error)?,
                change
                    .based_on
                    .map(|version| to_sql_integer(version.0))
                    .transpose()?,
                refused_at.0,
                refusal_text(refusal),
                standing.map(ToString::to_string),
                changed_first
                    .then(|| to_sql_integer(answer.version.0))
                    .transpose()?,
            ],
        )
        .map_err(port_error)?;
    Ok(())
}

/// A new value of the person's own for the same record takes the place of the
/// refused one.
pub(super) fn forget_replaced(connection: &Connection, change: &Change) -> Result<(), PortError> {
    if let Some(record_key) = &change.record_key
        && own_value(change).is_some()
    {
        connection
            .execute(
                "DELETE FROM refused_changes WHERE record_key = ?1",
                params![record_key],
            )
            .map_err(port_error)?;
    }
    Ok(())
}

/// A row as read: the change, and the columns about the refusal.
type RefusedRow = (OutboxRow, i64, String, Option<String>, Option<i64>);

fn read_row(row: &Row<'_>) -> rusqlite::Result<RefusedRow> {
    Ok((
        OutboxRow::read(row)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
    ))
}

impl DeviceStore {
    /// The refused changes that wait for the person's choice, the newest first.
    pub fn refused_changes(&self) -> Result<Vec<StoredRefusedChange>, PortError> {
        let rows: Vec<RefusedRow> = {
            let connection = self.lock()?;
            let mut statement = connection
                .prepare(
                    "SELECT change_id, log_id, record_key, based_on_version, event_kind, \
                     event_fields_json, 0, refused_at_ms, refusal, standing_fields_json, \
                     standing_version FROM refused_changes ORDER BY refused_at_ms DESC, rowid DESC",
                )
                .map_err(port_error)?;
            statement
                .query_map([], read_row)
                .map_err(port_error)?
                .collect::<Result<_, _>>()
                .map_err(port_error)?
        };
        rows.into_iter()
            .map(|(change, refused_at, refusal, standing, version)| {
                Ok(StoredRefusedChange {
                    change: change.into_change()?,
                    refused_at: Timestamp(refused_at),
                    refusal: refusal_of(&refusal),
                    standing: standing
                        .map(|text| serde_json::from_str(&text).map_err(json_error))
                        .transpose()?,
                    standing_version: version.map(from_sql_integer).transpose()?.map(Version),
                })
            })
            .collect()
    }

    /// Whether a refused change waits for the person's choice.
    pub fn has_refused_changes(&self) -> Result<bool, PortError> {
        self.lock()?
            .query_row("SELECT EXISTS (SELECT 1 FROM refused_changes)", [], |row| {
                row.get(0)
            })
            .map_err(port_error)
    }

    /// The person chose: the refused change goes. False when it was gone.
    pub fn forget_refused_change(&self, change_id: &ChangeId) -> Result<bool, PortError> {
        let forgotten = self
            .lock()?
            .execute(
                "DELETE FROM refused_changes WHERE change_id = ?1",
                params![change_id.0],
            )
            .map_err(port_error)?;
        Ok(forgotten > 0)
    }
}
