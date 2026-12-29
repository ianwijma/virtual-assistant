//! The addresses the server gives its devices, so that a device finds home on
//! the home network and away from it (`session.server_addresses`).
//!
//! They are read from the machine, not stored: after a restart, or when
//! Tailscale comes up later, the machine itself says what they are.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, Mutex, PoisonError};

use heem_protocol::session::{ServerAddress, ServerAddressKind, ServerAddresses};

use crate::network::InterfaceAddress;

/// How many addresses of one kind a device is given at most. More only make
/// it wait longer when home is out of reach.
const MOST_OF_A_KIND: usize = 4;

/// How the names of interfaces start that belong to containers and virtual
/// machines on this computer. No device can reach the server there.
const INNER_INTERFACES: [&str; 17] = [
    "br-",
    "cali",
    "cilium",
    "cni",
    "docker",
    "flannel",
    "incusbr",
    "kube-",
    "lxcbr",
    "lxdbr",
    "nodelocaldns",
    "podman",
    "vEthernet",
    "veth",
    "virbr",
    "vmnet",
    "VirtualBox",
];

/// Whether another device could reach this address.
fn is_reachable(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !v4.is_loopback() && !v4.is_link_local() && v4 != Ipv4Addr::UNSPECIFIED,
        IpAddr::V6(v6) => {
            // A link-local address works only with the device's own interface.
            !v6.is_loopback()
                && (v6.segments()[0] & 0xffc0) != 0xfe80
                && v6 != Ipv6Addr::UNSPECIFIED
        }
    }
}

/// The addresses to give the devices: the household's address when one is
/// chosen, the home addresses (IPv4 first), the `.local` name when the server
/// answers to one, and the Tailscale addresses. One of these that is the
/// household's is listed once, as the household's.
///
/// A household's address that is a Tailscale number address, or a name that
/// Tailscale gives (`.ts.net`), is a Tailscale address like the others, so a
/// device still prefers home. It is told also when the machine does not have it
/// now.
pub fn addresses_for_devices(
    interfaces: &[InterfaceAddress],
    mdns_name: Option<&str>,
    household: Option<&str>,
    https_port: u16,
) -> ServerAddresses {
    let mut ips: Vec<IpAddr> = interfaces
        .iter()
        .filter(|address| {
            !INNER_INTERFACES
                .iter()
                .any(|name| address.interface_name.starts_with(name))
        })
        .map(|address| address.ip)
        .filter(|ip| is_reachable(*ip))
        .collect();
    let chosen_tailscale = household
        .and_then(|host| host.parse::<IpAddr>().ok())
        .filter(|ip| ServerAddressKind::of_ip(*ip) == ServerAddressKind::Tailscale);
    ips.extend(chosen_tailscale);
    let tailscale_name = household
        .filter(|host| host.ends_with(".ts.net"))
        .map(|host| ServerAddress {
            kind: ServerAddressKind::Tailscale,
            address: format!("{host}:{https_port}"),
        });
    let household = household.filter(|_| chosen_tailscale.is_none() && tailscale_name.is_none());
    ips.sort();
    ips.dedup();
    let of_kind = |kind: ServerAddressKind| {
        ips.iter()
            .filter(move |ip| ServerAddressKind::of_ip(**ip) == kind)
            .take(MOST_OF_A_KIND)
            .map(move |ip| ServerAddress {
                kind,
                address: std::net::SocketAddr::new(*ip, https_port).to_string(),
            })
    };
    let name = mdns_name.map(|name| ServerAddress {
        kind: ServerAddressKind::HomeName,
        address: format!("{name}:{https_port}"),
    });
    let household = household.map(|host| ServerAddress {
        kind: ServerAddressKind::Household,
        address: match host.parse::<IpAddr>() {
            Ok(ip) => std::net::SocketAddr::new(ip, https_port).to_string(),
            Err(_) => format!("{host}:{https_port}"),
        },
    });
    let others = of_kind(ServerAddressKind::Home)
        .chain(name)
        .chain(tailscale_name)
        .chain(of_kind(ServerAddressKind::Tailscale))
        .filter(|other| {
            household
                .as_ref()
                .is_none_or(|chosen| !chosen.address.eq_ignore_ascii_case(&other.address))
        });
    ServerAddresses {
        addresses: household.clone().into_iter().chain(others).collect(),
    }
}

