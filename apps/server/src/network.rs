//! What the server knows about the machine it runs on.

use std::net::IpAddr;

/// The machine's host name without a trailing dot or `.local`, or `heem` when
/// it has none that can be read. The certificate and the mDNS announcement both
/// build `<name>.local` from this one name.
pub fn host_name() -> String {
    hostname::get()
        .ok()
        .and_then(|name| name.into_string().ok())
        .map(|name| normalize_host_name(&name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "heem".to_string())
}

/// The machine's mDNS name, `<host name>.local`.
pub fn mdns_host_name() -> String {
    format!("{}.local", host_name())
}

/// Strip a trailing dot and then a trailing `.local` from a host name.
fn normalize_host_name(raw: &str) -> String {
    let name = raw.strip_suffix('.').unwrap_or(raw);
    // Host names do not tell upper from lower case.
    let cut = name.len().saturating_sub(".local".len());
    match name.get(cut..) {
        Some(end) if end.eq_ignore_ascii_case(".local") => name[..cut].to_string(),
        _ => name.to_string(),
    }
}

/// Every address of the machine's network interfaces.
pub fn interface_addresses() -> Vec<IpAddr> {
    if_addrs::get_if_addrs()
        .map(|interfaces| interfaces.into_iter().map(|i| i.ip()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::normalize_host_name;

    #[test]
    fn test_normalize_host_name_strips_trailing_dot_and_local() {
        assert_eq!(normalize_host_name("kitchen"), "kitchen");
        assert_eq!(normalize_host_name("kitchen.local"), "kitchen");
        assert_eq!(normalize_host_name("kitchen.local."), "kitchen");
        assert_eq!(normalize_host_name("kitchen."), "kitchen");
        assert_eq!(normalize_host_name("kitchen.LOCAL"), "kitchen");
    }
}
