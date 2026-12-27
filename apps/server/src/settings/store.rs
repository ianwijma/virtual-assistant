//! The current value of each setting, kept in typed columns: `household_settings`,
//! `person_settings` and `device_settings`, and the row tables of the lists.
//!
//! Column and table names come only from the static catalogue in the core, so
//! they are safe to put in SQL text. Values are always bound as parameters.

use heem_core::notifications::{
    RoutingRule, RuleTarget, RuleWhat, RuleWhen, Weekday, WeeklySchedule, WeeklyWindow,
};
use heem_core::ports::PortError;
use heem_core::settings::{
    Cell, SettingCells, SettingOwner, SettingShape, definition, household_default,
};
use heem_protocol::ids::{DeviceId, PersonId};
use heem_protocol::notifications::NotificationOwner;
use heem_protocol::pinned_areas::{
    PinnedArea, default_pinned_areas_household_tablet, default_pinned_areas_personal,
};
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{OptionalExtension, params, params_from_iter};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::db::Database;

/// The scope and owner columns of an owner, as the audit log keeps them.
pub(crate) fn owner_columns(owner: &SettingOwner) -> (&'static str, String) {
    match owner {
        SettingOwner::Household => ("household", String::new()),
        SettingOwner::Person(person) => ("person", person.0.clone()),
        SettingOwner::Device(device) => ("device", device.0.clone()),
    }
}

/// The owner the scope and owner columns stand for.
pub(crate) fn owner_from_columns(scope: &str, owner_key: &str) -> Option<SettingOwner> {
    match scope {
        "household" => Some(SettingOwner::Household),
        "person" => Some(SettingOwner::Person(PersonId(owner_key.to_string()))),
        "device" => Some(SettingOwner::Device(DeviceId(owner_key.to_string()))),
        _ => None,
    }
}

/// The table of an owner's scope, its key column and the key.
fn scope_table(owner: &SettingOwner) -> (&'static str, &'static str, SqlValue) {
    match owner {
        SettingOwner::Household => ("household_settings", "household_id", SqlValue::Integer(1)),
        SettingOwner::Person(person) => (
            "person_settings",
            "person_id",
            SqlValue::Text(person.0.clone()),
        ),
        SettingOwner::Device(device) => (
            "device_settings",
            "device_id",
            SqlValue::Text(device.0.clone()),
        ),
    }
}

fn cell_from(value: ValueRef<'_>) -> Cell {
    match value {
        ValueRef::Integer(number) => Cell::Integer(number),
        ValueRef::Real(number) => Cell::Real(number),
        ValueRef::Text(text) => Cell::Text(String::from_utf8_lossy(text).into_owned()),
        ValueRef::Null | ValueRef::Blob(_) => Cell::Null,
    }
}

fn sql_from(cell: &Cell) -> SqlValue {
    match cell {
        Cell::Null => SqlValue::Null,
        Cell::Integer(number) => SqlValue::Integer(*number),
        Cell::Real(number) => SqlValue::Real(*number),
        Cell::Text(text) => SqlValue::Text(text.clone()),
    }
}

/// The typed setting tables.
pub struct SqliteSettingStore {
    db: Database,
}

