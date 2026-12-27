//! Finds home, at home and away: the way to the one server this device is
//! signed in to, over whichever of its addresses works.
//!
//! The relay knows the server by the address it was set up with, and asks for a
//! connection to that. This tries every address the device keeps for the
//! server's key, home first and the others right next to it. Each must show that
//! key before anything is sent, so another device on an old address of the
//! server, or a server in another home, never hears who this device is.
//!
//! The sign-in belongs to the key and the address of the set-up. Changing from
//! one address to another is a lost connection to the rest of the app, never a
//! sign-out.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use heem_bridge::native_network::{Arrived, PinnedNetwork, Pulse, own_address_towards};
use heem_bridge::relay::{RelayCore, SessionEvent, SessionSender, Standing, connection_url};
use heem_core::ports::PortError;
use heem_core::ports::network::{Connection, Network};
use heem_protocol::session::{ServerAddress, ServerAddressKind, ServerAddresses};
use heem_protocol::voice::{DeviceState, VoiceState};
use heem_protocol::{Envelope, Message};

use crate::lock;
use crate::storage::DeviceStore;
use crate::stored_server::normal_address;

/// How long an address is tried alone before the next one is tried next to it.
const HEAD_START: Duration = Duration::from_millis(300);

/// How often the device looks whether its network changed. Looking sends
/// nothing, and it does not wake a phone that sleeps.
const LOOK_EVERY: Duration = Duration::from_secs(3);

/// How long an address may take to answer, when it is only asked whether it
/// does.
const ANSWER_WITHIN: Duration = Duration::from_secs(3);

/// How long the open connection may stay silent after a change of the network,
/// when it is asked for a sign of life. A phone that just changed its network
/// needs a moment.
const PULSE_WITHIN: Duration = Duration::from_secs(5);

/// After a connection on a lesser address, or a change of the network: at which
/// looks home is asked whether it answers (after 3, 15 and 60 seconds). Then the
/// device is taken to be away, and it asks again only when the network changes.
const ASK_HOME_AT: [u32; 3] = [1, 5, 20];

/// The most addresses that are kept of what a server tells.
const MOST_ADDRESSES: usize = 12;

/// How long the desktop searches the home network when no address answers, and
/// how long it then waits before it searches again.
#[cfg(desktop)]
const SEARCH_FOR: Duration = Duration::from_secs(3);
#[cfg(desktop)]
const SEARCH_AGAIN_AFTER: Duration = Duration::from_secs(60);

/// The connection that was made last.
#[derive(Clone)]
struct Reached {
    /// Which connection of this run it is.
    number: u64,
    address: ServerAddress,
    /// The address of the set-up, which stands for the server.
    joined: String,
    /// The server's end of the connection.
    server: Option<SocketAddr>,
    pulse: Pulse,
}

pub struct HomeFinder {
    network: Arc<PinnedNetwork>,
    store: Arc<DeviceStore>,
    reached: Mutex<Option<Reached>>,
    /// How many connections were made.
    connections: AtomicU64,
    /// The IP addresses of the server that were tried last.
    tried: Mutex<Vec<SocketAddr>>,
    /// A conversation is open, or something rings: the connection stays.
    busy: AtomicBool,
    #[cfg(desktop)]
    searched_at: Mutex<Option<std::time::Instant>>,
}

/// The address the relay's `wss` URL stands for, in its normal form.
fn joined_address(url: &str) -> String {
    let address = url.strip_prefix("wss://").unwrap_or(url);
    normal_address(address.split('/').next().unwrap_or(address))
}

/// The kind of an address the server did not tell.
fn kind_of(address: &str) -> ServerAddressKind {
    if let Ok(socket) = address.parse::<SocketAddr>() {
        return ServerAddressKind::of_ip(socket.ip());
    }
    let host = address.rsplit_once(':').map_or(address, |(host, _)| host);
    if host.to_ascii_lowercase().ends_with(".local") {
        ServerAddressKind::HomeName
    } else {
        ServerAddressKind::Home
    }
}

