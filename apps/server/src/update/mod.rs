//! Updating the server program: it looks for a newer release, tells every
//! admin with a notice, and installs the release an admin accepts.
//!
//! The release list is a GitHub releases page (`HEEM_UPDATE_RELEASES_URL`) and
//! every download is checked against the minisign key
//! (`HEEM_UPDATE_PUBLIC_KEY`). Without both, update checking is off. The check
//! runs once at start; there is no timer yet.
//!
//! What the service remembers (the skipped version, which notice offers which
//! version) is in memory for now, behind [`UpdateStateStore`]. The install
//! itself is an [`Installer`], set by the part that unpacks and switches
//! programs; until one is set an accepted update is refused with a notice.

pub mod copies;
pub mod releases;
mod service;
pub mod signature;
pub mod store;
pub mod version;

pub use service::{Installer, UpdateService};
pub use store::{MemoryUpdateStateStore, UpdateStateStore};

/// The version the running server reports for updates. In a debug build the
/// environment variable `HEEM_TEST_VERSION` replaces it, so a test can run as
/// an older version.
pub fn running_version() -> String {
    #[cfg(debug_assertions)]
    if let Ok(version) = std::env::var("HEEM_TEST_VERSION") {
        return version;
    }
    env!("CARGO_PKG_VERSION").to_string()
}
