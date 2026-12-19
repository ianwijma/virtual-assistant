//! The installed models, in the table `model_files`.

use heem_core::ports::PortError;
use heem_voice::catalogue::{CatalogueModel, ModelKind};
use rusqlite::{OptionalExtension, params};

use crate::db::Database;

/// One installed model, as the table holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFileRecord {
    pub model_key: String,
    /// `speech_to_text`, `speech_gate`, `voice` or `speaker`.
    pub model_kind: String,
    pub installed_path: String,
    /// The address of the first download file.
    pub source_address: String,
    /// The checksum of the first download file.
    pub download_sha256: String,
    /// The size of all the download files together.
    pub byte_count: u64,
    /// RFC 3339.
    pub installed_at: String,
}

impl ModelFileRecord {
    /// The record of `model` as installed at `installed_at`. `None` when the
    /// catalogue gives the model no file to download.
    pub fn of(model: &CatalogueModel, installed_at: String) -> Option<Self> {
        let first = model.download_files.first()?;
        Some(Self {
            model_key: model.model_key.clone(),
            model_kind: kind_name(model.model_kind).to_string(),
            installed_path: model.installed_path.clone(),
            source_address: first.source_address.clone(),
            download_sha256: first.download_sha256.clone(),
            byte_count: model.byte_count(),
            installed_at,
        })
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
    pub fn recorded(&self, model_key: &str) -> Result<Option<ModelFileRecord>, PortError> {
        self.database.with(|connection| {
            connection
                .query_row(
                    "SELECT model_key, model_kind, installed_path, source_address, \
                     download_sha256, byte_count, installed_at \
                     FROM model_files WHERE model_key = ?1",
                    params![model_key],
                    |row| {
                        Ok(ModelFileRecord {
                            model_key: row.get(0)?,
                            model_kind: row.get(1)?,
                            installed_path: row.get(2)?,
                            source_address: row.get(3)?,
                            download_sha256: row.get(4)?,
                            byte_count: u64::try_from(row.get::<_, i64>(5)?).unwrap_or(0),
                            installed_at: row.get(6)?,
                        })
                    },
                )
                .optional()
        })
    }

    /// Write the model as installed, replacing an older row of it.
    pub fn record(&self, record: &ModelFileRecord) -> Result<(), PortError> {
        self.database.with(|connection| {
            connection.execute(
                "INSERT INTO model_files \
                 (model_key, model_kind, installed_path, source_address, \
                 download_sha256, byte_count, installed_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                 ON CONFLICT(model_key) DO UPDATE SET \
                 model_kind = excluded.model_kind, \
                 installed_path = excluded.installed_path, \
                 source_address = excluded.source_address, \
                 download_sha256 = excluded.download_sha256, \
                 byte_count = excluded.byte_count, \
                 installed_at = excluded.installed_at",
                params![
                    record.model_key,
                    record.model_kind,
                    record.installed_path,
                    record.source_address,
                    record.download_sha256,
                    i64::try_from(record.byte_count).unwrap_or(i64::MAX),
                    record.installed_at,
                ],
            )?;
            Ok(())
        })
    }
}
