//! The setting values the device holds (`device_setting_values`), filled from
//! the synced `setting.changed` events and read by the settings read.

use heem_core::ports::PortError;
use heem_core::settings::{SETTING_CHANGED, SettingChanged, SettingOwner};
use heem_protocol::sync::LogEvent;
use rusqlite::{OptionalExtension, Transaction, params};

use super::{DeviceStore, from_sql_integer, json_error, port_error, to_sql_integer};

/// A setting value as the device holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct StoredSettingValue {
    pub owner: SettingOwner,
    pub setting_key: String,
    pub value: serde_json::Value,
    /// The record version: the seq of the event that set it.
    pub version: u64,
}

/// The owner as its two columns: the kind, and the id (empty for the household).
fn owner_columns(owner: &SettingOwner) -> (&'static str, &str) {
    match owner {
        SettingOwner::Household => ("household", ""),
        SettingOwner::Person(person) => ("person", &person.0),
        SettingOwner::Device(device) => ("device", &device.0),
    }
}

fn owner_from_columns(kind: &str, id: String) -> Result<SettingOwner, PortError> {
    match kind {
        "household" => Ok(SettingOwner::Household),
        "person" => Ok(SettingOwner::Person(heem_protocol::ids::PersonId(id))),
        "device" => Ok(SettingOwner::Device(heem_protocol::ids::DeviceId(id))),
        _ => Err(PortError::other("device store: unknown setting owner")),
    }
}

/// Take the `setting.changed` events into the table, in the caller's
/// transaction. A value replaces the held one only with a higher version.
pub(super) fn apply_setting_events(
    transaction: &Transaction<'_>,
    events: &[LogEvent],
) -> Result<(), PortError> {
    for event in events.iter().filter(|event| event.kind == SETTING_CHANGED) {
        let Ok(changed) = serde_json::from_value::<SettingChanged>(event.data.clone()) else {
            continue;
        };
        let (owner_kind, owner_id) = owner_columns(&changed.owner);
        let value_json = serde_json::to_string(&changed.value).map_err(json_error)?;
        transaction
            .execute(
                "INSERT INTO device_setting_values \
                 (owner_kind, owner_id, setting_key, value_json, record_version) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(owner_kind, owner_id, setting_key) DO UPDATE SET \
                 value_json = excluded.value_json, record_version = excluded.record_version \
                 WHERE excluded.record_version > device_setting_values.record_version",
                params![
                    owner_kind,
                    owner_id,
                    changed.setting_key,
                    value_json,
                    to_sql_integer(event.seq.0)?
                ],
            )
            .map_err(port_error)?;
    }
    Ok(())
}

impl DeviceStore {
    /// The household's time zone, such as `Europe/Amsterdam`, once it is known.
    pub fn household_time_zone(&self) -> Result<Option<String>, PortError> {
        let kept: Option<String> = self
            .lock()?
            .query_row(
                "SELECT value_json FROM device_setting_values \
                 WHERE owner_kind = 'household' AND setting_key = 'household_time_zone'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        // A setting that was cleared holds null.
        Ok(kept.and_then(|text| serde_json::from_str::<Option<String>>(&text).ok().flatten()))
    }

    /// Every setting value the device holds.
    pub fn setting_values(&self) -> Result<Vec<StoredSettingValue>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT owner_kind, owner_id, setting_key, value_json, record_version \
                 FROM device_setting_values",
            )
            .map_err(port_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })
            .map_err(port_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(port_error)?;
        rows.into_iter()
            .map(|(kind, id, setting_key, value_json, version)| {
                Ok(StoredSettingValue {
                    owner: owner_from_columns(&kind, id)?,
                    setting_key,
                    value: serde_json::from_str(&value_json).map_err(json_error)?,
                    version: from_sql_integer(version)?,
                })
            })
            .collect()
    }
}
