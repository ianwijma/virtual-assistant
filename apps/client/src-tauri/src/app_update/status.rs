//! What the pages are told about updates.

use serde::Serialize;

use super::releases::ReleaseChanges;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateStatus {
    /// Higher in each later snapshot.
    pub revision: u64,
    pub supported: bool,
    pub installed_version: String,
    pub release_candidates_allowed: bool,
    /// RFC 3339: the last check that worked.
    pub last_checked_at: Option<String>,
    pub checking: bool,
    pub check_failed: bool,
    pub offered: Option<OfferedUpdate>,
    pub upgrade: Upgrade,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferedUpdate {
    pub version: String,
    pub package_bytes: u64,
    /// Newest first.
    pub releases: Vec<ReleaseChanges>,
}

/// How far the upgrade is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Upgrade {
    #[default]
    None,
    Downloading {
        received_bytes: u64,
        total_bytes: u64,
    },
    WaitingForPassword,
    Installing,
    Restarting,
    Failed,
}