impl SqliteSettingStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Run `write` in a transaction of its own, which is stored when it says `true`.
    pub fn in_transaction(
        &self,
        write: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<bool>,
    ) -> Result<bool, PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            let agreed = write(&transaction)?;
            if agreed {
                transaction.commit()?;
            }
            Ok(agreed)
        })
    }

    /// Put the household's time zone, and whether a device named it, inside the
    /// caller's transaction.
    pub fn put_time_zone_in(
        transaction: &rusqlite::Transaction<'_>,
        zone_name: Option<&str>,
        from_device: bool,
    ) -> rusqlite::Result<()> {
        transaction
            .execute(
                "INSERT INTO household_settings \
                 (household_id, household_time_zone, household_time_zone_from_device) \
                 VALUES (1, ?1, ?2) ON CONFLICT (household_id) DO UPDATE SET \
                 household_time_zone = excluded.household_time_zone, \
                 household_time_zone_from_device = excluded.household_time_zone_from_device",
                params![zone_name, from_device],
            )
            .map(|_| ())
    }

    /// What holds for a setting: its value, or the household's default while it was never
    /// set. `None` when the catalogue has no default for it either.
    pub fn value_or_default(
        &self,
        owner: &SettingOwner,
        setting_key: &str,
    ) -> Result<Option<Value>, PortError> {
        let value = self.value(owner, setting_key)?;
        Ok(match owner {
            SettingOwner::Household => value.or_else(|| household_default(setting_key)),
            _ => value,
        })
    }

    /// The value of a setting. `None` when the setting is unknown or not set.
    pub fn value(
        &self,
        owner: &SettingOwner,
        setting_key: &str,
    ) -> Result<Option<Value>, PortError> {
        let Some(setting) = definition(setting_key) else {
            return Ok(None);
        };
        let (table, key_column, key) = scope_table(owner);
        let cells = match setting.shape {
            SettingShape::Columns(_) => {
                let columns = setting.columns();
                let names: Vec<&str> = columns.iter().map(|column| column.name).collect();
                let sql = format!(
                    "SELECT {} FROM {table} WHERE {key_column} = ?1",
                    names.join(", ")
                );
                let row: Option<Vec<Cell>> = self.db.with(|connection| {
                    connection
                        .query_row(&sql, params![key], |row| {
                            (0..names.len())
                                .map(|index| Ok(cell_from(row.get_ref(index)?)))
                                .collect()
                        })
                        .optional()
                })?;
                let Some(row) = row else {
                    return Ok(None);
                };
                SettingCells::Columns(names.into_iter().zip(row).collect())
            }
            SettingShape::List {
                table,
                position_column,
                value_column,
                ..
            } => {
                let SettingOwner::Device(device) = owner else {
                    return Ok(None);
                };
                let sql = format!(
                    "SELECT {value_column} FROM {table} WHERE device_id = ?1 \
                     ORDER BY {position_column}"
                );
                let rows: Vec<Cell> = self.db.with(|connection| {
                    let mut statement = connection.prepare(&sql)?;
                    statement
                        .query_map(params![device.0], |row| Ok(cell_from(row.get_ref(0)?)))?
                        .collect()
                })?;
                SettingCells::List(rows)
            }
            SettingShape::PinnedAreas => {
                let SettingOwner::Device(device) = owner else {
                    return Ok(None);
                };
                let areas = self.db.with(|connection| {
                    let mut statement = connection.prepare(
                        "SELECT pin_position, pinned_kind, pinned_key FROM device_pinned_areas \
                         WHERE device_id = ?1 ORDER BY pin_position",
                    )?;
                    statement
                        .query_map(params![device.0], |row| {
                            Ok((
                                row.get::<_, u8>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                            ))
                        })?
                        .collect::<Result<Vec<_>, _>>()
                })?;
                let areas = areas
                    .into_iter()
                    .map(|(pin_position, kind, pinned_key)| {
                        let pinned_kind = serde_json::from_value(Value::String(kind))
                            .map_err(|error| PortError::other(error.to_string()))?;
                        Ok(PinnedArea {
                            pin_position,
                            pinned_kind,
                            pinned_key,
                        })
                    })
                    .collect::<Result<Vec<_>, PortError>>()?;
                // A device with nothing saved has the four its kind starts with.
                let areas = if areas.is_empty() {
                    self.default_pinned_areas(device)?
                } else {
                    areas
                };
                SettingCells::PinnedAreas(areas)
            }
            SettingShape::RoutingRules => {
                if *owner != SettingOwner::Household {
                    return Ok(None);
                }
                SettingCells::RoutingRules(self.read_rules()?)
            }
            SettingShape::QuietHours => {
                let Some((table, key_column, key)) = quiet_hours_table(owner) else {
                    return Ok(None);
                };
                let sql = format!(
                    "SELECT weekday, start_minute, end_minute FROM {table} WHERE {key_column} = ?1"
                );
                let rows = self.db.with(|connection| {
                    let mut statement = connection.prepare(&sql)?;
                    statement
                        .query_map(params![key], window_row)?
                        .collect::<Result<Vec<_>, _>>()
                })?;
                SettingCells::QuietHours(schedule_from_rows(rows)?)
            }
            SettingShape::DevicesThatSayMore => {
                let SettingOwner::Person(person) = owner else {
                    return Ok(None);
                };
                let devices = self.db.with(|connection| {
                    connection
                        .prepare(
                            "SELECT device_id FROM person_devices_that_say_more \
                             WHERE person_id = ?1 ORDER BY device_id",
                        )?
                        .query_map(params![person.0], |row| Ok(DeviceId(row.get(0)?)))?
                        .collect::<Result<Vec<_>, _>>()
                })?;
                SettingCells::Devices(devices)
            }
        };
        Ok(setting.value_from(&cells))
    }

    /// The four pinned areas a device of this kind starts with: a personal device
    /// has Overview, the assistant, Timeline and Chat, a household device
    /// (a tablet) the assistant, Lists, Timeline and Chat. Empty when the server
    /// does not know the device.
    fn default_pinned_areas(&self, device: &DeviceId) -> Result<Vec<PinnedArea>, PortError> {
        let kind: Option<String> = self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT device_kind FROM devices WHERE device_id = ?1",
                    params![device.0],
                    |row| row.get(0),
                )
                .optional()
        })?;
        Ok(match kind.as_deref() {
            Some("personal") => default_pinned_areas_personal(),
            Some("household") => default_pinned_areas_household_tablet(),
            _ => Vec::new(),
        })
    }

    /// Empty one column of a setting inside the caller's transaction. Only for a setting
    /// kept in columns of the scope table.
    pub fn clear_column_in(
        transaction: &rusqlite::Transaction<'_>,
        owner: &SettingOwner,
        setting_key: &str,
    ) -> rusqlite::Result<()> {
        let Some(setting) = definition(setting_key) else {
            return Ok(());
        };
        if !matches!(setting.shape, SettingShape::Columns(_)) {
            return Ok(());
        }
        let (table, key_column, key) = scope_table(owner);
        for column in setting.columns() {
            transaction.execute(
                &format!(
                    "UPDATE {table} SET {} = NULL WHERE {key_column} = ?1",
                    column.name
                ),
                params![key],
            )?;
        }
        Ok(())
    }

    /// Whether the one text column of a setting still holds `expected`, read inside the
    /// caller's transaction. A setting that is not a single column is never equal.
    pub fn column_is_in(
        transaction: &rusqlite::Transaction<'_>,
        owner: &SettingOwner,
        setting_key: &str,
        expected: &str,
    ) -> rusqlite::Result<bool> {
        let Some(setting) = definition(setting_key) else {
            return Ok(false);
        };
        let [column] = setting.columns() else {
            return Ok(false);
        };
        let (table, key_column, key) = scope_table(owner);
        let current: Option<Option<String>> = transaction
            .query_row(
                &format!(
                    "SELECT {} FROM {table} WHERE {key_column} = ?1",
                    column.name
                ),
                params![key],
                |row| row.get(0),
            )
            .optional()?;
        Ok(current.flatten().as_deref() == Some(expected))
    }

    /// Check a value against the catalogue and store it. An invalid value is an error.
    pub fn put_value(
        &self,
        owner: &SettingOwner,
        setting_key: &str,
        value: &Value,
    ) -> Result<(), PortError> {
        let Some(setting) = definition(setting_key) else {
            return Err(PortError::other(format!("unknown setting {setting_key}")));
        };
        let cells = setting
            .cells(owner.scope(), value)
            .map_err(PortError::other)?;
        self.put(owner, setting_key, &cells)
    }

    /// The first person or device a value refers to that is not in the database, as a
    /// reason. The owner counts too. `None` when every reference exists.
    pub fn missing_reference(
        &self,
        owner: &SettingOwner,
        cells: &SettingCells,
    ) -> Result<Option<String>, PortError> {
        let mut people: Vec<&str> = Vec::new();
        let mut devices: Vec<&str> = Vec::new();
        match owner {
            SettingOwner::Household => {}
            SettingOwner::Person(person) => people.push(&person.0),
            SettingOwner::Device(device) => devices.push(&device.0),
        }
        if let SettingCells::RoutingRules(rules) = cells {
            for rule in rules {
                if let NotificationOwner::Person { person } = &rule.owner {
                    people.push(&person.0);
                }
                for target in &rule.targets {
                    match target {
                        RuleTarget::Device(device) => devices.push(&device.0),
                        RuleTarget::Person(person) => people.push(&person.0),
                    }
                }
            }
        }
        if let SettingCells::Devices(allowed) = cells {
            devices.extend(allowed.iter().map(|device| device.0.as_str()));
        }
        let mut galleries: Vec<&str> = Vec::new();
        if let SettingCells::Columns(columns) = cells {
            for (name, cell) in columns {
                if let ("wallpaper_gallery_id", Cell::Text(id)) = (*name, cell)
                    && !id.is_empty()
                {
                    galleries.push(id);
                }
            }
        }
        let checks = [
            ("person", "people", "person_id", people),
            ("device", "devices", "device_id", devices),
            ("gallery", "wallpaper_galleries", "gallery_id", galleries),
        ];
        for (kind, table, column, ids) in checks {
            let sql = format!("SELECT EXISTS (SELECT 1 FROM {table} WHERE {column} = ?1)");
            for id in ids {
                let found: bool = self
                    .db
                    .with(|connection| connection.query_row(&sql, params![id], |row| row.get(0)))?;
                if !found {
                    return Ok(Some(format!("there is no {kind} {id}")));
                }
            }
        }
        Ok(None)
    }

    /// Every routing rule, in order, with its targets and windows.
    fn read_rules(&self) -> Result<Vec<RoutingRule>, PortError> {
        type RuleRow = (String, Option<String>, Option<String>, String);
        let (rows, targets, windows): (Vec<RuleRow>, _, _) = self.db.with(|connection| {
            let rows = connection
                .prepare(
                    "SELECT rule_id, owner_person_id, source_name, arrival \
                     FROM notification_routing_rules ORDER BY rule_position",
                )?
                .query_map([], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let targets = connection
                .prepare(
                    "SELECT rule_id, target_device_id, target_person_id \
                     FROM notification_routing_rule_targets ORDER BY target_position",
                )?
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, Option<String>>(2)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let windows = connection
                .prepare(
                    "SELECT rule_id, weekday, start_minute, end_minute \
                     FROM notification_routing_rule_windows",
                )?
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        (row.get(1)?, row.get(2)?, row.get(3)?),
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok((rows, targets, windows))
        })?;
        let mut rules = Vec::with_capacity(rows.len());
        for (rule_id, owner_person_id, source_name, arrival) in rows {
            let window_rows: Vec<(String, u16, u16)> = windows
                .iter()
                .filter(|(id, _)| *id == rule_id)
                .map(|(_, window)| window.clone())
                .collect();
            let schedule = schedule_from_rows(window_rows)?;
            rules.push(RoutingRule {
                owner: match owner_person_id {
                    None => NotificationOwner::Household,
                    Some(person) => NotificationOwner::Person {
                        person: PersonId(person),
                    },
                },
                what: match source_name {
                    None => RuleWhat::Everything,
                    Some(source_name) => RuleWhat::Source { source_name },
                },
                when: if schedule.windows.is_empty() {
                    RuleWhen::Always
                } else {
                    RuleWhen::Schedule(schedule)
                },
                targets: targets
                    .iter()
                    .filter(|(id, _, _)| *id == rule_id)
                    .filter_map(|(_, device, person)| match (device, person) {
                        (Some(device), _) => Some(RuleTarget::Device(DeviceId(device.clone()))),
                        (None, Some(person)) => Some(RuleTarget::Person(PersonId(person.clone()))),
                        (None, None) => None,
                    })
                    .collect(),
                arrival: from_name(&arrival)?,
                rule_id,
            });
        }
        Ok(rules)
    }

    /// Store the checked cells of a setting, replacing what was there.
    pub fn put(
        &self,
        owner: &SettingOwner,
        setting_key: &str,
        cells: &SettingCells,
    ) -> Result<(), PortError> {
        let Some(setting) = definition(setting_key) else {
            return Err(PortError::other(format!("unknown setting {setting_key}")));
        };
        let (table, key_column, key) = scope_table(owner);
        match (&setting.shape, cells) {
            (SettingShape::Columns(_), SettingCells::Columns(cells)) => {
                let names: Vec<&str> = cells.iter().map(|(name, _)| *name).collect();
                let marks: Vec<String> = (2..names.len() + 2).map(|n| format!("?{n}")).collect();
                let updates: Vec<String> = names
                    .iter()
                    .map(|name| format!("{name} = excluded.{name}"))
                    .collect();
                let sql = format!(
                    "INSERT INTO {table} ({key_column}, {}) VALUES (?1, {}) \
                     ON CONFLICT ({key_column}) DO UPDATE SET {}",
                    names.join(", "),
                    marks.join(", "),
                    updates.join(", ")
                );
                let values =
                    std::iter::once(key).chain(cells.iter().map(|(_, cell)| sql_from(cell)));
                self.db.with(|connection| {
                    connection
                        .execute(&sql, params_from_iter(values))
                        .map(|_| ())
                })
            }
            (
                SettingShape::List {
                    table,
                    position_column,
                    value_column,
                    ..
                },
                SettingCells::List(cells),
            ) => {
                let SettingOwner::Device(device) = owner else {
                    return Err(PortError::other("a list is kept for a device"));
                };
                let delete = format!("DELETE FROM {table} WHERE device_id = ?1");
                let insert = format!(
                    "INSERT INTO {table} (device_id, {position_column}, {value_column}) \
                     VALUES (?1, ?2, ?3)"
                );
                self.db.with(|connection| {
                    let transaction = connection.transaction()?;
                    transaction.execute(&delete, params![device.0])?;
                    for (index, cell) in cells.iter().enumerate() {
                        transaction.execute(
                            &insert,
                            params![device.0, index as i64 + 1, sql_from(cell)],
                        )?;
                    }
                    transaction.commit()
                })
            }
            (SettingShape::PinnedAreas, SettingCells::PinnedAreas(areas)) => {
                let SettingOwner::Device(device) = owner else {
                    return Err(PortError::other("pinned areas are kept for a device"));
                };
                let rows = areas
                    .iter()
                    .map(|area| {
                        let kind = serde_json::to_value(area.pinned_kind)
                            .ok()
                            .and_then(|value| value.as_str().map(str::to_string))
                            .ok_or_else(|| PortError::other("a pinned kind has no name"))?;
                        Ok((i64::from(area.pin_position), kind, area.pinned_key.clone()))
                    })
                    .collect::<Result<Vec<_>, PortError>>()?;
                self.db.with(|connection| {
                    let transaction = connection.transaction()?;
                    transaction.execute(
                        "DELETE FROM device_pinned_areas WHERE device_id = ?1",
                        params![device.0],
                    )?;
                    for (pin_position, kind, pinned_key) in &rows {
                        transaction.execute(
                            "INSERT INTO device_pinned_areas \
                             (device_id, pin_position, pinned_kind, pinned_key) \
                             VALUES (?1, ?2, ?3, ?4)",
                            params![device.0, pin_position, kind, pinned_key],
                        )?;
                    }
                    transaction.commit()
                })
            }
            (SettingShape::RoutingRules, SettingCells::RoutingRules(rules)) => {
                if *owner != SettingOwner::Household {
                    return Err(PortError::other("routing rules are kept for the household"));
                }
                self.write_rules(rules)
            }
            (SettingShape::QuietHours, SettingCells::QuietHours(schedule)) => {
                let Some((table, key_column, key)) = quiet_hours_table(owner) else {
                    return Err(PortError::other(
                        "quiet hours are kept for a person or a device",
                    ));
                };
                let delete = format!("DELETE FROM {table} WHERE {key_column} = ?1");
                let insert = format!(
                    "INSERT INTO {table} ({key_column}, weekday, start_minute, end_minute) \
                     VALUES (?1, ?2, ?3, ?4)"
                );
                self.db.with(|connection| {
                    let transaction = connection.transaction()?;
                    transaction.execute(&delete, params![key])?;
                    insert_windows(&transaction, &insert, &key, schedule)?;
                    transaction.commit()
                })
            }
            (SettingShape::DevicesThatSayMore, SettingCells::Devices(devices)) => {
                let SettingOwner::Person(person) = owner else {
                    return Err(PortError::other("these devices are kept for a person"));
                };
                self.db.with(|connection| {
                    let transaction = connection.transaction()?;
                    transaction.execute(
                        "DELETE FROM person_devices_that_say_more WHERE person_id = ?1",
                        params![person.0],
                    )?;
                    for device in devices {
                        transaction.execute(
                            "INSERT INTO person_devices_that_say_more (person_id, device_id) \
                             VALUES (?1, ?2)",
                            params![person.0, device.0],
                        )?;
                    }
                    transaction.commit()
                })
            }
            _ => Err(PortError::other("the cells do not fit the setting")),
        }
    }

    /// Replace every routing rule, in one transaction.
    fn write_rules(&self, rules: &[RoutingRule]) -> Result<(), PortError> {
        self.db.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute("DELETE FROM notification_routing_rule_windows", [])?;
            transaction.execute("DELETE FROM notification_routing_rule_targets", [])?;
            transaction.execute("DELETE FROM notification_routing_rules", [])?;
            for (index, rule) in rules.iter().enumerate() {
                let owner_person_id = match &rule.owner {
                    NotificationOwner::Household => None,
                    NotificationOwner::Person { person } => Some(person.0.clone()),
                };
                let source_name = match &rule.what {
                    RuleWhat::Everything => None,
                    RuleWhat::Source { source_name } => Some(source_name.clone()),
                };
                transaction.execute(
                    "INSERT INTO notification_routing_rules \
                     (rule_id, rule_position, owner_person_id, source_name, arrival) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        rule.rule_id,
                        index as i64,
                        owner_person_id,
                        source_name,
                        name_of(&rule.arrival)
                    ],
                )?;
                for (position, target) in rule.targets.iter().enumerate() {
                    let (device, person) = match target {
                        RuleTarget::Device(device) => (Some(device.0.clone()), None),
                        RuleTarget::Person(person) => (None, Some(person.0.clone())),
                    };
                    transaction.execute(
                        "INSERT INTO notification_routing_rule_targets \
                         (rule_id, target_position, target_device_id, target_person_id) \
                         VALUES (?1, ?2, ?3, ?4)",
                        params![rule.rule_id, position as i64, device, person],
                    )?;
                }
                if let RuleWhen::Schedule(schedule) = &rule.when {
                    insert_windows(
                        &transaction,
                        "INSERT INTO notification_routing_rule_windows \
                         (rule_id, weekday, start_minute, end_minute) VALUES (?1, ?2, ?3, ?4)",
                        &rule.rule_id,
                        schedule,
                    )?;
                }
            }
            transaction.commit()
        })
    }
}

