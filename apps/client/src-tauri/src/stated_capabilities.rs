//! What this device can do, for the pairing page. The server goes by what the
//! registration states until the app connects again, so the page states exactly
//! what the relay's hello carries: both come from the one [`RelayCore`].

use heem_bridge::relay::RelayCore;
use heem_protocol::session::Capabilities;

/// The capabilities of the hello, kept in the app's state.
#[derive(Clone)]
pub struct StatedCapabilities(Capabilities);

impl StatedCapabilities {
    pub fn of(core: &RelayCore) -> Self {
        Self(core.capabilities().clone())
    }
}

#[tauri::command]
pub fn device_capabilities(stated: tauri::State<'_, StatedCapabilities>) -> Capabilities {
    stated.0.clone()
}