/// The addresses to try: the kept ones, and the one of the set-up when it is not
/// among them, as the last of its kind.
fn to_try(mut kept: Vec<ServerAddress>, joined: &str) -> Vec<ServerAddress> {
    if !kept.iter().any(|address| address.address == joined) {
        kept.push(ServerAddress {
            kind: kind_of(joined),
            address: joined.to_owned(),
        });
        kept.sort_by_key(|address| address.kind);
    }
    kept
}

/// Whether the device goes to one of the same servers another way than before.
/// Servers that are in only one of the two say nothing.
fn ways_changed(
    before: &BTreeMap<SocketAddr, Option<IpAddr>>,
    now: &BTreeMap<SocketAddr, Option<IpAddr>>,
) -> bool {
    now.iter()
        .any(|(server, own)| before.get(server).is_some_and(|earlier| earlier != own))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}

#[async_trait::async_trait]
impl Network for HomeFinder {
    async fn connect(&self, url: &str) -> Result<Box<dyn Connection>, PortError> {
        let joined = joined_address(url);
        let addresses = self.addresses(&joined);
        *lock(&self.tried) = addresses
            .iter()
            .filter_map(|address| address.address.parse().ok())
            .collect();
        let urls: Vec<String> = addresses
            .iter()
            .map(|address| connection_url(&address.address))
            .collect();
        match self.network.connect_first(&urls, HEAD_START).await {
            Ok(arrived) => {
                let address = addresses[arrived.index].clone();
                Ok(self.arrived(arrived, address, joined))
            }
            Err(error) => self.connect_to_found(joined).await.ok_or(error),
        }
    }
}

impl HomeFinder {
    pub fn new(network: Arc<PinnedNetwork>, store: Arc<DeviceStore>) -> Self {
        Self {
            network,
            store,
            reached: Mutex::new(None),
            connections: AtomicU64::new(0),
            tried: Mutex::new(Vec::new()),
            busy: AtomicBool::new(false),
            #[cfg(desktop)]
            searched_at: Mutex::new(None),
        }
    }

    /// The addresses of the server with the pinned key. With no pin yet only the
    /// one of the set-up is known.
    fn addresses(&self, joined: &str) -> Vec<ServerAddress> {
        let kept = self.network.pinned().map(|pin| self.kept_addresses(&pin));
        to_try(kept.unwrap_or_default(), joined)
    }

    fn arrived(
        &self,
        arrived: Arrived,
        address: ServerAddress,
        joined: String,
    ) -> Box<dyn Connection> {
        *lock(&self.reached) = Some(Reached {
            number: self.connections.fetch_add(1, Ordering::SeqCst) + 1,
            address,
            joined,
            server: arrived.server,
            pulse: arrived.pulse,
        });
        arrived.connection
    }

    /// A Heem server welcomed the device on the connection made last: its
    /// address is one that works.
    pub fn welcomed(&self) {
        let Some(pin) = self.network.pinned() else {
            return;
        };
        let Some(address) = lock(&self.reached).as_ref().map(|now| now.address.clone()) else {
            return;
        };
        let kept = self
            .store
            .keep_address_connected(&pin.to_ascii_lowercase(), &address, now_ms());
        if let Err(error) = kept {
            eprintln!("heem: could not keep the server's address: {error}");
        }
    }

    /// No address answers: the home network may have given the server another
    /// one. The desktop then searches for the server's key.
    #[cfg(desktop)]
    async fn connect_to_found(&self, joined: String) -> Option<Box<dyn Connection>> {
        let pin = self.network.pinned()?;
        {
            let mut searched_at = lock(&self.searched_at);
            if searched_at.is_some_and(|at| at.elapsed() < SEARCH_AGAIN_AFTER) {
                return None;
            }
            *searched_at = Some(std::time::Instant::now());
        }
        let found = crate::discovery::desktop::find_by_key(&pin, SEARCH_FOR).await?;
        let address = ServerAddress {
            kind: kind_of(&found),
            address: found,
        };
        let url = connection_url(&address.address);
        let arrived = self.network.connect_first(&[url], HEAD_START).await.ok()?;
        Some(self.arrived(arrived, address, joined))
    }

