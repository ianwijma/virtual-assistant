//! What every request handler can reach.

use std::net::SocketAddr;
use std::sync::Arc;

use super::ServerConfig;
use crate::db::Database;
use crate::vault::Vault;

/// The server's shared state. Clones share everything. Later parts add their
/// own fields here.
#[derive(Clone)]
pub struct AppState {
    /// How the server was started.
    pub config: Arc<ServerConfig>,
    /// The database.
    pub database: Database,
    /// The server's secrets.
    pub vault: Vault,
    /// The fingerprint of the server's key, as lowercase hex.
    pub server_key_fingerprint: Arc<str>,
    /// The certificate authority's certificate, in PEM.
    pub ca_certificate_pem: Arc<str>,
    /// The SHA-256 of the authority's certificate, as upper-case hex with colons.
    pub ca_certificate_fingerprint: Arc<str>,
    /// The address the HTTPS listener is bound to.
    pub https_addr: SocketAddr,
}

impl AppState {
    /// The port the HTTPS listener is bound to.
    pub fn https_port(&self) -> u16 {
        self.https_addr.port()
    }
}
