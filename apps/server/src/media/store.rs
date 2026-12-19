//! Where the connected sources are kept. Secrets are not: they are in the vault.

use heem_core::ports::PortError;
use heem_protocol::media::{MediaSourceKind, MediaSourceSummary};
use rusqlite::{OptionalExtension, params};

use crate::db::Database;

/// A connected source as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaSourceRecord {
    /// What the admin panel and the devices see.
    pub summary: MediaSourceSummary,
    /// The user's id on the server. Only Jellyfin has one.
    pub remote_user_id: Option<String>,
    /// The admin who connected it.
    pub connected_by_person_id: Option<String>,
    /// When it was connected, as RFC 3339 text.
    pub connected_at: String,
}

/// The connected sources. At most one is YouTube.
pub trait MediaSourceStore: Send + Sync {
    /// Every source, the oldest first.
    fn list(&self) -> Result<Vec<MediaSourceRecord>, PortError>;
    /// One source.
    fn get(&self, source_id: &str) -> Result<Option<MediaSourceRecord>, PortError>;
    /// Add a source. Refused when it is a second YouTube.
    fn insert(&self, record: &MediaSourceRecord) -> Result<(), PortError>;
    /// Remove a source. Whether there was one.
    fn remove(&self, source_id: &str) -> Result<bool, PortError>;
}

/// The `media_sources` table of the database.
pub struct SqliteMediaSourceStore {
    db: Database,
}

impl SqliteMediaSourceStore {
    /// A store over the database.
    pub fn new(db: Database) -> Self {
        Self { db }
    }
}

/// The text a kind is stored as.
fn kind_name(kind: MediaSourceKind) -> &'static str {
    match kind {
        MediaSourceKind::OpenSubsonic => "opensubsonic",
        MediaSourceKind::Jellyfin => "jellyfin",
        MediaSourceKind::YouTube => "youtube",
    }
}

/// The kind a stored text stands for.
fn parse_kind(name: &str) -> Option<MediaSourceKind> {
    match name {
        "opensubsonic" => Some(MediaSourceKind::OpenSubsonic),
        "jellyfin" => Some(MediaSourceKind::Jellyfin),
        "youtube" => Some(MediaSourceKind::YouTube),
        _ => None,
    }
}

const SELECT_SOURCE: &str = "SELECT source_id, source_kind, display_name, base_url, \
    account_name, remote_user_id, connected_by_person_id, connected_at FROM media_sources";

/// One row as a record.
fn record_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MediaSourceRecord> {
    let kind_text: String = row.get(1)?;
    let source_kind = parse_kind(&kind_text).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            1,
            rusqlite::types::Type::Text,
            format!("unknown media source kind {kind_text}").into(),
        )
    })?;
    Ok(MediaSourceRecord {
        summary: MediaSourceSummary {
            source_id: row.get(0)?,
            source_kind,
            display_name: row.get(2)?,
            base_url: row.get(3)?,
            account_name: row.get(4)?,
        },
        remote_user_id: row.get(5)?,
        connected_by_person_id: row.get(6)?,
        connected_at: row.get(7)?,
    })
}

impl MediaSourceStore for SqliteMediaSourceStore {
    fn list(&self) -> Result<Vec<MediaSourceRecord>, PortError> {
        self.db.with(|connection| {
            let mut statement =
                connection.prepare(&format!("{SELECT_SOURCE} ORDER BY connected_at, rowid"))?;
            statement
                .query_map([], record_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()
        })
    }

    fn get(&self, source_id: &str) -> Result<Option<MediaSourceRecord>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    &format!("{SELECT_SOURCE} WHERE source_id = ?1"),
                    params![source_id],
                    record_from_row,
                )
                .optional()
        })
    }

    fn insert(&self, record: &MediaSourceRecord) -> Result<(), PortError> {
        let summary = &record.summary;
        let added = self.db.with(|connection| {
            let result = connection.execute(
                "INSERT INTO media_sources (source_id, source_kind, display_name, base_url, \
                 account_name, remote_user_id, connected_by_person_id, connected_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    summary.source_id,
                    kind_name(summary.source_kind),
                    summary.display_name,
                    summary.base_url,
                    summary.account_name,
                    record.remote_user_id,
                    record.connected_by_person_id,
                    record.connected_at,
                ],
            );
            match result {
                Ok(_) => Ok(true),
                // The one-YouTube index refused it.
                Err(rusqlite::Error::SqliteFailure(failure, _))
                    if failure.code == rusqlite::ErrorCode::ConstraintViolation
                        && summary.source_kind == MediaSourceKind::YouTube =>
                {
                    Ok(false)
                }
                Err(error) => Err(error),
            }
        })?;
        if added {
            Ok(())
        } else {
            Err(PortError::refused("YouTube is already connected"))
        }
    }

    fn remove(&self, source_id: &str) -> Result<bool, PortError> {
        self.db.with(|connection| {
            connection
                .execute(
                    "DELETE FROM media_sources WHERE source_id = ?1",
                    params![source_id],
                )
                .map(|removed| removed > 0)
        })
    }
}

