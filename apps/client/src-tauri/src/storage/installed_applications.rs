//! The applications installed on this computer (`installed_applications`),
//! read from its desktop entries and found by name in the launcher.

use heem_core::ports::PortError;
use rusqlite::{Connection, OptionalExtension, Row, params};

use super::port_error;

/// One installed application, as its desktop entry describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct InstalledApplication {
    /// The desktop file ID, such as `org.gnome.Calculator.desktop`.
    pub desktop_file_id: String,
    /// The Name of the entry.
    pub application_name: String,
    /// The Exec line as written, field codes included.
    pub exec_line: String,
    /// The absolute path of the desktop entry.
    pub desktop_file_path: String,
    /// The Icon key, when the entry has one.
    pub icon_name: Option<String>,
}

fn application_from_row(row: &Row<'_>) -> rusqlite::Result<InstalledApplication> {
    Ok(InstalledApplication {
        desktop_file_id: row.get(0)?,
        application_name: row.get(1)?,
        exec_line: row.get(2)?,
        desktop_file_path: row.get(3)?,
        icon_name: row.get(4)?,
    })
}

const COLUMNS: &str = "desktop_file_id, application_name, exec_line, desktop_file_path, icon_name";

/// Make the table hold exactly these applications: rows that are not in the
/// list are gone, the others are written. One transaction, so a reader never
/// sees a half-replaced list.
pub fn replace_installed_applications(
    connection: &mut Connection,
    applications: &[InstalledApplication],
) -> Result<(), PortError> {
    let transaction = connection.transaction().map_err(port_error)?;
    transaction
        .execute("DELETE FROM installed_applications", [])
        .map_err(port_error)?;
    for application in applications {
        transaction
            .execute(
                "INSERT INTO installed_applications \
                 (desktop_file_id, application_name, exec_line, desktop_file_path, icon_name) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(desktop_file_id) DO UPDATE SET \
                 application_name = excluded.application_name, \
                 exec_line = excluded.exec_line, \
                 desktop_file_path = excluded.desktop_file_path, \
                 icon_name = excluded.icon_name",
                params![
                    application.desktop_file_id,
                    application.application_name,
                    application.exec_line,
                    application.desktop_file_path,
                    application.icon_name,
                ],
            )
            .map_err(port_error)?;
    }
    transaction.commit().map_err(port_error)
}

/// Every installed application, ordered by name.
pub fn installed_applications(
    connection: &Connection,
) -> Result<Vec<InstalledApplication>, PortError> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT {COLUMNS} FROM installed_applications \
             ORDER BY application_name, desktop_file_id"
        ))
        .map_err(port_error)?;
    statement
        .query_map([], application_from_row)
        .map_err(port_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(port_error)
}

/// The application with this desktop file ID, if it is installed.
pub fn installed_application(
    connection: &Connection,
    desktop_file_id: &str,
) -> Result<Option<InstalledApplication>, PortError> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM installed_applications WHERE desktop_file_id = ?1"),
            params![desktop_file_id],
            application_from_row,
        )
        .optional()
        .map_err(port_error)
}
