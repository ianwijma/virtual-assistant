//! The household's one address: a number address or a domain name, chosen in
//! the set-up. The certificate names it and the devices try it first.

use std::net::IpAddr;
use std::time::Duration;

use heem_core::ports::PortError;
use heem_core::settings::{HOUSEHOLD_ADDRESS, SettingOwner};

use crate::network::{interface_addresses, mdns_host_name};
use crate::settings::SqliteSettingStore;

/// How long a name is looked up before it counts as not leading here.
const LOOKUP_LIMIT: Duration = Duration::from_secs(3);

/// Whether an address that [`household_host`] gave leads to this machine. A
/// lookup that fails or takes too long says it does not. The machine's own
/// `.local` name needs no lookup while the server announces it.
pub async fn leads_here(host: &str, announces_on_mdns: bool) -> bool {
    // A loopback address leads each device to itself, not to the server.
    let machine: Vec<IpAddr> = interface_addresses()
        .unwrap_or_default()
        .into_iter()
        .map(|address| address.ip)
        .filter(|ip| !ip.is_loopback())
        .collect();
    let announced = announces_on_mdns.then(mdns_host_name);
    let announced = announced.as_deref();
    if host.parse::<IpAddr>().is_ok() || is_announced(host, announced) {
        return leads_to(host, announced, &[], &machine);
    }
    let resolved: Vec<IpAddr> =
        match tokio::time::timeout(LOOKUP_LIMIT, tokio::net::lookup_host((host, 0))).await {
            Ok(Ok(found)) => found.map(|socket| socket.ip()).collect(),
            _ => Vec::new(),
        };
    leads_to(host, announced, &resolved, &machine)
}

fn is_announced(host: &str, announced: Option<&str>) -> bool {
    announced.is_some_and(|name| host.eq_ignore_ascii_case(name))
}

/// Whether the address leads to the machine with these addresses, which
/// announces this name, when its own name resolves to `resolved`.
fn leads_to(host: &str, announced: Option<&str>, resolved: &[IpAddr], machine: &[IpAddr]) -> bool {
    let is_machines = |ip: &IpAddr| {
        machine
            .iter()
            .any(|own| own.to_canonical() == ip.to_canonical())
    };
    match host.parse() {
        Ok(ip) => is_machines(&ip),
        Err(_) => is_announced(host, announced) || resolved.iter().any(is_machines),
    }
}

/// The household's address as it was chosen. None before that.
pub fn stored(values: &SqliteSettingStore) -> Result<Option<String>, PortError> {
    Ok(values
        .value(&SettingOwner::Household, HOUSEHOLD_ADDRESS)?
        .and_then(|value| value.as_str().map(str::to_owned)))
}

/// What a person entered, as the server keeps it: a number address or a domain
/// name in lowercase, without brackets or a trailing dot. None when it is
/// neither, or no other device could reach the server there.
pub fn household_host(entered: &str) -> Option<String> {
    let entered = entered.trim();
    if !entered.is_ascii() {
        return None;
    }
    let host = entered.to_ascii_lowercase();
    let host = host.strip_suffix('.').unwrap_or(&host);
    if let Some(inner) = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return match inner.parse() {
            Ok(ip @ IpAddr::V6(_)) => number_address(ip),
            _ => None,
        };
    }
    if let Ok(ip) = host.parse() {
        return number_address(ip);
    }
    is_domain_name(host).then(|| host.to_owned())
}

fn number_address(ip: IpAddr) -> Option<String> {
    // An IPv4 address written as IPv6 is the IPv4 address.
    let ip = ip.to_canonical();
    let no_host = match ip {
        IpAddr::V4(v4) => v4.is_link_local() || v4.is_broadcast(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) == 0xfe80,
    };
    let refused = ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() || no_host;
    (!refused).then(|| ip.to_string())
}

/// Whether a browser reads a name that ends in this label as a number address:
/// digits only, or `0x` with hex digits.
fn reads_as_number(last_label: &str) -> bool {
    last_label.bytes().all(|byte| byte.is_ascii_digit())
        || last_label
            .strip_prefix("0x")
            .is_some_and(|hex| hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// A name of one label or more, such as `kitchen` or `home.example.com`.
fn is_domain_name(host: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    let Some(last) = labels.last() else {
        return false;
    };
    host.len() <= 253
        && labels.iter().all(|label| {
            (1..=63).contains(&label.len())
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
        && !reads_as_number(last)
        // These lead each device to itself.
        && *last != "localhost"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_address_or_a_domain_name_is_kept_in_one_form() {
        for (entered, kept) in [
            (" 192.168.1.20 ", "192.168.1.20"),
            ("[FD00::0001]", "fd00::1"),
            ("fd00::1", "fd00::1"),
            ("Home.Example.COM.", "home.example.com"),
            ("my-home.example", "my-home.example"),
            ("Kitchen", "kitchen"),
            ("kitchen.local", "kitchen.local"),
            ("100.101.102.103", "100.101.102.103"),
            ("fd7a:115c:a1e0::5", "fd7a:115c:a1e0::5"),
        ] {
            assert_eq!(household_host(entered).as_deref(), Some(kept), "{entered}");
        }
    }

    #[test]
    fn what_is_no_address_of_the_household_is_refused() {
        let long_label = format!("{}.example", "a".repeat(64));
        for entered in [
            "",
            "https://home.example.com",
            "home.example.com:8443",
            "home.example.com/app",
            "192.168.1.20:443",
            "[192.168.1.20]",
            "127.0.0.1",
            "::1",
            "::ffff:127.0.0.1",
            "0.0.0.0",
            "169.254.3.4",
            "fe80::1",
            "224.0.0.1",
            "255.255.255.255",
            "localhost",
            "pi.localhost",
            "999.999.999.999",
            "2130706433",
            "0x7f000001",
            "0x",
            "host.0X1F",
            "-a.example",
            "a..example",
            "hëem.example",
            long_label.as_str(),
        ] {
            assert_eq!(household_host(entered), None, "{entered}");
        }
    }

    #[test]
    fn an_address_leads_here_by_its_number_its_announced_name_or_what_it_resolves_to() {
        let machine: Vec<IpAddr> = vec!["192.168.1.20".parse().unwrap()];
        let other: IpAddr = "192.168.1.99".parse().unwrap();
        let announced = Some("Kitchen.local");
        let leads = |host, resolved: &[IpAddr]| leads_to(host, announced, resolved, &machine);
        assert!(leads("192.168.1.20", &[]));
        assert!(!leads("192.168.1.99", &[]));
        assert!(leads("kitchen.local", &[]));
        // Looked up like any other name.
        assert!(!leads("kitchen", &[]));
        assert!(!leads_to("kitchen.local", None, &[], &machine));
        assert!(leads("home.example.com", &[other, machine[0]]));
        assert!(!leads("home.example.com", &[other]));
        assert!(!leads("home.example.com", &[]));
    }
}
