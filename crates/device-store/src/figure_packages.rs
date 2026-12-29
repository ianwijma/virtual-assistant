//! The figure packages of the device store: a row per zip in `figure_packages`,
//! and the zip as a file in the `figures` folder next to the database.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use heem_core::figures::port::{AssistantFigureStore, FigurePackageStore, StoredFigurePackage};
use heem_protocol::figure_files::{AssistantFigure, FigurePackageRef};
use heem_protocol::ids::AssistantId;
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
        // Written to a unique temp file beside the target and renamed, so a crash
        // or a concurrent write never leaves a half zip under the final name.
        let written = std::fs::create_dir_all(&self.figures_folder).and_then(|()| {
            static WRITE_COUNTER: AtomicU64 = AtomicU64::new(0);
            // Only a temp file this writer created is ever removed: on
            // `AlreadyExists` a fresh name is tried and nothing is deleted.
            let mut attempts_left = 8;
            let (mut file, temp_path) = loop {
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_nanos());
                let temp_path = self.figures_folder.join(format!(
                    "{package_hash}.{}-{}-{nanos}.tmp",
                    std::process::id(),
                    WRITE_COUNTER.fetch_add(1, Ordering::Relaxed)
                ));
                match std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&temp_path)
                {
                    Ok(file) => break (file, temp_path),
                    Err(error)
                        if error.kind() == std::io::ErrorKind::AlreadyExists
                            && attempts_left > 1 =>
                    {
                        attempts_left -= 1;
                    }
                    Err(error) => return Err(error),
                }
            };
            let result = (|| {
                file.write_all(&package_bytes)?;
                file.sync_all()?;
                std::fs::rename(&temp_path, self.figures_folder.join(&file_name))
            })();
            if result.is_err() {
                let _ = std::fs::remove_file(&temp_path);
            }
            result
        });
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

impl DeviceStore {
    /// The figure each assistant is told to show, with the choices made, for the
    /// assistants whose package is kept: what a read of an assistant's figure
    /// package returns.
    pub fn readable_figure_packages(&self) -> BTreeMap<AssistantId, FigurePackageRef> {
        let kept = |package_hash: &str| {
            self.lock()
                .and_then(|connection| {
                    connection
                        .query_row(
                            "SELECT 1 FROM figure_packages WHERE package_hash = ?1",
                            params![package_hash],
                            |_| Ok(()),
                        )
                        .optional()
                        .map_err(super::port_error)
                })
                .ok()
                .flatten()
                .is_some()
        };
        self.assistant_figures()
            .into_iter()
            .filter_map(|assistant| {
                let figure = assistant.figure?;
                kept(&figure.package_hash).then_some((assistant.assistant_id, figure))
            })
            .collect()
    }
}

/// How long a package of a figure no assistant shows is kept without use.
const UNUSED_FIGURE_PACKAGE_MAX_AGE_MS: i64 = 30 * 24 * 60 * 60 * 1000;

impl DeviceStore {
    /// Clean up the figure packages, with their files:
    /// - a package of a figure no assistant shows, not used for 30 days, goes;
    /// - of a figure that is shown, the packages an assistant is assigned to
    ///   stay, with the most recently used other package of that figure,
    ///   whatever its age; every older package of it goes.
    ///
    /// A package in `keep_hashes` (being downloaded or written) is never removed.
    /// There is no limit on the size of the store.
    pub fn remove_unused_figure_packages(&self, keep_hashes: &HashSet<String>) {
        self.remove_unused_figure_packages_at(now_ms(), keep_hashes);
    }

