//! The installed models, in the tables `installed_models` (one row per
//! installed model) and `model_file_downloads` (one row per downloaded file of
//! it).

use heem_core::ports::PortError;
use heem_voice::catalogue::{CatalogueModel, ModelKind, Unpack};
use rusqlite::{OptionalExtension, params};

use crate::db::Database;

/// One installed model, as the table `installed_models` holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledModel {
    pub model_key: String,
    /// `speech_to_text`, `speech_gate`, `voice` or `speaker`.
    pub model_kind: String,
    pub installed_path: String,
    /// RFC 3339.
    pub installed_at: String,
}

/// One downloaded file of an installed model, as the table
/// `model_file_downloads` holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFileDownload {
    pub model_key: String,
    /// The file, or the folder an archive was unpacked into, relative to the
    /// models folder.
    pub saved_path: String,
    pub source_address: String,
    pub download_sha256: String,
    pub byte_count: u64,
}

impl InstalledModel {
    /// The record of `model` as installed at `installed_at`.
    pub fn of(model: &CatalogueModel, installed_at: String) -> Self {
        Self {
            model_key: model.model_key.clone(),
            model_kind: kind_name(model.model_kind).to_string(),
            installed_path: model.installed_path.clone(),
            installed_at,
        }
    }
}

impl ModelFileDownload {
    /// The downloads of `model`, one for each file the catalogue gives it.
    /// `None` when the catalogue gives the model no file to download, or a
    /// file with no place to be saved at.
    pub fn all_of(model: &CatalogueModel) -> Option<Vec<Self>> {
        if model.download_files.is_empty() {
            return None;
        }
        model
            .download_files
            .iter()
            .map(|file| {
                let saved_path = match file.unpack {
                    Unpack::None => file.saved_as.clone()?,
                    Unpack::TarBz2 => model.installed_path.clone(),
                };
                Some(Self {
                    model_key: model.model_key.clone(),
                    saved_path,
                    source_address: file.source_address.clone(),
                    download_sha256: file.download_sha256.clone(),
                    byte_count: file.byte_count,
                })
            })
            .collect()
    }
}

fn kind_name(kind: ModelKind) -> &'static str {
    match kind {
        ModelKind::SpeechToText => "speech_to_text",
        ModelKind::SpeechGate => "speech_gate",
        ModelKind::Voice => "voice",
        ModelKind::Speaker => "speaker",
    }
}

/// Reads and writes the installed models.
#[derive(Clone)]
pub struct ModelStore {
    database: Database,
}

impl ModelStore {
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    /// The row of the model, or `None` when it has none.
    pub fn recorded(&self, model_key: &str) -> Result<Option<InstalledModel>, PortError> {
        self.database.with(|connection| {
            connection
                .query_row(
                    "SELECT model_key, model_kind, installed_path, installed_at \
                     FROM installed_models WHERE model_key = ?1",
                    params![model_key],
                    |row| {
                        Ok(InstalledModel {
                            model_key: row.get(0)?,
                            model_kind: row.get(1)?,
                            installed_path: row.get(2)?,
                            installed_at: row.get(3)?,
                        })
                    },
                )
                .optional()
        })
    }

    /// The downloaded files of the model, by `saved_path`. Nothing but the
    /// tests reads them yet.
    #[cfg(test)]
    pub fn downloads(&self, model_key: &str) -> Result<Vec<ModelFileDownload>, PortError> {
        self.database.with(|connection| {
            let mut statement = connection.prepare(
                "SELECT model_key, saved_path, source_address, download_sha256, byte_count \
                 FROM model_file_downloads WHERE model_key = ?1 ORDER BY saved_path",
            )?;
            statement
                .query_map(params![model_key], |row| {
                    Ok(ModelFileDownload {
                        model_key: row.get(0)?,
                        saved_path: row.get(1)?,
                        source_address: row.get(2)?,
                        download_sha256: row.get(3)?,
                        byte_count: u64::try_from(row.get::<_, i64>(4)?).unwrap_or(0),
                    })
                })?
                .collect()
        })
    }

    /// Delete the row and the download rows of the model, in one transaction.
    /// Done before its files are replaced, so a stop in between leaves the
    /// model with no row, not a row that no longer matches its files.
    pub fn forget(&self, model_key: &str) -> Result<(), PortError> {
        self.database.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "DELETE FROM model_file_downloads WHERE model_key = ?1",
                params![model_key],
            )?;
            transaction.execute(
                "DELETE FROM installed_models WHERE model_key = ?1",
                params![model_key],
            )?;
            transaction.commit()
        })
    }

    /// Write the model as installed, with the files downloaded for it, in one
    /// transaction. The row and the download rows of an older install of the
    /// model are replaced.
    pub fn record(
        &self,
        record: &InstalledModel,
        downloads: &[ModelFileDownload],
    ) -> Result<(), PortError> {
        self.database.with(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO installed_models \
                 (model_key, model_kind, installed_path, installed_at) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT(model_key) DO UPDATE SET \
                 model_kind = excluded.model_kind, \
                 installed_path = excluded.installed_path, \
                 installed_at = excluded.installed_at",
                params![
                    record.model_key,
                    record.model_kind,
                    record.installed_path,
                    record.installed_at,
                ],
            )?;
            transaction.execute(
                "DELETE FROM model_file_downloads WHERE model_key = ?1",
                params![record.model_key],
            )?;
            for download in downloads {
                transaction.execute(
                    "INSERT INTO model_file_downloads \
                     (model_key, saved_path, source_address, download_sha256, byte_count) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        download.model_key,
                        download.saved_path,
                        download.source_address,
                        download.download_sha256,
                        i64::try_from(download.byte_count).unwrap_or(i64::MAX),
                    ],
                )?;
            }
            transaction.commit()
        })
    }
}
