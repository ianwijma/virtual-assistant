//! The installed tools, in the table `vendor_tool_installs`.

use heem_core::ports::PortError;
use heem_protocol::vendor_tools::VendorToolName;
use rusqlite::{OptionalExtension, params};

use super::releases::tool_key;
use crate::db::Database;

/// One installed tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledTool {
    pub installed_version: String,
    pub binary_path: String,
    pub download_sha256: String,
    pub installed_at: i64,
}

/// Reads and writes the installed tools.
#[derive(Clone)]
pub struct InstallStore {
    database: Database,
}

impl InstallStore {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    /// The database, for a test that needs a write to fail.
    #[cfg(test)]
    pub fn database(&self) -> &Database {
        &self.database
    }

    /// The installed tool, or `None` when it is not installed.
    pub fn installed(&self, tool: VendorToolName) -> Result<Option<InstalledTool>, PortError> {
        self.database.with(|connection| {
            connection
                .query_row(
                    "SELECT installed_version, binary_path, download_sha256, installed_at \
                     FROM vendor_tool_installs WHERE tool_name = ?1",
                    params![tool_key(tool)],
                    |row| {
                        Ok(InstalledTool {
                            installed_version: row.get(0)?,
                            binary_path: row.get(1)?,
                            download_sha256: row.get(2)?,
                            installed_at: row.get(3)?,
                        })
                    },
                )
                .optional()
        })
    }

    /// Write the tool as installed, replacing an older install of it.
    pub fn record(&self, tool: VendorToolName, installed: &InstalledTool) -> Result<(), PortError> {
        self.database.with(|connection| {
            connection.execute(
                "INSERT INTO vendor_tool_installs \
                 (tool_name, installed_version, binary_path, download_sha256, installed_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(tool_name) DO UPDATE SET \
                 installed_version = excluded.installed_version, \
                 binary_path = excluded.binary_path, \
                 download_sha256 = excluded.download_sha256, \
                 installed_at = excluded.installed_at",
                params![
                    tool_key(tool),
                    installed.installed_version,
                    installed.binary_path,
                    installed.download_sha256,
                    installed.installed_at,
                ],
            )?;
            Ok(())
        })
    }
}
