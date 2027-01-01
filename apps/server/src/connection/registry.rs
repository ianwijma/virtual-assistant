//! The live connections, so that other parts can reach them.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use std::sync::Arc;

use heem_protocol::conversations::ConversationEntered;
use heem_protocol::devices::OpenWithoutSignIn;
use heem_protocol::ids::DeviceId;
use heem_protocol::permission::PermissionDenied;
use heem_protocol::signin::RefusedReason;
use heem_protocol::{Envelope, MessageId};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::watch;

use super::device_control::DeviceCommandWaiters;
use crate::conversation::ReplySink;
use crate::feedback::DeviceDescriptions;
use crate::notifications::SpokenNotice;
use crate::voice::VoiceSink;

/// What the rest of the server asks a connection to do.
#[derive(Debug)]
pub enum Command {
    /// An admin approved the request this connection waits with: tell the device, which goes
    /// on with its name and its room.
    Approved {
        /// The request that was approved.
        request: DeviceId,
    },
    /// The waiting device was not approved (or its invite ran out): tell it, as the
    /// answer to its `signin.ask_to_join`, and end the connection.
    Refuse {
        /// The request the refusal is for.
        request: DeviceId,
        /// Why.
        reason: RefusedReason,
        /// The id of the message the refusal answers.
        re: MessageId,
    },
    /// Send this envelope to the device. The connection numbers it.
    Send(Envelope),
    /// Send these bytes to the device as a binary message (a frame of speech).
    VoiceBinary(Vec<u8>),
    /// Speak this notification over the voice loop. Dropped, it counts as not spoken.
    SpeakNotification(SpokenNotice),
    /// New events were stored: send the ones this device has not got.
    Wake,
    /// The people of the household changed: send them again.
    PeopleChanged,
    /// End the connection.
    Close,
}

/// The id of one connection, for as long as it lasts.
pub type ConnectionId = u64;

struct Entry {
    device: Option<DeviceId>,
    /// The `Host` the connection was opened to, such as `heem.local` or `192.168.1.5:8443`.
    host: Option<String>,
    /// Whether this connection announced an idle screen.
    idle_screen: bool,
    /// Whether this connection is the admin panel in a browser.
    admin_panel: bool,
    /// Whether this connection last said that it can sound a ring now.
    can_ring_now: bool,
    /// The time zone the device said it is in.
    time_zone: Option<String>,
    /// What said hello without a sign-in, and when.
    open_without_sign_in: Option<OpenWithoutSignIn>,
    commands: UnboundedSender<Command>,
}

/// Which device a connection is or waits to be, kept until the connection has ended, also
/// when nothing is sent to it any more.
struct Claim {
    device: Option<DeviceId>,
    /// Turns true when a newer connection of the same web app takes this one's place, or
    /// when the sign-in of its device ended. The connection's task holds a receiver until
    /// it has ended.
    replaced: watch::Sender<bool>,
}

/// Whether no newer connection took this one's place.
fn holds_its_place(claims: &HashMap<ConnectionId, Claim>, connection: ConnectionId) -> bool {
    claims
        .get(&connection)
        .is_some_and(|claim| !*claim.replaced.borrow())
}

/// The live connections, by connection and by device.
#[derive(Default)]
pub struct Registry {
    next: AtomicU64,
    entries: Mutex<HashMap<ConnectionId, Entry>>,
    claims: Mutex<HashMap<ConnectionId, Claim>>,
    /// The device commands that wait for the device's outcome.
    pub device_commands: DeviceCommandWaiters,
    /// The devices that are asked what goes with a report.
    pub report_devices: DeviceDescriptions,
}

impl Registry {
    /// No connections.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a connection that is not a registered device yet.
    pub fn register(&self, commands: UnboundedSender<Command>) -> ConnectionId {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.entries.lock().unwrap().insert(
            id,
            Entry {
                device: None,
                host: None,
                idle_screen: false,
                admin_panel: false,
                can_ring_now: false,
                time_zone: None,
                open_without_sign_in: None,
                commands,
            },
        );
        self.claims.lock().unwrap().insert(
            id,
            Claim {
                device: None,
                replaced: watch::Sender::new(false),
            },
        );
        id
    }

