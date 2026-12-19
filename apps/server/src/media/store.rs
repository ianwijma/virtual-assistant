//! Where the connected sources are kept. Secrets are not: they are in the vault.

use heem_core::ports::PortError;
use heem_protocol::media::MediaSourceSummary;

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