    /// A phone has the server's `.local` name for that.
    #[cfg(not(desktop))]
    async fn connect_to_found(&self, _joined: String) -> Option<Box<dyn Connection>> {
        None
    }

    /// The `host:port` the device reached the server at last, for what it
    /// fetches next to the connection, and the number of that connection.
    pub fn reached_connection(&self) -> Option<(String, u64)> {
        lock(&self.reached)
            .as_ref()
            .map(|reached| (reached.address.address.clone(), reached.number))
    }

    /// Every address that is kept for the server with this key.
    pub fn known_at(&self, server_key: &str) -> Vec<String> {
        self.kept_addresses(server_key)
            .into_iter()
            .map(|address| address.address)
            .collect()
    }

    fn kept_addresses(&self, server_key: &str) -> Vec<ServerAddress> {
        self.store
            .server_addresses(&server_key.to_ascii_lowercase())
            .unwrap_or_else(|error| {
                eprintln!("heem: could not read the server's addresses: {error}");
                Vec::new()
            })
    }

    /// The server's messages that matter here: its addresses, and whether a
    /// conversation is open.
    pub fn on_server_text(&self, text: &str) {
        let is = |kind: &str| text.contains(kind);
        if !is(ServerAddresses::TYPE) && !is(VoiceState::TYPE) {
            return;
        }
        let Ok(envelope) = Envelope::from_json(text) else {
            return;
        };
        if let Some(Ok(told)) = envelope.decode::<ServerAddresses>() {
            self.keep_told(&told);
        } else if let Some(Ok(voice)) = envelope.decode::<VoiceState>() {
            self.busy
                .store(voice.state != DeviceState::Idle, Ordering::SeqCst);
        }
    }

    fn keep_told(&self, told: &ServerAddresses) {
        let Some(pin) = self.network.pinned() else {
            return;
        };
        let Some(joined) = lock(&self.reached).as_ref().map(|now| now.joined.clone()) else {
            return;
        };
        let told = &told.addresses[..told.addresses.len().min(MOST_ADDRESSES)];
        let kept = self
            .store
            .keep_told_addresses(&pin.to_ascii_lowercase(), &joined, told);
        if let Err(error) = kept {
            eprintln!("heem: could not keep the server's addresses: {error}");
        }
    }

    pub fn on_session_event(&self, event: &SessionEvent) {
        if matches!(event, SessionEvent::Ended(_)) {
            self.busy.store(false, Ordering::SeqCst);
        }
    }

    /// The device's own address towards each address of the server.
    fn ways(&self) -> BTreeMap<SocketAddr, Option<IpAddr>> {
        let mut servers = lock(&self.tried).clone();
        servers.extend(lock(&self.reached).as_ref().and_then(|now| now.server));
        servers
            .into_iter()
            .map(|server| (server, own_address_towards(server)))
            .collect()
    }