/// A store in memory, for the tests.
#[cfg(test)]
#[derive(Default)]
pub struct InMemoryMediaSourceStore {
    records: std::sync::Mutex<Vec<MediaSourceRecord>>,
}

#[cfg(test)]
impl InMemoryMediaSourceStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[cfg(test)]
impl MediaSourceStore for InMemoryMediaSourceStore {
    fn list(&self) -> Result<Vec<MediaSourceRecord>, PortError> {
        Ok(self.records.lock().unwrap().clone())
    }

    fn get(&self, source_id: &str) -> Result<Option<MediaSourceRecord>, PortError> {
        let records = self.records.lock().unwrap();
        Ok(records
            .iter()
            .find(|record| record.summary.source_id == source_id)
            .cloned())
    }

    fn insert(&self, record: &MediaSourceRecord) -> Result<(), PortError> {
        use heem_protocol::media::MediaSourceKind::YouTube;
        let mut records = self.records.lock().unwrap();
        if record.summary.source_kind == YouTube
            && records
                .iter()
                .any(|stored| stored.summary.source_kind == YouTube)
        {
            return Err(PortError::refused("YouTube is already connected"));
        }
        records.push(record.clone());
        Ok(())
    }

    fn remove(&self, source_id: &str) -> Result<bool, PortError> {
        let mut records = self.records.lock().unwrap();
        let before = records.len();
        records.retain(|record| record.summary.source_id != source_id);
        Ok(records.len() != before)
    }
}

#[cfg(test)]
mod tests {
    use heem_core::ports::PortErrorKind;

    use super::*;

    fn record(
        source_id: &str,
        source_kind: MediaSourceKind,
        connected_at: &str,
    ) -> MediaSourceRecord {
        let youtube = source_kind == MediaSourceKind::YouTube;
        MediaSourceRecord {
            summary: MediaSourceSummary {
                source_id: source_id.to_string(),
                source_kind,
                display_name: source_id.to_string(),
                base_url: (!youtube).then(|| "http://music.local".to_string()),
                account_name: (!youtube).then(|| "ian".to_string()),
            },
            remote_user_id: None,
            connected_by_person_id: Some("person-1".to_string()),
            connected_at: connected_at.to_string(),
        }
    }

    #[test]
    fn sources_round_trip_and_one_youtube() {
        let folder = tempfile::tempdir().unwrap();
        let db = Database::open(folder.path().join("heem.db")).unwrap();
        let store = SqliteMediaSourceStore::new(db);

        let later = record("b", MediaSourceKind::Jellyfin, "2026-01-02T00:00:00Z");
        let earlier = record("a", MediaSourceKind::OpenSubsonic, "2026-01-01T00:00:00Z");
        let youtube = record("y", MediaSourceKind::YouTube, "2026-01-03T00:00:00Z");
        store.insert(&later).unwrap();
        store.insert(&earlier).unwrap();
        store.insert(&youtube).unwrap();

        assert_eq!(store.list().unwrap(), vec![earlier, later.clone(), youtube]);
        assert_eq!(store.get("b").unwrap(), Some(later));
        assert_eq!(store.get("missing").unwrap(), None);

        let second = record("y2", MediaSourceKind::YouTube, "2026-01-04T00:00:00Z");
        let error = store.insert(&second).unwrap_err();
        assert_eq!(error.kind, PortErrorKind::Refused);

        assert!(store.remove("y").unwrap());
        assert!(!store.remove("y").unwrap());
        store.insert(&second).unwrap();
        assert_eq!(store.list().unwrap().len(), 3);
    }
}