/// The addresses as they are now. Clones share them.
#[derive(Clone, Default)]
pub struct CurrentAddresses(Arc<Mutex<Option<ServerAddresses>>>);

impl CurrentAddresses {
    /// The addresses to tell a device. None before they were read.
    pub fn get(&self) -> Option<ServerAddresses> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Keep newer addresses. True when they differ from the ones before.
    pub fn set(&self, addresses: ServerAddresses) -> bool {
        let mut current = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let changed = current.as_ref() != Some(&addresses);
        *current = Some(addresses);
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(interface_name: &str, ip: &str) -> InterfaceAddress {
        InterfaceAddress {
            interface_name: interface_name.into(),
            ip: ip.parse().unwrap(),
        }
    }

    #[test]
    fn home_comes_before_the_name_and_tailscale() {
        let told = addresses_for_devices(
            &[
                on("tailscale0", "100.101.102.103"),
                on("tailscale0", "fd7a:115c:a1e0::5"),
                on("eth0", "fd00::20"),
                on("eth0", "192.168.1.20"),
            ],
            Some("kitchen.local"),
            None,
            8443,
        );
        let told: Vec<_> = told
            .addresses
            .iter()
            .map(|address| (address.kind, address.address.as_str()))
            .collect();
        assert_eq!(
            told,
            [
                (ServerAddressKind::Home, "192.168.1.20:8443"),
                (ServerAddressKind::Home, "[fd00::20]:8443"),
                (ServerAddressKind::HomeName, "kitchen.local:8443"),
                (ServerAddressKind::Tailscale, "100.101.102.103:8443"),
                (ServerAddressKind::Tailscale, "[fd7a:115c:a1e0::5]:8443"),
            ]
        );
    }

    #[test]
    fn the_households_address_is_listed_once_and_first() {
        let machine = [on("eth0", "10.0.0.2"), on("tailscale0", "100.64.0.9")];
        for household in ["10.0.0.2", "kitchen.local"] {
            let told = addresses_for_devices(&machine, Some("Kitchen.local"), Some(household), 443);
            assert_eq!(told.addresses.len(), 3, "{household}");
            assert_eq!(told.addresses[0].kind, ServerAddressKind::Household);
            assert_eq!(told.addresses[0].address, format!("{household}:443"));
        }
    }

    #[test]
    fn a_households_tailscale_address_stays_behind_home() {
        let machine = [on("eth0", "10.0.0.2"), on("tailscale0", "100.64.0.9")];
        // The machine's own, and one it does not have now.
        for (household, told_in_all) in [
            ("100.64.0.9", 2),
            ("100.64.0.8", 3),
            ("heem.tail1.ts.net", 3),
        ] {
            let told = addresses_for_devices(&machine, None, Some(household), 443);
            assert_eq!(told.addresses.len(), told_in_all, "{household}");
            assert_eq!(told.addresses[0].address, "10.0.0.2:443");
            let chosen = format!("{household}:443");
            let listed: Vec<_> = told
                .addresses
                .iter()
                .filter(|address| address.address == chosen)
                .map(|address| address.kind)
                .collect();
            assert_eq!(listed, [ServerAddressKind::Tailscale], "{household}");
        }
    }

    #[test]
    fn what_no_device_can_reach_is_left_out() {
        let told = addresses_for_devices(
            &[
                on("lo", "127.0.0.1"),
                on("lo", "::1"),
                on("eth0", "fe80::1"),
                on("eth0", "169.254.3.4"),
                on("docker0", "172.17.0.1"),
                on("br-0a1b2c", "172.18.0.1"),
                // A bridge that is the home network itself stays.
                on("br0", "10.0.0.2"),
            ],
            None,
            None,
            443,
        );
        assert_eq!(told.addresses.len(), 1);
        assert_eq!(told.addresses[0].address, "10.0.0.2:443");
    }

    #[test]
    fn only_a_change_is_told() {
        let current = CurrentAddresses::default();
        let at_start = addresses_for_devices(&[on("eth0", "10.0.0.2")], None, None, 443);
        assert!(current.set(at_start.clone()));
        assert!(!current.set(at_start));
        let later = addresses_for_devices(
            &[on("eth0", "10.0.0.2"), on("tailscale0", "100.64.0.9")],
            None,
            None,
            443,
        );
        assert!(current.set(later.clone()));
        assert_eq!(current.get(), Some(later));
    }
}