    /// Follow the network for as long as the relay lives: connect again at once
    /// when it changed, and come home when home answers.
    pub async fn follow(self: Arc<Self>, relay: Weak<RelayCore>) {
        let mut ways = self.ways();
        let mut connection = 0;
        let mut looks = 0;
        // The device went home and landed on the lesser address again: it stays
        // there until the network changes, and does not go to and fro.
        let mut went_home = false;
        loop {
            tokio::time::sleep(LOOK_EVERY).await;
            let Some(relay) = relay.upgrade() else {
                return;
            };
            let now = self.ways();
            let changed = ways_changed(&ways, &now);
            ways = now;
            let newest = self.connections.load(Ordering::SeqCst);
            if changed || newest != connection {
                connection = newest;
                looks = 0;
            }
            if changed {
                went_home = false;
            }
            match relay.standing() {
                Standing::NoSignIn => {}
                Standing::Trying => {
                    if changed {
                        relay.start_afresh();
                    }
                }
                Standing::SignedIn { .. } => {
                    // Everything below is about this connection. When another
                    // one took its place meanwhile, that one stays.
                    let Some(session) = relay.session_sender() else {
                        continue;
                    };
                    if changed && !self.still_connected().await {
                        connect_again(&relay, &session).await;
                        continue;
                    }
                    if went_home || !self.is_quiet(&relay) {
                        continue;
                    }
                    looks += 1;
                    if !ASK_HOME_AT.contains(&looks) || !self.better_answers().await {
                        continue;
                    }
                    // Asking took time: a call or a ring may have begun.
                    if !self.is_quiet(&relay) {
                        looks -= 1;
                        continue;
                    }
                    if session.is_open() {
                        went_home = true;
                        connect_again(&relay, &session).await;
                    }
                }
            }
        }
    }

    /// Whether the connection may be changed for a better one: no call, no
    /// conversation, and nothing rings on this device.
    fn is_quiet(&self, relay: &RelayCore) -> bool {
        relay.standing() == Standing::SignedIn { in_call: false }
            && !self.busy.load(Ordering::SeqCst)
            && !crate::timers::anything_rings(&self.store)
    }

    /// Whether the open connection still works after a change of the network.
    /// Only the connection itself can tell: a new IPv6 address, a cable or a VPN
    /// changes the way of the next connection, and this one may go on.
    async fn still_connected(&self) -> bool {
        let pulse = lock(&self.reached).as_ref().map(|now| now.pulse.clone());
        match pulse {
            Some(pulse) => pulse.beats(PULSE_WITHIN).await,
            None => true,
        }
    }

    /// Whether the server answers at an address that is better than the one in
    /// use: one of the home network, for a device on Tailscale.
    async fn better_answers(&self) -> bool {
        let Some(reached) = lock(&self.reached).clone() else {
            return false;
        };
        // The home name leads to a home address: they are equally good.
        if reached.address.kind != ServerAddressKind::Tailscale {
            return false;
        }
        let asked = self
            .addresses(&reached.joined)
            .into_iter()
            .filter(|address| address.kind != ServerAddressKind::Tailscale)
            .map(|address| async move {
                let url = connection_url(&address.address);
                self.network.answers(&url, ANSWER_WITHIN).await
            });
        futures::future::join_all(asked).await.contains(&true)
    }
}

