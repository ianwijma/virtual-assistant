//! Tailscale networking. Native only.

#[cfg(not(target_arch = "wasm32"))]
mod embedded;

#[cfg(not(target_arch = "wasm32"))]
pub use embedded::{
    AUTH_KEY_VAULT_NAME, EmbeddedNode, NodeError, NodeOptions, STATE_FOLDER, state_folder,
};
