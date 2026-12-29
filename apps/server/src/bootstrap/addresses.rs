//! Keeps up with the addresses the server is reached at while it runs: Tailscale
//! may come up after it, the home network may give the computer another
//! address, and the set-up chooses the household's. The certificate then names
//! the new ones, and every connected device is told.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use axum_server::tls_rustls::RustlsConfig;
use heem_protocol::{Envelope, MessageId};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use super::AppState;
use crate::network::{InterfaceAddress, host_name, interface_addresses, mdns_host_name};
use crate::pairing::addresses::addresses_for_devices;
use crate::tls::{CertificateSigner, TlsError};

/// How often the machine's addresses are read.
const ADDRESS_CHECK: Duration = Duration::from_secs(10);

/// The server's addresses, and what depends on them.
pub struct AddressWatch {
    signer: CertificateSigner,
    /// What the HTTPS listener serves. A change holds for the next connection.
    served: RustlsConfig,
    /// The machine's addresses the served certificate names.
    seen: Vec<InterfaceAddress>,
    /// The household's address the served certificate names.
    household: Option<String>,
}

impl AddressWatch {
    /// Sign the first certificate, for the addresses of this moment.
    pub fn start(signer: CertificateSigner, household: Option<String>) -> Result<Self, TlsError> {
        let seen = interface_addresses().unwrap_or_default();
        let config = signer.server_config(&host_name(), &ips(&seen), household.as_deref())?;
        Ok(Self {
            signer,
            served: RustlsConfig::from_config(config),
            seen,
            household,
        })
    }

    /// The configuration for the HTTPS listener.
    pub fn served(&self) -> RustlsConfig {
        self.served.clone()
    }

    /// The household's address the served certificate names.
    pub fn household(&self) -> Option<&str> {
        self.household.as_deref()
    }

    /// Sign a certificate that names this household address. Nothing changes
    /// before [`Self::use_household`] takes it.
    pub fn sign_for_household(
        &self,
        household: &str,
    ) -> Result<Arc<rustls::ServerConfig>, TlsError> {
        self.signer
            .server_config(&host_name(), &ips(&self.seen), Some(household))
    }

    /// Serve the certificate of [`Self::sign_for_household`] from now on, and
    /// tell the devices.
    pub fn use_household(
        &mut self,
        household: String,
        certificate: Arc<rustls::ServerConfig>,
        state: &AppState,
    ) {
        self.served.reload_from_config(certificate);
        self.household = Some(household);
        if self.keep(state) {
            tell_devices(state);
        }
    }

    /// Keep the addresses to give a device that signs in from now on. True when
    /// they changed.
    pub fn keep(&self, state: &AppState) -> bool {
        // The name works only while the server answers to it.
        let name = state.config.announce_on_mdns.then(mdns_host_name);
        state.server_addresses.set(addresses_for_devices(
            &self.seen,
            name.as_deref(),
            self.household.as_deref(),
            state.https_port(),
        ))
    }

    /// Follow the machine's addresses from now on.
    pub fn spawn(state: AppState) -> JoinHandle<()> {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(ADDRESS_CHECK);
            loop {
                interval.tick().await;
                // A reading that failed says nothing about the addresses.
                if let (Some(now), Some(watch)) = (interface_addresses(), state.address_watch.get())
                {
                    watch.lock().await.follow(now, &state);
                }
            }
        })
    }

    fn follow(&mut self, now: Vec<InterfaceAddress>, state: &AppState) {
        if now == self.seen {
            return;
        }
        // The certificate first: a browser that opens a new address needs it.
        match self
            .signer
            .server_config(&host_name(), &ips(&now), self.household.as_deref())
        {
            Ok(config) => self.served.reload_from_config(config),
            Err(error) => {
                // The addresses stay unseen, so the next look tries again.
                tracing::error!("no certificate for the changed addresses: {error}");
                return;
            }
        }
        self.seen = now;
        if self.keep(state) {
            tracing::info!("the server's addresses changed");
            tell_devices(state);
        }
    }
}

/// The watch of the running server, shared by the look every few seconds and the
/// set-up. Empty until the server has signed its first certificate.
pub type SharedAddressWatch = Arc<std::sync::OnceLock<Mutex<AddressWatch>>>;

fn ips(addresses: &[InterfaceAddress]) -> Vec<IpAddr> {
    addresses.iter().map(|address| address.ip).collect()
}

/// Tell every connected device the addresses as they are now.
fn tell_devices(state: &AppState) {
    let Some(addresses) = state.server_addresses.get() else {
        return;
    };
    // Each connection gives it an id of its own.
    let Ok(envelope) = Envelope::new(MessageId(0), &addresses) else {
        return;
    };
    for device in state.connections.connected_devices() {
        state.connections.send_to_device(&device, envelope.clone());
    }
}
