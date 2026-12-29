//! The screen layouts the device holds from the server (`held_screen_layouts`):
//! one row per screen, the newest kept.

use std::time::{SystemTime, UNIX_EPOCH};

use heem_core::layouts::{HeldLayoutStore, ScreenLayout};
use rusqlite::{OptionalExtension, params};

use super::{DeviceStore, port_error};

impl HeldLayoutStore for DeviceStore {
    fn get(&self, screen: &str) -> Option<ScreenLayout> {
        let connection = self.lock().ok()?;
        let row = connection
            .query_row(
                "SELECT layout_version, min_a2ui_catalog, a2ui_layout \
                 FROM held_screen_layouts WHERE screen = ?1",
                params![screen],
                |row| {
                    Ok((
                        row.get::<_, u32>(0)?,
                        row.get::<_, u32>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(port_error);
        match row {
            Ok(Some((layout_version, min_a2ui_catalog, text))) => Some(ScreenLayout {
                screen: screen.to_owned(),
                layout_version,
                min_a2ui_catalog,
                a2ui_layout: serde_json::from_str(&text).ok()?,
            }),
            Ok(None) => None,
            Err(error) => {
                eprintln!("heem: could not read a held layout: {error}");
                None
            }
        }
    }

    fn put(&self, layout: ScreenLayout) {
        let received_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis() as i64);
        let result = self.lock().and_then(|connection| {
            connection
                .execute(
                    "INSERT INTO held_screen_layouts \
                     (screen, layout_version, min_a2ui_catalog, a2ui_layout, received_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5) \
                     ON CONFLICT(screen) DO UPDATE SET \
                     layout_version = excluded.layout_version, \
                     min_a2ui_catalog = excluded.min_a2ui_catalog, \
                     a2ui_layout = excluded.a2ui_layout, \
                     received_at = excluded.received_at",
                    params![
                        layout.screen,
                        layout.layout_version,
                        layout.min_a2ui_catalog,
                        layout.a2ui_layout.to_string(),
                        received_at
                    ],
                )
                .map_err(port_error)
        });
        if let Err(error) = result {
            eprintln!("heem: could not keep a layout: {error}");
        }
    }
}
