//! The addresses the server can be reached at (`server_addresses`): those it
//! told, and the one this device was set up with.

use std::net::SocketAddr;

use heem_core::ports::PortError;
use heem_protocol::session::{ServerAddress, ServerAddressKind};
use rusqlite::params;

use super::{DeviceStore, port_error};

fn kind_text(kind: ServerAddressKind) -> &'static str {
    match kind {
        ServerAddressKind::Household => "household",
        ServerAddressKind::Home => "home",
        ServerAddressKind::HomeName => "home_name",
        ServerAddressKind::Tailscale => "tailscale",
    }
}

fn kind_of(text: &str) -> ServerAddressKind {
    match text {
        "household" => ServerAddressKind::Household,
        "home_name" => ServerAddressKind::HomeName,
        "tailscale" => ServerAddressKind::Tailscale,
        _ => ServerAddressKind::Home,
    }
}

/// The kind of an address the server did not tell, from what it says itself.
pub(crate) fn kind_of_address(address: &str) -> ServerAddressKind {
    if let Ok(socket) = address.parse::<SocketAddr>() {
        return ServerAddressKind::of_ip(socket.ip());
    }
    let host = address.rsplit_once(':').map_or(address, |(host, _)| host);
    let host = host.to_ascii_lowercase();
    if host.ends_with(".local") {
        ServerAddressKind::HomeName
    } else if host.ends_with(".ts.net") {
        // A name that Tailscale gives.
        ServerAddressKind::Tailscale
    } else {
        ServerAddressKind::Home
    }
}

impl DeviceStore {
    /// Keep the addresses the server told, in place of those it told before.
    /// The address the device was set up with (`joined`) stays, whatever the
    /// server says: a server in a container does not know its own. One that is
    /// no longer told gets the kind of the address itself back.
    pub fn keep_told_addresses(
        &self,
        server_key: &str,
        joined: &str,
        told: &[ServerAddress],
    ) -> Result<(), PortError> {
        let mut connection = self.lock()?;
        let transaction = connection.transaction().map_err(port_error)?;
        transaction
            .execute(
                "UPDATE server_addresses SET told_position = NULL \
                 WHERE server_key_fingerprint = ?1",
                [server_key],
            )
            .map_err(port_error)?;
        for (position, address) in (0_i64..).zip(told) {
            transaction
                .execute(
                    "INSERT INTO server_addresses \
                     (server_key_fingerprint, server_address, address_kind, told_position) \
                     VALUES (?1, ?2, ?3, ?4) \
                     ON CONFLICT(server_key_fingerprint, server_address) DO UPDATE SET \
                     address_kind = excluded.address_kind, \
                     told_position = excluded.told_position",
                    params![
                        server_key,
                        address.address,
                        kind_text(address.kind),
                        position
                    ],
                )
                .map_err(port_error)?;
        }
        transaction
            .execute(
                "DELETE FROM server_addresses WHERE server_key_fingerprint = ?1 \
                 AND told_position IS NULL AND server_address <> ?2",
                params![server_key, joined],
            )
            .map_err(port_error)?;
        // What the server told of it once, such as `household`, holds no more.
        transaction
            .execute(
                "UPDATE server_addresses SET address_kind = ?3 \
                 WHERE server_key_fingerprint = ?1 AND server_address = ?2 \
                 AND told_position IS NULL",
                params![server_key, joined, kind_text(kind_of_address(joined))],
            )
            .map_err(port_error)?;
        transaction.commit().map_err(port_error)
    }

    /// Keep that the device connected at this address. An address without a row
    /// gets one with this kind.
    pub fn keep_address_connected(
        &self,
        server_key: &str,
        address: &ServerAddress,
        now_ms: i64,
    ) -> Result<(), PortError> {
        self.lock()?
            .execute(
                "INSERT INTO server_addresses \
                 (server_key_fingerprint, server_address, address_kind, last_connected_at_ms) \
                 VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT(server_key_fingerprint, server_address) DO UPDATE SET \
                 last_connected_at_ms = excluded.last_connected_at_ms",
                params![server_key, address.address, kind_text(address.kind), now_ms],
            )
            .map_err(port_error)?;
        Ok(())
    }

