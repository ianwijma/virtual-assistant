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
