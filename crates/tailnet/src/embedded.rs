//! The embedded Tailscale node: the server joins the tailnet as its own node.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::time::Duration;

use tailscale::config::BadFormatBehavior;
use tailscale::{AuthState, Config, Device};
use tokio::task::JoinHandle;

/// The vault name of the auth key, used while the node state is not logged in.
pub const AUTH_KEY_VAULT_NAME: &str = "tailscale_auth_key";

/// The folder in the data folder that holds the node state.
pub const STATE_FOLDER: &str = "tailnet";

const KEY_FILE_NAME: &str = "keys.json";
const START_TIMEOUT: Duration = Duration::from_secs(60);
/// Stop forwarding after this many accept errors in a row: the listener or node is gone.
const MAX_ACCEPT_ERRORS: u32 = 10;
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

/// The node state folder inside the data folder.
pub fn state_folder(data_dir: &Path) -> PathBuf {
    data_dir.join(STATE_FOLDER)
}

/// What can go wrong while starting the node.
#[derive(Debug)]
pub enum NodeError {
    /// The state folder could not be created.
    StateFolder(std::io::Error),
    /// The Tailscale library failed.
    Tailscale(String),
    /// The node did not become authorized in time, or the key was rejected.
    NotAuthorized(String),
}

impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StateFolder(e) => write!(f, "cannot create the tailnet state folder: {e}"),
            Self::Tailscale(e) => write!(f, "tailscale: {e}"),
            Self::NotAuthorized(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for NodeError {}

fn lib_error(e: tailscale::Error) -> NodeError {
    NodeError::Tailscale(e.to_string())
}

/// How the node presents itself on the tailnet.
pub struct NodeOptions {
    pub hostname: String,
    /// The node is removed from the tailnet soon after it goes offline. For tests only.
    pub ephemeral: bool,
}

/// The server's own node on the tailnet.
pub struct EmbeddedNode {
    device: Device,
}

impl EmbeddedNode {
    /// Join the tailnet. The state in `state_folder` is used when it is already logged in;
    /// otherwise `auth_key` logs the node in. This crate never logs the key. The whole start
    /// (control connection, authorisation, address) must finish within 60 seconds.
    ///
    /// Warning: the dependency logs the registration request, with the auth key, at TRACE
    /// level during the first join (target `ts_control::client::register`, `ts_control` 0.7.1).
    /// The application's log filter must keep that target (or all of `ts_control`) above
    /// trace, for example `ts_control=info`.
    pub async fn start(
        state_folder: &Path,
        auth_key: Option<String>,
        options: NodeOptions,
    ) -> Result<Self, NodeError> {
        create_state_folder(state_folder).map_err(NodeError::StateFolder)?;

        let key_state = tailscale::config::load_key_file(
            state_folder.join(KEY_FILE_NAME),
            BadFormatBehavior::Error,
        )
        .await
        .map_err(lib_error)?;
        let config = Config {
            key_state,
            requested_hostname: Some(options.hostname),
            ephemeral: options.ephemeral,
            ..Default::default()
        };

        // One deadline covers the control connection, the authorisation and the address.
        tokio::time::timeout(START_TIMEOUT, async {
            let device = Device::new(&config, auth_key).await.map_err(lib_error)?;
            let not_authorized = |detail: &str| {
                NodeError::NotAuthorized(format!(
                    "the tailnet node is not logged in ({detail}): the auth key is missing or rejected"
                ))
            };
            match device.is_authorized().await {
                Ok(AuthState::Authorized) => {}
                Ok(AuthState::NotAuthorized(_)) => {
                    return Err(not_authorized("interactive login needed"));
                }
                Err(e) => return Err(not_authorized(&e.to_string())),
            }
            device.ipv4_addr().await.map_err(lib_error)?;
            Ok(Self { device })
        })
        .await
        .unwrap_or_else(|_| {
            Err(NodeError::NotAuthorized(format!(
                "the tailnet node did not come up within {} seconds (control connection, \
                 authorisation or address)",
                START_TIMEOUT.as_secs()
            )))
        })
    }

    pub async fn ipv4_addr(&self) -> Result<Ipv4Addr, NodeError> {
        self.device.ipv4_addr().await.map_err(lib_error)
    }

    pub async fn ipv6_addr(&self) -> Result<Ipv6Addr, NodeError> {
        self.device.ipv6_addr().await.map_err(lib_error)
    }

    /// Forward connections to `tailnet_port` on the node's tailnet IPv4 and IPv6 addresses
    /// to `local`. Only bytes are forwarded, so TLS stays end to end with the server.
    /// The task ends when accepting fails [`MAX_ACCEPT_ERRORS`] times in a row on an address.
    pub async fn forward(
        &self,
        tailnet_port: u16,
        local: SocketAddr,
    ) -> Result<JoinHandle<()>, NodeError> {
        let v4 = (self.ipv4_addr().await?, tailnet_port).into();
        let v6 = (self.ipv6_addr().await?, tailnet_port).into();
        let listener_v4 = self.device.tcp_listen(v4).await.map_err(lib_error)?;
        let listener_v6 = self.device.tcp_listen(v6).await.map_err(lib_error)?;
        Ok(tokio::spawn(async move {
            tokio::join!(
                accept_loop(listener_v4, local),
                accept_loop(listener_v6, local)
            );
        }))
    }

    pub async fn shutdown(self) {
        self.device.shutdown(Some(SHUTDOWN_TIMEOUT)).await;
    }
}

/// The library does not tell a closed listener from a failed connection, so a run of errors
/// ends the loop; one success resets the count.
async fn accept_loop(listener: tailscale::netstack::TcpListener, local: SocketAddr) {
    let mut errors = 0;
    loop {
        let mut remote = match listener.accept().await {
            Ok(stream) => {
                errors = 0;
                stream
            }
            Err(e) => {
                errors += 1;
                tracing::warn!(error = %e, errors, "tailnet accept failed");
                if errors >= MAX_ACCEPT_ERRORS {
                    tracing::error!("tailnet forward stopped: too many accept errors");
                    return;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        tokio::spawn(async move {
            let mut target = match tokio::net::TcpStream::connect(local).await {
                Ok(stream) => stream,
                Err(e) => {
                    tracing::warn!(error = %e, %local, "tailnet forward: connect failed");
                    return;
                }
            };
            if let Err(e) = tokio::io::copy_bidirectional(&mut remote, &mut target).await {
                tracing::debug!(error = %e, "tailnet forward: connection ended");
            }
        });
    }
}

fn create_state_folder(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_folder_is_inside_the_data_folder() {
        assert_eq!(
            state_folder(Path::new("/data")),
            PathBuf::from("/data/tailnet")
        );
    }

    #[cfg(unix)]
    #[test]
    fn state_folder_is_created_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let folder = state_folder(dir.path());
        create_state_folder(&folder).unwrap();
        let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}