    /// What tells a connection that it was replaced. Its task keeps this until it has
    /// ended: that is what [`Self::take_place_of`]'s caller waits for.
    pub fn replaced_signal(&self, connection: ConnectionId) -> watch::Receiver<bool> {
        match self.claims.lock().unwrap().get(&connection) {
            Some(claim) => claim.replaced.subscribe(),
            None => watch::channel(true).1,
        }
    }

    /// Say which device a connection is or waits to be now. A replaced connection keeps
    /// what it had, so it is found until it has ended.
    pub fn set_claim(&self, connection: ConnectionId, device: Option<&DeviceId>) {
        if let Some(claim) = self.claims.lock().unwrap().get_mut(&connection)
            && !*claim.replaced.borrow()
            && claim.device.as_ref() != device
        {
            claim.device = device.cloned();
        }
    }

    /// A web app works on one connection (decision 2580): this connection claims the
    /// device that `device` finds, and every other one that claims it is told to end.
    /// Await `closed()` on each before this one becomes the device; none when `device`
    /// finds none. `None`: a newer connection took this one's place already.
    ///
    /// `device` runs as in [`Self::unless_replaced`], so what it finds still holds when
    /// the others are told.
    pub fn take_place_of<E>(
        &self,
        connection: ConnectionId,
        device: impl FnOnce() -> Result<Option<DeviceId>, E>,
    ) -> Result<Option<Vec<watch::Sender<bool>>>, E> {
        let mut claims = self.claims.lock().unwrap();
        if !holds_its_place(&claims, connection) {
            return Ok(None);
        }
        let Some(device) = device()? else {
            return Ok(Some(Vec::new()));
        };
        if let Some(own) = claims.get_mut(&connection) {
            own.device = Some(device.clone());
        }
        let older = claims
            .iter()
            .filter(|(id, claim)| **id != connection && claim.device.as_ref() == Some(&device))
            .map(|(_, claim)| {
                claim.replaced.send_replace(true);
                claim.replaced.clone()
            })
            .collect();
        Ok(Some(older))
    }

    /// Run `change`, unless a newer connection took this one's place. None can while it
    /// runs. `change` must not call the registry.
    pub fn unless_replaced<T>(
        &self,
        connection: ConnectionId,
        change: impl FnOnce() -> T,
    ) -> Option<T> {
        let claims = self.claims.lock().unwrap();
        holds_its_place(&claims, connection).then(change)
    }

    /// A connection has ended: it claims nothing any more. The last thing about it.
    pub fn release(&self, connection: ConnectionId) {
        self.claims.lock().unwrap().remove(&connection);
    }

    /// Say which host the connection was opened to.
    pub fn set_host(&self, connection: ConnectionId, host: String) {
        if let Some(entry) = self.entries.lock().unwrap().get_mut(&connection) {
            entry.host = Some(host);
        }
    }

    /// The host a live connection of this device was opened to.
    pub fn host_of_device(&self, device: &DeviceId) -> Option<String> {
        self.entries
            .lock()
            .unwrap()
            .values()
            .filter(|entry| entry.device.as_ref() == Some(device))
            .find_map(|entry| entry.host.clone())
    }

    /// Say which time zone the device of a connection is in. Kept in memory: the device
    /// says it again on every connection.
    pub fn set_time_zone(&self, connection: ConnectionId, time_zone: Option<String>) {
        if let Some(entry) = self.entries.lock().unwrap().get_mut(&connection) {
            entry.time_zone = time_zone;
        }
    }

