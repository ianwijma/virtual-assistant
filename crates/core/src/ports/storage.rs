//! Typed stores on the device, one per functionality. The platform backs each
//! with a table of its own (SQLite on Tauri, tab storage in the browser).
//! There is no generic key-value store.

use std::sync::Arc;

use heem_protocol::ids::{ChangeId, Credential, LogId, Seq, Version};
use heem_protocol::sync::{Change, LogEvent, LogPosition, RefusedChange};

use super::{PortError, SendOutsideWasm, SyncOutsideWasm};

/// The sync client's outbox: changes that wait to be sent or answered.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait OutboxStore: SendOutsideWasm + SyncOutsideWasm {
    /// Add a change at the end of the outbox. Adding a change id that already
    /// waits adds a second entry; nothing is replaced or merged.
    async fn add(&self, change: Change) -> Result<(), PortError>;
    /// Every waiting change, oldest first.
    async fn waiting(&self) -> Result<Vec<Change>, PortError>;
    /// Take the changes with these ids out. Ids not in the outbox are ignored.
    async fn remove(&self, change_ids: Vec<ChangeId>) -> Result<(), PortError>;
    /// Base a waiting change on another version. It keeps its place and its id.
    async fn rebase(&self, change_id: &ChangeId, based_on: Version) -> Result<(), PortError>;
    /// Take the answered changes out: the ones the server accepted and the ones it
    /// refused. A store that keeps state tied to a waiting change, such as a timer hidden
    /// by a cancel that waits, gives that state back for the refused ones in the same
    /// step, so a stop between the two cannot leave it hidden. The same step keeps the
    /// person's own value of a refused change, for the person to choose.
    async fn remove_answered(
        &self,
        accepted: Vec<ChangeId>,
        refused: Vec<RefusedChange>,
    ) -> Result<(), PortError> {
        let mut all = accepted;
        all.extend(refused.into_iter().map(|answer| answer.change));
        self.remove(all).await
    }
}

/// How far the device has stored each log.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait ReadPositionStore: SendOutsideWasm + SyncOutsideWasm {
    /// The position of one log; None when the device holds nothing of it.
    async fn position(&self, log: &LogId) -> Result<Option<Seq>, PortError>;
    /// The position of every log held.
    async fn all(&self) -> Result<Vec<LogPosition>, PortError>;
    /// Set the position of one log.
    async fn set(&self, log: &LogId, seq: Seq) -> Result<(), PortError>;
}

/// The saved copy of the events of each log.
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait SavedEventStore: SendOutsideWasm + SyncOutsideWasm {
    /// Save events of one log. An event with a seq already saved for that log replaces it.
    async fn save(&self, log: &LogId, events: Vec<LogEvent>) -> Result<(), PortError>;
    /// The saved events of one log with seq > `after`, in seq order.
    async fn after(&self, log: &LogId, after: Seq) -> Result<Vec<LogEvent>, PortError>;
    /// Drop every saved event of one record of a log, and of what is in it (the keys
    /// that go on with a `/`): its share has ended.
    async fn drop_record(&self, log: &LogId, record_key: &str) -> Result<(), PortError>;
}

/// The sign-in the bridge keeps: which server, its key fingerprint, the credential.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct KeptSignIn {
    /// The server's address.
    pub address: String,
    /// The fingerprint of the server's key, when it was pinned.
    pub server_key_fingerprint: Option<String>,
    /// The credential the server granted.
    pub credential: Credential,
}

/// The bridge's kept sign-in (at most one).
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait SignInStore: SendOutsideWasm + SyncOutsideWasm {
    /// The kept sign-in, if any.
    async fn kept(&self) -> Result<Option<KeptSignIn>, PortError>;
    /// Keep a sign-in, replacing any earlier one.
    async fn keep(&self, sign_in: KeptSignIn) -> Result<(), PortError>;
    /// Forget the kept sign-in.
    async fn forget(&self) -> Result<(), PortError>;
}

/// The last page location the UI reported to the bridge (at most one).
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
pub trait LastPageStore: SendOutsideWasm + SyncOutsideWasm {
    /// The kept location, if any.
    async fn kept(&self) -> Result<Option<String>, PortError>;
    /// Keep a location, replacing any earlier one.
    async fn keep(&self, location: String) -> Result<(), PortError>;
    /// Forget the kept location.
    async fn forget(&self) -> Result<(), PortError>;
}

/// The three stores the sync client works on.
#[derive(Clone)]
pub struct SyncStores {
    /// The outbox.
    pub outbox: Arc<dyn OutboxStore>,
    /// How far each log is stored.
    pub read_positions: Arc<dyn ReadPositionStore>,
    /// The saved events of each log.
    pub saved_events: Arc<dyn SavedEventStore>,
}