    pub(super) fn remove_unused_figure_packages_at(
        &self,
        now_ms: i64,
        keep_hashes: &HashSet<String>,
    ) {
        let connection = match self.lock() {
            Ok(connection) => connection,
            Err(error) => {
                eprintln!("heem: figure package clean-up: {error}");
                return;
            }
        };
        // (hash, figure_id, file_name, last_used_at_ms, assigned)
        type Row = (String, String, String, i64, bool);
        let rows: Result<Vec<Row>, rusqlite::Error> = connection
            .prepare(
                "SELECT package_hash, figure_id, file_name, last_used_at_ms, \
                 package_hash IN (SELECT package_hash FROM assistant_figures) \
                 FROM figure_packages",
            )
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| {
                        Ok((
                            row.get(0)?,
                            row.get(1)?,
                            row.get(2)?,
                            row.get(3)?,
                            row.get(4)?,
                        ))
                    })?
                    .collect()
            });
        let shown: Result<HashSet<String>, rusqlite::Error> = connection
            .prepare("SELECT DISTINCT figure_id FROM assistant_figures")
            .and_then(|mut statement| statement.query_map([], |row| row.get(0))?.collect());
        let (rows, shown) = match (rows, shown) {
            (Ok(rows), Ok(shown)) => (rows, shown),
            (Err(error), _) | (_, Err(error)) => {
                eprintln!("heem: figure package clean-up: {error}");
                return;
            }
        };
        // Per shown figure, the most recently used package no assistant is
        // assigned to: the one earlier version that is kept.
        let mut latest_other: BTreeMap<&str, (i64, &str)> = BTreeMap::new();
        for (hash, figure_id, _, last_used, assigned) in &rows {
            if *assigned || !shown.contains(figure_id) {
                continue;
            }
            let entry = latest_other
                .entry(figure_id.as_str())
                .or_insert((*last_used, hash.as_str()));
            if (*last_used, hash.as_str()) > *entry {
                *entry = (*last_used, hash.as_str());
            }
        }
        let unused: Vec<(&str, &str)> = rows
            .iter()
            .filter(|(hash, figure_id, _, last_used, assigned)| {
                if *assigned || keep_hashes.contains(hash) {
                    return false;
                }
                if shown.contains(figure_id) {
                    latest_other
                        .get(figure_id.as_str())
                        .is_none_or(|(_, kept)| kept != hash)
                } else {
                    *last_used < now_ms - UNUSED_FIGURE_PACKAGE_MAX_AGE_MS
                }
            })
            .map(|(hash, _, file_name, _, _)| (hash.as_str(), file_name.as_str()))
            .collect();
        for (package_hash, file_name) in unused {
            // The file first: a file that cannot be removed keeps its row, so
            // the next clean-up tries again. A file that is gone already does not.
            match std::fs::remove_file(self.figures_folder.join(file_name)) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    eprintln!("heem: figure package {package_hash}: {error}");
                    continue;
                }
            }
            if let Err(error) = connection.execute(
                "DELETE FROM figure_packages WHERE package_hash = ?1",
                params![package_hash],
            ) {
                eprintln!("heem: figure package {package_hash}: {error}");
            }
        }
    }

    fn read_assistant_figures(&self) -> Result<Vec<AssistantFigure>, rusqlite::Error> {
        let connection = self
            .lock()
            .map_err(|error| rusqlite::Error::InvalidParameterName(error.to_string()))?;
        // One transaction, so the figures and their choices are one snapshot.
        let snapshot = connection.unchecked_transaction()?;
        let mut choices_by_assistant: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut choices = snapshot.prepare(
            "SELECT assistant_id, option_name, choice_name FROM assistant_figure_choices",
        )?;
        for row in choices.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))? {
            let (assistant_id, option_name, choice_name): (String, String, String) = row?;
            choices_by_assistant
                .entry(assistant_id)
                .or_default()
                .insert(option_name, choice_name);
        }
        let mut figures = snapshot.prepare(
            "SELECT assistant_id, figure_id, figure_version, package_hash \
             FROM assistant_figures ORDER BY assistant_id",
        )?;
        let rows = figures.query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?;
        let mut assistants = Vec::new();
        for row in rows {
            let (assistant_id, figure_id, figure_version, package_hash): (
                String,
                String,
                String,
                String,
            ) = row?;
            let choices = choices_by_assistant
                .remove(&assistant_id)
                .unwrap_or_default();
            assistants.push(AssistantFigure {
                assistant_id: AssistantId(assistant_id),
                figure: Some(FigurePackageRef {
                    figure_id,
                    figure_version,
                    package_hash,
                    choices,
                }),
            });
        }
        Ok(assistants)
    }

    fn write_assistant_figures(
        &self,
        assistants: &[AssistantFigure],
    ) -> Result<(), rusqlite::Error> {
        let mut connection = self
            .lock()
            .map_err(|error| rusqlite::Error::InvalidParameterName(error.to_string()))?;
        let transaction = connection.transaction()?;
        transaction.execute("DELETE FROM assistant_figures", [])?;
        let now = now_ms();
        for assistant in assistants {
            let Some(figure) = &assistant.figure else {
                continue;
            };
            transaction.execute(
                "INSERT INTO assistant_figures \
                 (assistant_id, figure_id, figure_version, package_hash, told_at_ms) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    assistant.assistant_id.0,
                    figure.figure_id,
                    figure.figure_version,
                    figure.package_hash,
                    now
                ],
            )?;
            for (option_name, choice_name) in &figure.choices {
                transaction.execute(
                    "INSERT INTO assistant_figure_choices (assistant_id, option_name, choice_name) \
                     VALUES (?1, ?2, ?3)",
                    params![assistant.assistant_id.0, option_name, choice_name],
                )?;
            }
        }
        transaction.commit()
    }
}

impl AssistantFigureStore for DeviceStore {
    fn assistant_figures(&self) -> Vec<AssistantFigure> {
        self.read_assistant_figures()
            .inspect_err(|error| eprintln!("heem: assistant figures: {error}"))
            .unwrap_or_default()
    }

    fn replace_assistant_figures(&self, assistants: &[AssistantFigure]) {
        if let Err(error) = self.write_assistant_figures(assistants) {
            eprintln!("heem: assistant figures: {error}");
        }
    }
}
