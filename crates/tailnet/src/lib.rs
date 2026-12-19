//! Tailscale networking. Native only.
//!
//! Warning: the dependency logs the auth key at trace level during the first join (target
//! `ts_control::client::register`). The application's log filter must keep `ts_control`
//! above trace.

#[cfg(not(target_arch = "wasm32"))]
mod embedded;

#[cfg(not(target_arch = "wasm32"))]
pub use embedded::{
    AUTH_KEY_VAULT_NAME, EmbeddedNode, NodeError, NodeOptions, STATE_FOLDER, state_folder,
};
