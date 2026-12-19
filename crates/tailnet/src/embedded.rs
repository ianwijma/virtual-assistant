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
const AUTHORIZE_TIMEOUT: Duration = Duration::from_secs(60);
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
    /// otherwise `auth_key` logs the node in. The key is never logged.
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

        let device = Device::new(&config, auth_key).await.map_err(lib_error)?;
        let not_authorized = |detail: &str| {
            NodeError::NotAuthorized(format!(
                "the tailnet node is not logged in ({detail}): the auth key is missing or rejected"
            ))
        };
        match tokio::time::timeout(AUTHORIZE_TIMEOUT, device.is_authorized()).await {
            Ok(Ok(AuthState::Authorized)) => Ok(Self { device }),
            Ok(Ok(AuthState::NotAuthorized(_))) => Err(not_authorized("interactive login needed")),
            Ok(Err(e)) => Err(not_authorized(&e.to_string())),
            Err(_) => Err(not_authorized("timed out")),
        }
    }

    pub async fn ipv4_addr(&self) -> Result<Ipv4Addr, NodeError> {
        self.device.ipv4_addr().await.map_err(lib_error)
    }

    pub async fn ipv6_addr(&self) -> Result<Ipv6Addr, NodeError> {
        self.device.ipv6_addr().await.map_err(lib_error)
    }

    /// Forward connections to `tailnet_port` on the node's tailnet IPv4 address to `local`.
    /// Only bytes are forwarded, so TLS stays end to end with the server.
    pub async fn forward(
        &self,
        tailnet_port: u16,
        local: SocketAddr,
    ) -> Result<JoinHandle<()>, NodeError> {
        let address = (self.ipv4_addr().await?, tailnet_port).into();
        let listener = self.device.tcp_listen(address).await.map_err(lib_error)?;
        Ok(tokio::spawn(async move {
            loop {
                let mut remote = match listener.accept().await {
                    Ok(stream) => stream,
                    Err(e) => {
                        tracing::warn!(error = %e, "tailnet accept failed");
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
        }))
    }

    pub async fn shutdown(self) {
        self.device.shutdown(Some(SHUTDOWN_TIMEOUT)).await;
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
