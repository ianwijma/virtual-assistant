//! The figure packages of the device store: a row per zip in `figure_packages`,
//! and the zip as a file in the `figures` folder next to the database.

use std::collections::{BTreeMap, HashSet};

use heem_core::figures::port::{AssistantFigureStore, FigurePackageStore, StoredFigurePackage};
use heem_core::ports::PortError;
use heem_protocol::figure_files::{AssistantFigure, FigurePackageRef};
use heem_protocol::ids::AssistantId;
use rusqlite::{OptionalExtension, params};

use super::place::FIGURES_FOLDER;
use super::{DeviceStore, now, port_error};

/// A hash is lower-case hex, so it can never name a path outside the folder.
fn is_hash(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
impl FigurePackageStore for DeviceStore {
    async fn stored(&self, package_hash: &str) -> Option<Vec<u8>> {
        if !is_hash(package_hash) {
            return None;
        }
        self.read_figure_package(package_hash)
            .await
            .inspect_err(|error| eprintln!("heem: figure package {package_hash}: {error}"))
            .ok()?
    }

    async fn keep(&self, record: StoredFigurePackage, package_bytes: Vec<u8>) {
        if !is_hash(&record.package_hash) {
            eprintln!(
                "heem: figure package: not a hash: {:?}",
                record.package_hash
            );
            return;
        }
        if let Err(error) = self.write_figure_package(&record, &package_bytes).await {
            eprintln!("heem: figure package {}: {error}", record.package_hash);
        }
    }
}

impl DeviceStore {
    async fn read_figure_package(&self, package_hash: &str) -> Result<Option<Vec<u8>>, PortError> {
        let file_name: Option<String> = self
            .lock()?
            .query_row(
                "SELECT file_name FROM figure_packages WHERE package_hash = ?1",
                params![package_hash],
                |row| row.get(0),
            )
            .optional()
            .map_err(port_error)?;
        let Some(file_name) = file_name else {
            return Ok(None);
        };
        let Some(package_bytes) = self.place.read_file(FIGURES_FOLDER, &file_name).await? else {
            return Err(PortError::not_found("its file is gone"));
        };
        let used = self.lock().and_then(|connection| {
            connection
                .execute(
                    "UPDATE figure_packages SET last_used_at_ms = ?2 WHERE package_hash = ?1",
                    params![package_hash, now().0],
                )
                .map_err(port_error)
        });
        if let Err(error) = used {
            eprintln!("heem: figure package {package_hash}: {error}");
        }
        Ok(Some(package_bytes))
    }

    async fn write_figure_package(
        &self,
        record: &StoredFigurePackage,
        package_bytes: &[u8],
    ) -> Result<(), PortError> {
        let file_name = format!("{}.zip", record.package_hash);
        let written = self
            .place
            .write_file(FIGURES_FOLDER, &file_name, package_bytes)
            .await?;
        let file_name = written.file_name().to_owned();
        written.publish()?;
        self.lock()?
            .execute(
                "INSERT INTO figure_packages \
                 (package_hash, figure_id, figure_version, byte_size, file_name, stored_at_ms, \
                 last_used_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6) \
                 ON CONFLICT(package_hash) DO UPDATE SET figure_id = excluded.figure_id, \
                 figure_version = excluded.figure_version, byte_size = excluded.byte_size, \
                 file_name = excluded.file_name, stored_at_ms = excluded.stored_at_ms, \
                 last_used_at_ms = excluded.last_used_at_ms",
                params![
                    record.package_hash,
                    record.figure_id,
                    record.figure_version,
                    i64::try_from(package_bytes.len()).unwrap_or(i64::MAX),
                    file_name,
                    now().0
                ],
            )
            .map_err(port_error)?;
        self.saved().await
    }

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
                        .map_err(port_error)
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
    pub async fn remove_unused_figure_packages(&self, keep_hashes: &HashSet<String>) {
        self.remove_unused_figure_packages_at(now().0, keep_hashes)
            .await;
    }

    pub(super) async fn remove_unused_figure_packages_at(
        &self,
        now_ms: i64,
        keep_hashes: &HashSet<String>,
    ) {
        let unused = match self.unused_figure_packages(now_ms, keep_hashes) {
            Ok(unused) => unused,
            Err(error) => {
                eprintln!("heem: figure package clean-up: {error}");
                return;
            }
        };
        for (package_hash, file_name) in unused {
            // The file first: a file that cannot be removed keeps its row, so
            // the next clean-up tries again. A file that is gone already does not.
            let removed = match self.place.remove_file(FIGURES_FOLDER, &file_name).await {
                Ok(()) => self.lock().and_then(|connection| {
                    connection
                        .execute(
                            "DELETE FROM figure_packages WHERE package_hash = ?1",
                            params![package_hash],
                        )
                        .map_err(port_error)
                }),
                Err(error) => Err(error),
            };
            if let Err(error) = removed {
                eprintln!("heem: figure package {package_hash}: {error}");
            }
        }
    }

    /// The hash and the file name of each package the clean-up removes.
    fn unused_figure_packages(
        &self,
        now_ms: i64,
        keep_hashes: &HashSet<String>,
    ) -> Result<Vec<(String, String)>, PortError> {
        let connection = self.lock()?;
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
        let rows = rows.map_err(port_error)?;
        let shown = shown.map_err(port_error)?;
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
        Ok(rows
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
            .map(|(hash, _, file_name, _, _)| (hash.clone(), file_name.clone()))
            .collect())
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
        let now = now().0;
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