    /// The addresses of the server with this key, in the order to try them: the
    /// household's, home, the home name, Tailscale. Of one kind the one that worked last comes first.
    pub fn server_addresses(&self, server_key: &str) -> Result<Vec<ServerAddress>, PortError> {
        let connection = self.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT server_address, address_kind FROM server_addresses \
                 WHERE server_key_fingerprint = ?1 \
                 ORDER BY last_connected_at_ms DESC NULLS LAST, \
                 told_position ASC NULLS LAST, server_address",
            )
            .map_err(port_error)?;
        let mut addresses: Vec<ServerAddress> = statement
            .query_map([server_key], |row| {
                Ok(ServerAddress {
                    address: row.get(0)?,
                    kind: kind_of(&row.get::<_, String>(1)?),
                })
            })
            .map_err(port_error)?
            .collect::<Result<_, _>>()
            .map_err(port_error)?;
        // Stable: the order within a kind stays.
        addresses.sort_by_key(|address| address.kind);
        Ok(addresses)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address(kind: ServerAddressKind, address: &str) -> ServerAddress {
        ServerAddress {
            kind,
            address: address.into(),
        }
    }

    fn listed(store: &DeviceStore) -> Vec<String> {
        let addresses = store.server_addresses("ab12").unwrap();
        addresses.into_iter().map(|a| a.address).collect()
    }

    #[test]
    fn home_comes_first_and_what_worked_last_leads_its_kind() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let away = address(ServerAddressKind::Tailscale, "100.64.0.9:443");
        let old = address(ServerAddressKind::Home, "192.168.1.20:443");
        let new = address(ServerAddressKind::Home, "192.168.1.30:443");
        store.keep_address_connected("ab12", &old, 1).unwrap();
        store.keep_address_connected("ab12", &away, 9).unwrap();
        store
            .keep_told_addresses("ab12", &old.address, &[new.clone(), away.clone()])
            .unwrap();
        // The address of the set-up stays, though the server does not tell it.
        assert_eq!(
            listed(&store),
            ["192.168.1.20:443", "192.168.1.30:443", "100.64.0.9:443"]
        );
        store.keep_address_connected("ab12", &new, 10).unwrap();
        assert_eq!(
            listed(&store),
            ["192.168.1.30:443", "192.168.1.20:443", "100.64.0.9:443"]
        );
        // Another server's addresses are its own.
        assert!(store.server_addresses("ff").unwrap().is_empty());
    }

    #[test]
    fn the_households_address_is_tried_first_also_when_home_worked_last() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let home = address(ServerAddressKind::Home, "192.168.1.20:443");
        let household = address(ServerAddressKind::Household, "house.example.com:443");
        store
            .keep_told_addresses("ab12", &home.address, &[household, home.clone()])
            .unwrap();
        store.keep_address_connected("ab12", &home, 1).unwrap();
        assert_eq!(
            listed(&store),
            ["house.example.com:443", "192.168.1.20:443"]
        );
    }

    #[test]
    fn a_former_household_address_the_device_joined_with_is_home_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let joined = "192.168.1.20:443";
        let old = address(ServerAddressKind::Household, joined);
        let new = address(ServerAddressKind::Household, "house.example.com:443");
        store.keep_told_addresses("ab12", joined, &[old]).unwrap();
        store.keep_address_connected("ab12", &new, 0).unwrap();
        store
            .keep_told_addresses("ab12", joined, std::slice::from_ref(&new))
            .unwrap();
        assert_eq!(
            store.server_addresses("ab12").unwrap(),
            [new, address(ServerAddressKind::Home, joined)]
        );
    }

    #[test]
    fn an_address_says_its_own_kind() {
        for (address, kind) in [
            ("192.168.1.20:443", ServerAddressKind::Home),
            ("100.64.0.9:443", ServerAddressKind::Tailscale),
            ("Kitchen.local:443", ServerAddressKind::HomeName),
            ("heem.tail1.ts.net:443", ServerAddressKind::Tailscale),
            ("house.example.com:443", ServerAddressKind::Home),
        ] {
            assert_eq!(kind_of_address(address), kind, "{address}");
        }
    }

    #[test]
    fn an_address_the_server_no_longer_tells_goes() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        let home = address(ServerAddressKind::Home, "192.168.1.20:443");
        let away = address(ServerAddressKind::Tailscale, "100.64.0.9:443");
        store
            .keep_told_addresses("ab12", &home.address, &[home.clone(), away])
            .unwrap();
        store
            .keep_told_addresses("ab12", &home.address, std::slice::from_ref(&home))
            .unwrap();
        assert_eq!(listed(&store), ["192.168.1.20:443"]);
    }
}
