//! Updating the server program: the database copies an update leaves behind.
//!
//! Admin only; a member is refused. The notice that offers an update is a
//! notification, answered with the `accept` and `skip_version` notification
//! actions.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;
use crate::ids::Timestamp;

/// One copy of the database, made just before an update.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DatabaseCopy {
    /// The name of the file in the copies folder.
    pub file_name: String,
    /// When the copy was made.
    pub made_at: Timestamp,
    /// The version of the server program that made it.
    pub version: String,
    /// The size of the file, in bytes.
    pub size_bytes: u64,
}

/// Admin to server: list the database copies, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DatabaseCopiesList {}

impl Message for DatabaseCopiesList {
    const TYPE: &'static str = "update.database_copies.list";
}

/// Server to admin: the database copies, newest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DatabaseCopies {
    pub copies: Vec<DatabaseCopy>,
}

impl Message for DatabaseCopies {
    const TYPE: &'static str = "update.database_copies";
}

/// Admin to server: remove one database copy. Answered with `update.database_copies`
/// (the new list), or `update.refused` when the name is not a copy's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DatabaseCopyRemove {
    /// The name of the file in the copies folder.
    pub file_name: String,
}

impl Message for DatabaseCopyRemove {
    const TYPE: &'static str = "update.database_copies.remove";
}

/// The days after which a database copy is removed, as they may be chosen.
pub const COPY_REMOVAL_CHOICES_DAYS: [u16; 4] = [30, 90, 180, 365];

/// Admin to server: how long are database copies kept?
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct CopyRemovalGet {}

impl Message for CopyRemovalGet {
    const TYPE: &'static str = "update.copy_removal.get";
}

/// Admin to server: choose how long database copies are kept. The days are
/// 30, 90, 180 or 365, or `null` to keep them for ever. Any other value is
/// refused with `update.refused`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CopyRemovalSet {
    pub removal_after_days: Option<u16>,
}

impl Message for CopyRemovalSet {
    const TYPE: &'static str = "update.copy_removal.set";
}

/// Server to admin: how long database copies are kept now. 90 days until an
/// admin chooses otherwise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CopyRemoval {
    /// Days after which a copy is removed. `null`: copies are never removed.
    pub removal_after_days: Option<u16>,
}

impl Message for CopyRemoval {
    const TYPE: &'static str = "update.copy_removal";
}

/// Server to admin: an update request was not carried out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct UpdateRefused {
    pub reason: String,
}

impl Message for UpdateRefused {
    const TYPE: &'static str = "update.refused";
}
