//! The event log as the devices see it: the gallery events are the server's alone.

use std::sync::Arc;

use heem_core::ports::PortError;
use heem_core::ports::event_log::{Appended, EventLog, NewEvent};
use heem_protocol::ids::{DeviceId, LogId, Seq, Version};
use heem_protocol::sync::LogEvent;
use heem_protocol::wallpapers::{GALLERY_EVENT_PREFIX, is_gallery_key};

/// An event log that refuses `gallery.*` events and `gallery:` record keys pushed through it.
///
/// The wallpaper service writes its own events straight into the tables and the log, in
/// one transaction. Nothing a device pushes may add to or change a gallery.
pub struct WallpapersEventLog {
    inner: Arc<dyn EventLog>,
}

impl WallpapersEventLog {
    /// Wrap `inner`.
    pub fn new(inner: Arc<dyn EventLog>) -> Self {
        Self { inner }
    }
}

fn is_gallery_event(event: &NewEvent) -> bool {
    event.kind.starts_with(GALLERY_EVENT_PREFIX)
        || event.record_key.as_deref().is_some_and(is_gallery_key)
}

fn refused() -> Appended {
    Appended::Refused {
        current: None,
        version: Version(0),
    }
}

#[async_trait::async_trait]
impl EventLog for WallpapersEventLog {
    async fn append(&self, log: &LogId, event: NewEvent) -> Result<Appended, PortError> {
        if is_gallery_event(&event) {
            return Ok(refused());
        }
        self.inner.append(log, event).await
    }

    async fn append_from(
        &self,
        device: &DeviceId,
        log: &LogId,
        event: NewEvent,
    ) -> Result<Appended, PortError> {
        if is_gallery_event(&event) {
            return Ok(refused());
        }
        self.inner.append_from(device, log, event).await
    }

    async fn read(
        &self,
        device: &DeviceId,
        log: &LogId,
        after: Seq,
        limit: u32,
    ) -> Result<Vec<LogEvent>, PortError> {
        self.inner.read(device, log, after, limit).await
    }

    async fn logs_for(&self, device: &DeviceId) -> Result<Vec<LogId>, PortError> {
        self.inner.logs_for(device).await
    }
}