    /// The time zone a connected device is in, as its newest connection that knew it said.
    pub fn time_zone_of_device(&self, device: &DeviceId) -> Option<String> {
        self.entries
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, entry)| entry.device.as_ref() == Some(device) && entry.time_zone.is_some())
            .max_by_key(|(connection, _)| **connection)
            .and_then(|(_, entry)| entry.time_zone.clone())
    }

    /// Say which device a connection is.
    pub fn set_device(&self, connection: ConnectionId, device: DeviceId) {
        if let Some(entry) = self.entries.lock().unwrap().get_mut(&connection) {
            entry.device = Some(device);
        }
    }

    /// Forget a connection that ended. When it was the last connection of its
    /// device, `on_last` is called with that device while the registry is still
    /// locked, so a reconnect cannot slip in between. `on_last` must not call the
    /// registry.
    pub fn remove(&self, connection: ConnectionId, on_last: impl FnOnce(&DeviceId)) {
        let mut entries = self.entries.lock().unwrap();
        let Some(device) = entries.remove(&connection).and_then(|entry| entry.device) else {
            return;
        };
        let still_connected = entries
            .values()
            .any(|entry| entry.device.as_ref() == Some(&device));
        if !still_connected {
            on_last(&device);
        }
    }

    /// Send an envelope to every live connection of a device.
    pub fn send_to_device(&self, device: &DeviceId, envelope: Envelope) {
        for entry in self.entries.lock().unwrap().values() {
            if entry.device.as_ref() == Some(device) {
                let _ = entry.commands.send(Command::Send(envelope.clone()));
            }
        }
    }

    /// Like [`Self::send_to_device`], and say whether a live connection took it.
    pub fn send_to_connected_device(&self, device: &DeviceId, envelope: Envelope) -> bool {
        let mut taken = false;
        for entry in self.entries.lock().unwrap().values() {
            if entry.device.as_ref() == Some(device) {
                taken |= entry.commands.send(Command::Send(envelope.clone())).is_ok();
            }
        }
        taken
    }

    /// Say whether a connection is the admin panel.
    pub fn set_admin_panel(&self, connection: ConnectionId, admin_panel: bool) {
        if let Some(entry) = self.entries.lock().unwrap().get_mut(&connection) {
            entry.admin_panel = admin_panel;
        }
    }

    /// Say whether a connection can sound a ring now.
    pub fn set_can_ring_now(&self, connection: ConnectionId, can_ring_now: bool) {
        if let Some(entry) = self.entries.lock().unwrap().get_mut(&connection) {
            entry.can_ring_now = can_ring_now;
        }
    }

    /// Whether the newest live connection of a device can sound a ring now.
    pub fn can_ring_now(&self, device: &DeviceId) -> bool {
        self.entries
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, entry)| entry.device.as_ref() == Some(device))
            .max_by_key(|(connection, _)| **connection)
            .is_some_and(|(_, entry)| entry.can_ring_now)
    }

    /// Send what only a device to talk to needs (its assistants, the voice of its
    /// person) to every live connection of a device that is not the admin panel.
    pub fn send_to_voice_device(&self, device: &DeviceId, envelope: Envelope) {
        for entry in self.entries.lock().unwrap().values() {
            if entry.device.as_ref() == Some(device) && !entry.admin_panel {
                let _ = entry.commands.send(Command::Send(envelope.clone()));
            }
        }
    }

    /// The devices that have a live connection.
    pub fn connected_devices(&self) -> BTreeSet<DeviceId> {
        self.entries
            .lock()
            .unwrap()
            .values()
            .filter_map(|entry| entry.device.clone())
            .collect()
    }

    /// Say whether a connection announced an idle screen.
    pub fn set_idle_screen(&self, connection: ConnectionId, idle_screen: bool) {
        if let Some(entry) = self.entries.lock().unwrap().get_mut(&connection) {
            entry.idle_screen = idle_screen;
        }
    }

    /// The live device connections that announced an idle screen, with their device.
    pub fn idle_screen_connections(&self) -> Vec<(ConnectionId, DeviceId)> {
        self.entries
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, entry)| entry.idle_screen)
            .filter_map(|(id, entry)| entry.device.clone().map(|device| (*id, device)))
            .collect()
    }

    /// Send an envelope to one connection. It says whether the envelope was
    /// queued to that connection.
    pub fn send_to_connection(&self, connection: ConnectionId, envelope: Envelope) -> bool {
        match self.entries.lock().unwrap().get(&connection) {
            Some(entry) => entry.commands.send(Command::Send(envelope)).is_ok(),
            None => false,
        }
    }

    /// Send to the newest live connection of a device. Connection ids only
    /// grow, so the highest one is the newest. The connection is chosen and
    /// the envelope queued under one lock, so the connection cannot change in
    /// between. `build` is given the chosen connection and makes the
    /// envelope; it must not call the registry. It returns the connection
    /// when the envelope was queued, otherwise `None`.
    pub fn send_to_current_connection(
        &self,
        device: &DeviceId,
        build: impl FnOnce(ConnectionId) -> Option<Envelope>,
    ) -> Option<ConnectionId> {
        let entries = self.entries.lock().unwrap();
        let (connection, entry) = entries
            .iter()
            .filter(|(_, entry)| entry.device.as_ref() == Some(device))
            .max_by_key(|(id, _)| **id)?;
        let envelope = build(*connection)?;
        entry
            .commands
            .send(Command::Send(envelope))
            .is_ok()
            .then_some(*connection)
    }

    /// Have the newest live connection of a device speak a notification.
    pub fn speak_notification(&self, device: &DeviceId, notice: SpokenNotice) {
        let entries = self.entries.lock().unwrap();
        let newest = entries
            .iter()
            .filter(|(_, entry)| entry.device.as_ref() == Some(device))
            .max_by_key(|(id, _)| **id);
        if let Some((_, entry)) = newest {
            let _ = entry.commands.send(Command::SpeakNotification(notice));
        }
    }

    /// End every live connection of a device.
    pub fn close_device(&self, device: &DeviceId) {
        for entry in self.entries.lock().unwrap().values() {
            if entry.device.as_ref() == Some(device) {
                let _ = entry.commands.send(Command::Close);
            }
        }
    }

    /// The sign-in of a device ended: every live connection of it but `except` takes and
    /// sends nothing more from now on, also nothing that is queued, and ends. Call it right
    /// after the sign-in was ended, before anything that is kept for the device is dropped,
    /// and under the same write lock. A connection becomes a device only under that lock,
    /// so one that signs in as this device next is left alone.
    pub fn end_sign_in(&self, device: &DeviceId, except: Option<ConnectionId>) {
        let ended: Vec<ConnectionId> = self
            .entries
            .lock()
            .unwrap()
            .iter()
            .filter(|(id, entry)| Some(**id) != except && entry.device.as_ref() == Some(device))
            .map(|(id, _)| *id)
            .collect();
        let claims = self.claims.lock().unwrap();
        for claim in ended.iter().filter_map(|id| claims.get(id)) {
            claim.replaced.send_replace(true);
        }
    }

    /// This connection takes the place of a device: [`Self::end_sign_in`] for the others,
    /// which are not that device any more.
    pub fn close_others(&self, device: &DeviceId, except: ConnectionId) {
        self.end_sign_in(device, Some(except));
        for (id, entry) in self.entries.lock().unwrap().iter_mut() {
            if *id != except && entry.device.as_ref() == Some(device) {
                entry.device = None;
            }
        }
    }

    /// Note that a connection said hello without a sign-in.
    pub fn set_open_without_sign_in(&self, connection: ConnectionId, open: OpenWithoutSignIn) {
        if let Some(entry) = self.entries.lock().unwrap().get_mut(&connection) {
            entry.open_without_sign_in = Some(open);
        }
    }

    /// What is open without a sign-in now and does not ask to join, the longest open
    /// first.
    pub fn open_without_sign_in(&self) -> Vec<OpenWithoutSignIn> {
        // A connection claims the device it is, or asks to become.
        let claims_nothing: Vec<ConnectionId> = self
            .claims
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, claim)| claim.device.is_none())
            .map(|(id, _)| *id)
            .collect();
        let entries = self.entries.lock().unwrap();
        let mut open: Vec<OpenWithoutSignIn> = claims_nothing
            .iter()
            .filter_map(|id| entries.get(id)?.open_without_sign_in.clone())
            .collect();
        open.sort_by_key(|open| open.connected_at);
        open
    }

    /// Tell every connection that a person was invited, renamed, removed or restored.
    pub fn people_changed(&self) {
        for entry in self.entries.lock().unwrap().values() {
            let _ = entry.commands.send(Command::PeopleChanged);
        }
    }

    /// Tell every connection that new events were stored.
    pub fn wake_all(&self) {
        self.wake(None);
    }

    /// Tell every connection but one that new events were stored.
    pub fn wake_others(&self, except: ConnectionId) {
        self.wake(Some(except));
    }

    fn wake(&self, except: Option<ConnectionId>) {
        for (id, entry) in self.entries.lock().unwrap().iter() {
            if Some(*id) != except {
                let _ = entry.commands.send(Command::Wake);
            }
        }
    }
}