/// The table, key column and key of the quiet hours of an owner.
fn quiet_hours_table(owner: &SettingOwner) -> Option<(&'static str, &'static str, String)> {
    match owner {
        SettingOwner::Household => None,
        SettingOwner::Person(person) => {
            Some(("person_quiet_hours_windows", "person_id", person.0.clone()))
        }
        SettingOwner::Device(device) => {
            Some(("device_quiet_hours_windows", "device_id", device.0.clone()))
        }
    }
}

fn window_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<(String, u16, u16)> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
}

/// The name a unit enum has on the wire, such as `monday` or `sound`.
fn name_of<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => name,
        _ => String::new(),
    }
}

/// The enum with a wire name.
fn from_name<T: DeserializeOwned>(name: &str) -> Result<T, PortError> {
    serde_json::from_value(Value::String(name.to_string()))
        .map_err(|error| PortError::other(format!("stored name {name}: {error}")))
}

/// One row per weekday of every window.
fn insert_windows(
    transaction: &rusqlite::Transaction<'_>,
    insert: &str,
    key: &str,
    schedule: &WeeklySchedule,
) -> rusqlite::Result<()> {
    for window in &schedule.windows {
        for weekday in &window.weekdays {
            transaction.execute(
                insert,
                params![
                    key,
                    name_of(weekday),
                    window.start_minute,
                    window.end_minute
                ],
            )?;
        }
    }
    Ok(())
}

/// A schedule from rows of weekday, start and end. Rows with the same start and
/// end become one window; windows and weekdays come in week order.
fn schedule_from_rows(mut rows: Vec<(String, u16, u16)>) -> Result<WeeklySchedule, PortError> {
    let mut days = Vec::with_capacity(rows.len());
    for (name, start_minute, end_minute) in rows.drain(..) {
        days.push((from_name::<Weekday>(&name)?, start_minute, end_minute));
    }
    days.sort_by_key(|(weekday, start_minute, _)| (*weekday, *start_minute));
    let mut windows: Vec<WeeklyWindow> = Vec::new();
    for (weekday, start_minute, end_minute) in days {
        match windows
            .iter_mut()
            .find(|w| w.start_minute == start_minute && w.end_minute == end_minute)
        {
            Some(window) => window.weekdays.push(weekday),
            None => windows.push(WeeklyWindow {
                weekdays: vec![weekday],
                start_minute,
                end_minute,
            }),
        }
    }
    Ok(WeeklySchedule { windows })
}
