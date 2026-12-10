//! The `screen_layouts` table.

use heem_core::ports::PortError;
use rusqlite::params;

use super::service::ScreenLayout;
use crate::db::Database;

/// The newest layout of each screen, kept in the server's database.
pub struct SqliteLayoutStore {
    db: Database,
}

impl SqliteLayoutStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Every saved layout.
    pub fn load(&self) -> Result<Vec<ScreenLayout>, PortError> {
        self.db.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT screen, layout_version, min_a2ui_catalog, a2ui_layout_json \
                 FROM screen_layouts ORDER BY screen",
            )?;
            let rows = statement.query_map([], |row| {
                let json: String = row.get(3)?;
                let a2ui_layout = serde_json::from_str(&json).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        3,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })?;
                Ok(ScreenLayout {
                    screen: row.get(0)?,
                    layout_version: row.get(1)?,
                    min_a2ui_catalog: row.get(2)?,
                    a2ui_layout,
                })
            })?;
            rows.collect()
        })
    }

    /// Save a layout, replacing the one of the same screen.
    pub fn upsert(&self, layout: &ScreenLayout, published_at: i64) -> Result<(), PortError> {
        self.db.with(|connection| {
            connection.execute(
                "INSERT INTO screen_layouts \
                 (screen, layout_version, min_a2ui_catalog, a2ui_layout_json, published_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(screen) DO UPDATE SET \
                 layout_version = excluded.layout_version, \
                 min_a2ui_catalog = excluded.min_a2ui_catalog, \
                 a2ui_layout_json = excluded.a2ui_layout_json, \
                 published_at = excluded.published_at",
                params![
                    layout.screen,
                    layout.layout_version,
                    layout.min_a2ui_catalog,
                    layout.a2ui_layout.to_string(),
                    published_at,
                ],
            )?;
            Ok(())
        })
    }
}