/// A [`ReplySink`] that writes to one connection.
pub struct ConnectionSink {
    commands: UnboundedSender<Command>,
    registry: Arc<Registry>,
    /// The device's message with the words that this sink's turn is about.
    words: Option<MessageId>,
}

impl ConnectionSink {
    /// A sink for the connection that takes these commands.
    pub fn new(commands: UnboundedSender<Command>, registry: Arc<Registry>) -> Self {
        Self {
            commands,
            registry,
            words: None,
        }
    }

    /// The turn is about the words in this message: where they went, or that they are
    /// not taken, is told as the answer to it, so the device knows which of its words
    /// it is about.
    pub fn about_words(mut self, words: Option<MessageId>) -> Self {
        self.words = words;
        self
    }
}

/// A [`VoiceSink`] that writes to one connection.
pub struct ConnectionVoiceSink {
    commands: UnboundedSender<Command>,
}

impl ConnectionVoiceSink {
    /// A sink for the connection that takes these commands.
    pub fn new(commands: UnboundedSender<Command>) -> Self {
        Self { commands }
    }
}

impl VoiceSink for ConnectionVoiceSink {
    fn send_binary(&self, bytes: Vec<u8>) {
        let _ = self.commands.send(Command::VoiceBinary(bytes));
    }

    fn send(&self, envelope: Envelope) {
        let _ = self.commands.send(Command::Send(envelope));
    }
}

