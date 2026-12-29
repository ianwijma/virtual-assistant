//! Updating the server program: it looks for a newer release, tells every
//! admin with a notice, and installs the release an admin accepts.
//!
//! The release list is a GitHub releases page (`HEEM_UPDATE_RELEASES_URL`) and
//! every download is checked against the minisign key
//! (`HEEM_UPDATE_PUBLIC_KEY`). Without both, update checking is off. The check
//! runs at start, once a day after that, and after an admin skips a version.
//!
//! What the service remembers (the skipped versions, which notice offers which
//! version, how long database copies are kept) is in tables of its own, behind
//! [`UpdateStateStore`]. The install itself is an [`Installer`], set by the part that unpacks and switches
//! programs; until one is set an accepted update is refused with a notice.

pub mod copies;
pub mod install;
pub mod layout;
pub mod releases;
mod service;
pub mod signature;
pub mod store;
pub mod supervisor;
pub mod version;

use std::sync::Arc;

pub use service::{Installer, UpdateService};
pub use store::{SqliteUpdateStateStore, UpdateStateStore};
use tokio::sync::Notify;

use crate::bootstrap::AppState;

/// Set when the supervisor started this server: only then can an update
/// restart it as a new program. A server that nobody restarts does not install.
const SUPERVISED_VARIABLE: &str = "HEEM_SUPERVISED";

/// At the start of the server, once its state is built: let an accepted update
/// install as a program (when update checking is on and the supervisor runs this
/// server), and tell the admins about an update that was rolled back.
/// `stop_requested` is notified when the server must stop for the new program.
///
/// A container is not told apart from the program form: it is supervised or not
/// by the same rule, so a container that does not run `supervise` installs nothing.
pub fn start_updates(state: &AppState, stop_requested: Arc<Notify>) {
    if state.update.is_enabled() && std::env::var_os(SUPERVISED_VARIABLE).is_some() {
        state
            .update
            .set_installer(Arc::new(install::ProgramInstaller::new(
                state.config.data_dir.clone(),
                stop_requested,
                crate::bootstrap::served_admin_dir(state.config.admin_dir.clone()),
                crate::bootstrap::served_web_app_dir(state.config.web_app_dir.clone()),
            )));
    }
    state.update.tell_rolled_back();
    state.update.tell_not_installed();
}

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