/// End this connection and make a new one at once, without the relay's pause.
/// Nothing is ended when another connection took its place already.
async fn connect_again(relay: &RelayCore, session: &SessionSender) {
    session.end_session().await;
    for _ in 0..40 {
        let replaced = relay
            .session_sender()
            .is_some_and(|open| open.session() != session.session());
        if replaced || relay.retry_now() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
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

    #[test]
    fn the_address_of_the_set_up_always_has_its_port() {
        for (url, joined) in [
            ("wss://192.168.1.20/connection", "192.168.1.20:443"),
            ("wss://home.local:8443/connection", "home.local:8443"),
            ("wss://[fd00::1]/connection", "[fd00::1]:443"),
            ("wss://[fe80::1%2]:8443/connection", "[fe80::1%2]:8443"),
        ] {
            assert_eq!(joined_address(url), joined);
        }
    }

    #[test]
    fn a_device_paired_before_has_only_the_address_of_its_set_up() {
        let tried = to_try(Vec::new(), "100.64.0.9:443");
        assert_eq!(
            tried,
            [address(ServerAddressKind::Tailscale, "100.64.0.9:443")]
        );
    }

    #[test]
    fn the_address_of_the_set_up_comes_last_of_its_kind() {
        let kept = vec![
            address(ServerAddressKind::Home, "192.168.1.30:443"),
            address(ServerAddressKind::HomeName, "home.local:443"),
            address(ServerAddressKind::Tailscale, "100.64.0.9:443"),
        ];
        let tried: Vec<_> = to_try(kept, "192.168.1.20:443")
            .into_iter()
            .map(|address| address.address)
            .collect();
        assert_eq!(
            tried,
            [
                "192.168.1.30:443",
                "192.168.1.20:443",
                "home.local:443",
                "100.64.0.9:443"
            ]
        );
    }

    /// A port that passes everything on to the server, until it is dropped: the
    /// address of the set-up, which stops working.
    fn passing_on(
        listener: tokio::net::TcpListener,
        server: SocketAddr,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut passed = tokio::task::JoinSet::new();
            while let Ok((mut device, _)) = listener.accept().await {
                passed.spawn(async move {
                    if let Ok(mut there) = tokio::net::TcpStream::connect(server).await {
                        let _ = tokio::io::copy_bidirectional(&mut device, &mut there).await;
                    }
                });
            }
        })
    }

    // The real server in this process, and the app's own core. The machine needs
    // a network interface besides its loopback one.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_device_stays_signed_in_when_the_address_of_its_set_up_stops_working() {
        use crate::discovery::joined::{SmtpSink, Ui};
        use heem_protocol::session::Welcome;

        let data = tempfile::tempdir().unwrap();
        let mut config = heem_server::ServerConfig::new(data.path());
        config.https_port = 0;
        config.http_port = 0;
        config.announce_on_mdns = false;
        let server = heem_server::start(config).await.expect("the server starts");
        let port = server.https_addr.port();
        let sink = SmtpSink::start().await;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let set_up_at = listener.local_addr().unwrap().to_string();
        let set_up_way = passing_on(listener, SocketAddr::from(([127, 0, 0, 1], port)));

        let app = tempfile::tempdir().unwrap();
        let ((core, store, _copy), finder) =
            crate::relay_core_with_finder(app.path(), crate::VoiceTaps::default()).unwrap();
        let mut ui = Ui::over(Arc::new(core));
        let key = server.server_key_fingerprint.clone();
        ui.connect(&set_up_at, Some(&key)).await;
        let granted = ui.become_first_admin(&sink).await;
        let reached_at = || finder.reached_connection().map(|(address, _)| address);
        assert_eq!(reached_at().as_ref(), Some(&set_up_at));

        // The server tells its addresses right after the grant.
        let told = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let addresses = store.server_addresses(&key).unwrap();
                if addresses.len() > 1 {
                    return addresses;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the server tells its addresses");
        assert!(told.iter().any(|address| address.address == set_up_at));

        // That way is gone: the device comes back over another one, signed in.
        set_up_way.abort();
        let (welcome, _) = ui.expect::<Welcome>().await;
        assert_eq!(welcome.device, Some(granted.device));
        assert_ne!(reached_at(), Some(set_up_at));
        server.shutdown().await;
    }

    #[test]
    fn only_another_way_to_the_same_server_is_a_change() {
        let home: SocketAddr = "192.168.1.20:443".parse().unwrap();
        let away: SocketAddr = "100.64.0.9:443".parse().unwrap();
        let wifi = Some("192.168.1.55".parse().unwrap());
        let mobile = Some("10.20.30.40".parse().unwrap());
        let at_home = BTreeMap::from([(home, wifi)]);
        assert!(!ways_changed(&at_home, &at_home));
        // The server told another address: the network is the same.
        assert!(!ways_changed(
            &at_home,
            &BTreeMap::from([(home, wifi), (away, None)])
        ));
        assert!(ways_changed(&at_home, &BTreeMap::from([(home, mobile)])));
        assert!(ways_changed(&at_home, &BTreeMap::from([(home, None)])));
    }
}