impl ReplySink for ConnectionSink {
    fn send(&self, mut envelope: Envelope) {
        if envelope.is::<ConversationEntered>() || envelope.is::<PermissionDenied>() {
            envelope.re = envelope.re.or(self.words);
        }
        let _ = self.commands.send(Command::Send(envelope));
    }

    fn events_changed(&self) {
        self.registry.wake_all();
    }
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc::unbounded_channel;

    use super::*;

    #[test]
    fn a_device_can_ring_when_its_newest_live_connection_says_so() {
        let registry = Registry::new();
        let device = DeviceId("browser".into());
        let connect = |can_ring_now| {
            let connection = registry.register(unbounded_channel().0);
            registry.set_device(connection, device.clone());
            registry.set_can_ring_now(connection, can_ring_now);
            connection
        };
        assert!(!registry.can_ring_now(&device));
        let older = connect(true);
        assert!(registry.can_ring_now(&device));
        let newer = connect(false);
        assert!(!registry.can_ring_now(&device));
        registry.set_can_ring_now(newer, true);
        assert!(registry.can_ring_now(&device));
        registry.remove(newer, |_| {});
        registry.remove(older, |_| {});
        assert!(!registry.can_ring_now(&device));
    }

    #[test]
    fn a_sign_in_that_ended_ends_its_own_connections_and_not_the_next_one() {
        let registry = Registry::new();
        let device = DeviceId("phone".into());
        let connect = || {
            let connection = registry.register(unbounded_channel().0);
            registry.set_device(connection, device.clone());
            (connection, registry.replaced_signal(connection))
        };
        let (_, old) = connect();
        let (asking, asks) = connect();
        registry.end_sign_in(&device, Some(asking));
        // At once, whatever is still queued to it. The one that asked still answers.
        assert!(*old.borrow());
        assert!(!*asks.borrow());
        let (_, next) = connect();
        assert!(!*next.borrow());
    }

    #[test]
    fn a_connection_is_found_until_it_has_ended_not_only_while_it_is_routed_to() {
        let registry = Registry::new();
        let device = DeviceId("browser".into());
        let older = registry.register(unbounded_channel().0);
        registry.set_claim(older, Some(&device));
        // Nothing is sent to it any more, and it has not ended yet.
        registry.remove(older, |_| {});
        let older_ones = |connection| {
            let found = || Ok::<_, ()>(Some(device.clone()));
            let older = registry.take_place_of(connection, found).unwrap();
            older.map(|older| older.len())
        };
        let newer = registry.register(unbounded_channel().0);
        assert_eq!(older_ones(newer), Some(1));
        // Told to end, it keeps its claim whatever it is by then.
        registry.set_claim(older, None);
        let third = registry.register(unbounded_channel().0);
        assert_eq!(older_ones(third), Some(2));
        // The one that was replaced meanwhile takes nobody's place, and changes nothing.
        assert_eq!(older_ones(newer), None);
        assert_eq!(registry.unless_replaced(newer, || ()), None);
        assert_eq!(registry.unless_replaced(third, || ()), Some(()));
        registry.release(older);
        registry.release(newer);
        let last = registry.register(unbounded_channel().0);
        assert_eq!(older_ones(last), Some(1));
    }
}
