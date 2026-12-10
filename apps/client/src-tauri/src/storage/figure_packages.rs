//! The figure packages of the device store: a row per zip in `figure_packages`,
//! and the zip as a file in the `figures` folder next to the database.

use std::time::{SystemTime, UNIX_EPOCH};

use heem_core::figures::port::{FigurePackageStore, StoredFigurePackage};
use rusqlite::{OptionalExtension, params};

use super::DeviceStore;

/// Now, in milliseconds since 1970.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_millis()).ok())
        .unwrap_or(0)
}

/// A hash is lower-case hex, so it can never name a path outside the folder.
fn is_hash(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl FigurePackageStore for DeviceStore {
    fn stored(&self, package_hash: &str) -> Option<Vec<u8>> {
        if !is_hash(package_hash) {
            return None;
        }
        let connection = match self.lock() {
            Ok(connection) => connection,
            Err(error) => {
                eprintln!("heem: figure package {package_hash}: {error}");
                return None;
            }
        };
        let file_name: String = connection
            .query_row(
                "SELECT file_name FROM figure_packages WHERE package_hash = ?1",
                params![package_hash],
                |row| row.get(0),
            )
            .optional()
            .inspect_err(|error| eprintln!("heem: figure package {package_hash}: {error}"))
            .ok()??;
        let bytes = std::fs::read(self.figures_folder.join(file_name))
            .inspect_err(|error| eprintln!("heem: figure package {package_hash}: {error}"))
            .ok()?;
        if let Err(error) = connection.execute(
            "UPDATE figure_packages SET last_used_at_ms = ?2 WHERE package_hash = ?1",
            params![package_hash, now_ms()],
        ) {
            eprintln!("heem: figure package {package_hash}: {error}");
        }
        Some(bytes)
    }

    fn keep(&self, record: StoredFigurePackage, package_bytes: Vec<u8>) {
        let package_hash = record.package_hash;
        if !is_hash(&package_hash) {
            eprintln!("heem: figure package: not a hash: {package_hash:?}");
            return;
        }
        let file_name = format!("{package_hash}.zip");
        let written = std::fs::create_dir_all(&self.figures_folder)
            .and_then(|()| std::fs::write(self.figures_folder.join(&file_name), &package_bytes));
        if let Err(error) = written {
            eprintln!("heem: figure package {package_hash}: {error}");
            return;
        }
        let connection = match self.lock() {
            Ok(connection) => connection,
            Err(error) => {
                eprintln!("heem: figure package {package_hash}: {error}");
                return;
            }
        };
        let now = now_ms();
        let byte_size = i64::try_from(package_bytes.len()).unwrap_or(i64::MAX);
        if let Err(error) = connection.execute(
            "INSERT INTO figure_packages \
             (package_hash, figure_id, figure_version, byte_size, file_name, stored_at_ms, \
             last_used_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6) \
             ON CONFLICT(package_hash) DO UPDATE SET figure_id = excluded.figure_id, \
             figure_version = excluded.figure_version, byte_size = excluded.byte_size, \
             file_name = excluded.file_name, stored_at_ms = excluded.stored_at_ms, \
             last_used_at_ms = excluded.last_used_at_ms",
            params![
                package_hash,
                record.figure_id,
                record.figure_version,
                byte_size,
                file_name,
                now
            ],
        ) {
            eprintln!("heem: figure package {package_hash}: {error}");
        }
    }
}
