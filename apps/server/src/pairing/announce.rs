//! Announcing the server on the home network with mDNS.

use heem_protocol::session::PROTOCOL_VERSION;
use mdns_sd::{ServiceDaemon, ServiceInfo};

use crate::network::mdns_host_name;

/// The service type devices look for.
pub const SERVICE_TYPE: &str = "_heem._tcp.local.";

/// A running announcement. It is withdrawn by [`MdnsAnnouncement::stop`].
pub struct MdnsAnnouncement {
    daemon: ServiceDaemon,
    service_fullname: String,
}

/// Announce the server as a `_heem._tcp` service on the HTTPS port. The TXT
/// properties are `name` (the household's name), `fp` (the fingerprint of the
/// server's key) and `v` (the protocol's major version).
pub fn announce(
    household_name: &str,
    https_port: u16,
    server_key_fingerprint: &str,
) -> Result<MdnsAnnouncement, mdns_sd::Error> {
    let daemon = ServiceDaemon::new()?;
    let protocol_major = PROTOCOL_VERSION.major.to_string();
    let properties = [
        ("name", household_name),
        ("fp", server_key_fingerprint),
        ("v", protocol_major.as_str()),
    ];
    let host = format!("{}.", mdns_host_name());
    let service = ServiceInfo::new(
        SERVICE_TYPE,
        household_name,
        &host,
        "",
        https_port,
        &properties[..],
    )?
    .enable_addr_auto();
    let service_fullname = service.get_fullname().to_string();
    daemon.register(service)?;
    Ok(MdnsAnnouncement {
        daemon,
        service_fullname,
    })
}

impl MdnsAnnouncement {
    /// Withdraw the announcement and stop announcing.
    pub fn stop(self) {
        if let Ok(done) = self.daemon.unregister(&self.service_fullname) {
            let _ = done.recv_timeout(std::time::Duration::from_secs(1));
        }
        let _ = self.daemon.shutdown();
    }
}
