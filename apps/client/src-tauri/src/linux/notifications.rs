//! The desktop as the notification service of the machine: this app owns
//! `org.freedesktop.Notifications` on the session bus, so every application
//! that sends a notification with `notify-send` or libnotify reaches it.
//! Each one is forwarded to the server, and a request from the server to open
//! or reply on the source comes back as a D-Bus signal to that application.
//! See `docs/design/technical/clients/desktop.md` and
//! `docs/design/technical/server/notifications-and-routing.md`.
//!
//! The service does not draw anything. Showing the notification is the job of
//! the app's own windows or of another desktop service (see the open
//! questions in the design).

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use heem_bridge::relay::{SessionEvent, SessionId, SessionSender};
use heem_protocol::notifications::{
    DeliveryId, NotificationForwarded, NotificationReplyNotDelivered, NotificationSourceClosed,
    NotificationSourceStarted, NotificationsReceived, SourceActionRequested, SourceRequest,
};
use heem_protocol::{Envelope, Message};
use zbus::connection::Builder;
use zbus::fdo::{DBusProxy, RequestNameFlags, RequestNameReply};
use zbus::{Connection, Variant, interface};

use crate::storage::DeviceStore;

/// The well known name of the notification service of the desktop.
const SERVICE_NAME: &str = "org.freedesktop.Notifications";
/// The object that serves it.
const SERVICE_PATH: &str = "/org/freedesktop/Notifications";

/// The action key an application offers for "the person clicked the
/// notification itself".
const DEFAULT_ACTION: &str = "default";
/// The action key of the KDE inline reply.
const INLINE_REPLY_ACTION: &str = "inline-reply";

/// Most notifications kept while the device is not signed in, and most whose
/// offered actions are remembered. The oldest go first.
const MOST_REMEMBERED: usize = 256;

/// What the service remembers. All of it is in memory only: D-Bus
/// notification ids belong to the running service and die with it, so
/// nothing here is worth keeping across a restart. Which requests were carried
/// out is: that is kept as a receipt in the device store.
struct State {
    /// The requests of the server that are being carried out.
    running_requests: Vec<DeliveryId>,
    /// The last ones this run carried out, for when the store could not keep them.
    carried_out: VecDeque<DeliveryId>,
    /// The id given to the next notification that does not replace one.
    next_id: u32,
    /// The notifications shown, by notification id.
    shown: BTreeMap<u32, Shown>,
    /// What the server is to hear, in order, each with its place. A message
    /// leaves the queue only when it is sent.
    queue: VecDeque<(u64, ToServer)>,
    /// The place given to the next message.
    next_place: u64,
    /// The place of the message that is being sent now.
    sending: Option<u64>,
    /// Whether the server has signed this device in on the live connection.
    signed_in: bool,
}

/// What the service tells the server.
#[derive(Clone, Debug, PartialEq)]
pub enum ToServer {
    /// This run of the service began: it knows no key of an earlier one.
    Started(NotificationSourceStarted),
    /// An application showed a notification.
    Forwarded(NotificationForwarded),
    /// An application has a forwarded notification no more.
    Closed(NotificationSourceClosed),
    /// A reply did not reach the application.
    ReplyNotDelivered(NotificationReplyNotDelivered),
    /// A request of the server is done with, whether it worked or not.
    Received(NotificationsReceived),
}

impl ToServer {
    /// Send it on a connection. False when it did not go out.
    async fn send_on(&self, sender: &SessionSender) -> bool {
        match self {
            ToServer::Started(message) => sender.send_message(message).await,
            ToServer::Forwarded(message) => sender.send_message(message).await,
            ToServer::Closed(message) => sender.send_message(message).await,
            ToServer::ReplyNotDelivered(message) => sender.send_message(message).await,
            ToServer::Received(message) => sender.send_message(message).await,
        }
    }
}

/// One notification an application sent.
struct Shown {
    /// The unique bus name of the application that sent it. Only that peer
    /// may replace or close it, and only it hears the signals about it.
    sender: String,
    /// The action keys it offered.
    offered_actions: Vec<String>,
    /// How often the application put another one in its place under the same id. It is
    /// part of the key, so a reply to the message before never reaches the one after.
    times_replaced: u32,
}

struct Inner {
    /// Tells this service instance apart from another one (an earlier run, or
    /// another device): it prefixes every key sent to the server, so a request
    /// for a key of another instance is not taken for one of ours.
    instance_id: String,
    state: Mutex<State>,
    /// Told each time there may be something to send. The wiring then empties
    /// the queue with [`NotificationService::next_to_send`].
    wake: UnboundedSender<()>,
    /// The bus connection, once there is one. Signals go out on it.
    connection: Mutex<Option<Connection>>,
    /// Whether this app owns the name now.
    owns_name: AtomicBool,
}

/// The notification service. Cheap to clone.
#[derive(Clone)]
pub struct NotificationService {
    inner: Arc<Inner>,
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

impl NotificationService {
    /// A service that says on `wake` when it may have something for the server.
    /// It starts signed out: all of it waits until [`Self::set_signed_in`].
    /// The first thing the server hears is that this run began.
    pub fn new(wake: UnboundedSender<()>) -> Self {
        let instance_id = uuid::Uuid::new_v4().simple().to_string();
        let started = NotificationSourceStarted {
            key_prefix: format!("{instance_id}:"),
        };
        Self {
            inner: Arc::new(Inner {
                instance_id,
                state: Mutex::new(State {
                    running_requests: Vec::new(),
                    carried_out: VecDeque::new(),
                    next_id: 1,
                    shown: BTreeMap::new(),
                    queue: VecDeque::from([(0, ToServer::Started(started))]),
                    next_place: 1,
                    sending: None,
                    signed_in: false,
                }),
                wake,
                connection: Mutex::new(None),
                owns_name: AtomicBool::new(false),
            }),
        }
    }

    /// Say whether the device is signed in on the server. Signing in sends
    /// what waited, in order.
    pub fn set_signed_in(&self, signed_in: bool) {
        lock(&self.inner.state).signed_in = signed_in;
        if signed_in {
            let _ = self.inner.wake.unbounded_send(());
        }
    }

    /// Tell the server something: now, or when the device signs in. Called with the
    /// state locked, so the order is kept.
    fn tell(&self, state: &mut State, message: ToServer) {
        let place = state.next_place;
        state.next_place += 1;
        state.queue.push_back((place, message));
        if state.queue.len() > MOST_REMEMBERED {
            // A notification goes before the news about the others.
            let oldest = state
                .queue
                .iter()
                .position(|(_, waiting)| matches!(waiting, ToServer::Forwarded(_)))
                .unwrap_or(0);
            state.queue.remove(oldest);
        }
        let _ = self.inner.wake.unbounded_send(());
    }

    /// The message to send now, with its place. None while the device is not signed in.
    /// It stays the next one until [`Self::was_sent`] says that it went out.
    fn next_to_send(&self) -> Option<(u64, ToServer)> {
        let mut state = lock(&self.inner.state);
        if !state.signed_in {
            return None;
        }
        let next = state.queue.front().cloned();
        state.sending = next.as_ref().map(|(place, _)| *place);
        next
    }

    /// Whether the message of [`Self::next_to_send`] went out.
    fn was_sent(&self, place: u64, sent: bool) {
        let mut state = lock(&self.inner.state);
        state.sending = None;
        if sent {
            state.queue.retain(|(waiting, _)| *waiting != place);
        }
    }

    /// The key the server knows a shown notification by.
    fn source_key(&self, id: u32, times_replaced: u32) -> String {
        format!("{}:{id}:{times_replaced}", self.inner.instance_id)
    }

    /// Tell the server that the application has this notification no more. When the
    /// notification itself still waits to be sent, one that was replaced is dropped, and
    /// another goes out without the offer of a reply: there is nothing else to tell.
    fn tell_closed(&self, state: &mut State, id: u32, shown: &Shown, was_replaced: bool) {
        let source_key = self.source_key(id, shown.times_replaced);
        let sending = state.sending;
        let waiting = state.queue.iter().position(|(place, message)| {
            Some(*place) != sending
                && matches!(message, ToServer::Forwarded(one) if one.source_key == source_key)
        });
        if let Some(at) = waiting {
            if was_replaced {
                state.queue.remove(at);
            } else if let Some((_, ToServer::Forwarded(one))) = state.queue.get_mut(at) {
                one.can_reply = false;
            }
            return;
        }
        let closed = NotificationSourceClosed {
            source_key,
            was_replaced,
        };
        self.tell(state, ToServer::Closed(closed));
    }

    /// Whether this app owns the notification name on the bus now.
    pub fn owns_name(&self) -> bool {
        self.inner.owns_name.load(Ordering::SeqCst)
    }

    /// Take in one notification the application `sender` sent. Returns its
    /// id. A `replaces_id` that belongs to another application is not
    /// honoured: the notification gets an id of its own.
    fn take_notification(
        &self,
        sender: &str,
        replaces_id: u32,
        application: String,
        title: String,
        body: String,
        actions: &[String],
    ) -> u32 {
        let mut state = lock(&self.inner.state);
        let replaces = state
            .shown
            .get(&replaces_id)
            .is_some_and(|shown| shown.sender == sender);
        let replaced = replaces.then(|| state.shown.remove(&replaces_id)).flatten();
        let (id, times_replaced) = match replaced {
            Some(before) => {
                self.tell_closed(&mut state, replaces_id, &before, true);
                (replaces_id, before.times_replaced.wrapping_add(1))
            }
            None => {
                let id = state.next_id;
                state.next_id = state.next_id.wrapping_add(1).max(1);
                (id, 0)
            }
        };
        // The actions come as key, label, key, label.
        let offered_actions: Vec<String> = actions.iter().step_by(2).cloned().collect();
        let can_reply = offered_actions.iter().any(|key| key == INLINE_REPLY_ACTION);
        state.shown.insert(
            id,
            Shown {
                sender: sender.to_owned(),
                offered_actions,
                times_replaced,
            },
        );
        while state.shown.len() > MOST_REMEMBERED {
            if let Some((oldest, forgotten)) = state.shown.pop_first() {
                self.tell_closed(&mut state, oldest, &forgotten, false);
            }
        }
        let message = NotificationForwarded {
            application,
            source_key: self.source_key(id, times_replaced),
            title,
            body,
            needs_answer: false,
            can_reply,
        };
        self.tell(&mut state, ToServer::Forwarded(message));
        id
    }

    /// Take the notification a request is for out of what is shown, with the
    /// connection to answer on. It is removed in the same lock that checks it, so two
    /// requests for it cannot both act. The error says why there is none.
    fn claim(&self, request: &SourceActionRequested) -> Result<(Connection, u32, Shown), String> {
        let connection = lock(&self.inner.connection).clone();
        let mut state = lock(&self.inner.state);
        let id = request
            .source_key
            .strip_prefix(&format!("{}:", self.inner.instance_id))
            .and_then(|rest| rest.split_once(':'))
            .and_then(|(id, _)| id.parse::<u32>().ok())
            .ok_or("the server asked for a notification with a key I did not give")?;
        let wanted = match request.request {
            SourceRequest::Open => DEFAULT_ACTION,
            SourceRequest::Reply { .. } => INLINE_REPLY_ACTION,
        };
        let shown = state
            .shown
            .get(&id)
            .filter(|shown| self.source_key(id, shown.times_replaced) == request.source_key)
            .ok_or_else(|| {
                format!("the server asked for notification {id}, which is gone or replaced")
            })?;
        if !shown.offered_actions.iter().any(|key| key == wanted) {
            return Err(format!(
                "the application of notification {id} did not offer the action the server asked for"
            ));
        }
        let connection = connection.ok_or("no notification service on the bus to answer on")?;
        let shown = state.shown.remove(&id).ok_or("it is gone")?;
        Ok((connection, id, shown))
    }

    /// A request could not be carried out. For a reply the server must know: the person
    /// thinks it was sent.
    fn not_carried_out(&self, request: &SourceActionRequested, why: &str) {
        eprintln!("heem: {why}");
        if let Some(failed) = reply_not_delivered(request) {
            self.tell(
                &mut lock(&self.inner.state),
                ToServer::ReplyNotDelivered(failed),
            );
        }
    }

    /// Whether a request of the server is to be carried out. It comes again until the server
    /// has its receipt, so one that is being carried out is left alone, and one that was
    /// carried out, also by an earlier run, only gets its receipt again. To be asked in the
    /// order the messages come, before anything is awaited: the store forgets a receipt
    /// once the server confirms it.
    fn begin_request(&self, delivery_id: &DeliveryId, store: &DeviceStore) -> bool {
        let mut state = lock(&self.inner.state);
        if state.running_requests.contains(delivery_id) {
            return false;
        }
        if state.carried_out.contains(delivery_id) || was_carried_out(store, delivery_id) {
            self.tell(&mut state, ToServer::Received(receipt(delivery_id)));
            return false;
        }
        state.running_requests.push(delivery_id.clone());
        true
    }

    /// Carry out a request that [`Self::begin_request`] let through, and confirm it.
    async fn finish_request(&self, request: SourceActionRequested, store: &DeviceStore) {
        let delivery_id = &request.delivery_id;
        let done = self.carry_out(&request).await;
        // Kept before the server hears of it. One that failed is not kept: asked again, it
        // fails again and is reported again.
        if done && let Err(error) = store.keep_unconfirmed_receipt(delivery_id) {
            eprintln!("heem: what was done for the server could not be kept: {error}");
        }
        let mut state = lock(&self.inner.state);
        state
            .running_requests
            .retain(|running| running != delivery_id);
        if done {
            state.carried_out.push_back(delivery_id.clone());
            if state.carried_out.len() > MOST_REMEMBERED {
                state.carried_out.pop_front();
            }
        }
        self.tell(&mut state, ToServer::Received(receipt(delivery_id)));
    }

    /// Do what the server asked on the application that showed the
    /// notification: open it (the `default` action) or reply to it (the KDE
    /// inline reply). A reply that does not reach the application is reported to
    /// the server. After the application is told, the notification is closed
    /// (reason 2 of the specification, "dismissed by the user": the person
    /// dealt with it) and forgotten. Returns whether the application was told.
    async fn carry_out(&self, request: &SourceActionRequested) -> bool {
        // Claimed before any await. When the send then fails, it stays removed.
        let (connection, id, shown) = match self.claim(request) {
            Ok(claimed) => claimed,
            Err(why) => {
                self.not_carried_out(request, &why);
                return false;
            }
        };
        let peer = shown.sender.clone();
        // A signal to a program that has quit is dropped by the bus without an error.
        if !is_on_the_bus(&connection, &peer).await {
            self.not_carried_out(request, "the application of the notification has quit");
            return false;
        }
        let result = match &request.request {
            SourceRequest::Open => {
                emit(&connection, &peer, "ActionInvoked", &(id, DEFAULT_ACTION)).await
            }
            SourceRequest::Reply { text } => {
                emit(
                    &connection,
                    &peer,
                    "NotificationReplied",
                    &(id, text.as_str()),
                )
                .await
            }
        };
        if let Err(error) = result {
            let why = format!("could not tell the application about its notification: {error}");
            self.not_carried_out(request, &why);
            return false;
        }
        self.tell_closed(&mut lock(&self.inner.state), id, &shown, false);
        if let Err(error) = emit(&connection, &peer, "NotificationClosed", &(id, 2u32)).await {
            eprintln!("heem: could not tell the application its notification closed: {error}");
        }
        true
    }

    /// The application `caller` takes its notification away. False when it has none with
    /// this id.
    fn close(&self, id: u32, caller: &str) -> bool {
        let mut state = lock(&self.inner.state);
        let owned = state
            .shown
            .get(&id)
            .is_some_and(|shown| shown.sender == caller);
        let closed = owned.then(|| state.shown.remove(&id)).flatten();
        let Some(closed) = closed else {
            return false;
        };
        self.tell_closed(&mut state, id, &closed, false);
        true
    }

    /// Whether the notification with this id is still remembered.
    #[cfg(test)]
    fn is_shown(&self, id: u32) -> bool {
        lock(&self.inner.state).shown.contains_key(&id)
    }

    /// Own the notification name on the session bus and keep trying. Returns
    /// only when the bus connection fails. When another service holds the
    /// name, this logs once and does nothing else until the name is free.
    pub async fn serve(&self) -> zbus::Result<()> {
        let connection = Builder::session()
            .serve_at(
                SERVICE_PATH,
                Notifications {
                    service: self.clone(),
                },
            )
            .build()
            .await?;
        *lock(&self.inner.connection) = Some(connection.clone());
        // Listen before asking, so no release is missed in between.
        let bus = DBusProxy::new(&connection).await?;
        let mut owner_changes = bus
            .receive_name_owner_changed_with_args(&[(0, SERVICE_NAME)])
            .await?;
        let our_name = connection
            .unique_name()
            .map(|name| name.as_str().to_owned());
        let mut logged_taken = false;
        loop {
            // Do not replace an owner and do not wait in the queue, but let
            // the desktop's own service (GNOME Shell, Plasma) take the name
            // from us. Then the owner change below tells us it is lost.
            let reply = bus
                .request_name(
                    zbus::names::WellKnownName::from_static_str_unchecked(SERVICE_NAME),
                    RequestNameFlags::ALLOW_REPLACEMENT | RequestNameFlags::DO_NOT_QUEUE,
                )
                .await?;
            let owns = matches!(
                reply,
                RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner
            );
            self.inner.owns_name.store(owns, Ordering::SeqCst);
            if !owns && !logged_taken {
                logged_taken = true;
                eprintln!(
                    "heem: another program owns {SERVICE_NAME}, so desktop notifications are not forwarded"
                );
            }
            // Wait for the name to have no owner, then ask again.
            loop {
                let Some(change) = owner_changes.next().await else {
                    return Ok(());
                };
                let Ok(args) = change.args() else {
                    continue;
                };
                match args.new_owner().as_ref() {
                    None => break,
                    Some(owner) => {
                        let ours = Some(owner.as_str()) == our_name.as_deref();
                        // The name was taken from us: stop being the service
                        // and ask again only when it is free.
                        if self.inner.owns_name.swap(ours, Ordering::SeqCst) && !ours {
                            eprintln!(
                                "heem: {SERVICE_NAME} was taken over, so desktop notifications are no longer forwarded"
                            );
                        }
                    }
                }
            }
        }
    }
}

/// What to tell the server when this request was not carried out: nothing for one that is
/// no reply.
fn reply_not_delivered(request: &SourceActionRequested) -> Option<NotificationReplyNotDelivered> {
    matches!(request.request, SourceRequest::Reply { .. }).then(|| NotificationReplyNotDelivered {
        notification_id: request.notification_id.clone(),
        source_key: request.source_key.clone(),
    })
}

/// The receipt of one request.
fn receipt(delivery_id: &DeliveryId) -> NotificationsReceived {
    NotificationsReceived {
        delivery_ids: vec![delivery_id.clone()],
    }
}

/// Whether a request was carried out and the server has not confirmed its receipt. When
/// that cannot be read, no: then only what this run did is known.
fn was_carried_out(store: &DeviceStore, delivery_id: &DeliveryId) -> bool {
    store
        .has_unconfirmed_receipt(delivery_id)
        .unwrap_or_else(|error| {
            eprintln!("heem: what was done for the server cannot be read: {error}");
            false
        })
}

/// Whether the program with this unique name is still connected to the bus.
async fn is_on_the_bus(connection: &Connection, peer: &str) -> bool {
    let Ok(name) = zbus::names::BusName::try_from(peer) else {
        return false;
    };
    let Ok(bus) = DBusProxy::new(connection).await else {
        return false;
    };
    bus.name_has_owner(name).await.unwrap_or(false)
}

/// Send a signal of the notification service to one peer only, not to every
/// program on the bus.
async fn emit<B>(connection: &Connection, peer: &str, signal: &str, body: &B) -> zbus::Result<()>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    connection
        .emit_signal(Some(peer), SERVICE_PATH, SERVICE_NAME, signal, body)
        .await
}

/// The D-Bus object of the service.
struct Notifications {
    service: NotificationService,
}

#[interface(name = "org.freedesktop.Notifications")]
impl Notifications {
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        _app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        _hints: HashMap<String, Variant<'_>>,
        _expire_timeout: i32,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> u32 {
        let sender = header
            .sender()
            .map(|name| name.as_str())
            .unwrap_or_default();
        self.service
            .take_notification(sender, replaces_id, app_name, summary, body, &actions)
    }

    /// The application asks to take the notification away. Reason 3 of the
    /// specification: closed by a call of `CloseNotification`. Only the
    /// application that sent the notification may close it, and only it is told.
    async fn close_notification(
        &self,
        id: u32,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> zbus::fdo::Result<()> {
        let caller = header
            .sender()
            .map(|name| name.as_str())
            .unwrap_or_default();
        if !self.service.close(id, caller) {
            return Ok(());
        }
        emit(connection, caller, "NotificationClosed", &(id, 3u32))
            .await
            .map_err(|error| zbus::fdo::Error::Failed(error.to_string()))
    }

    fn get_capabilities(&self) -> Vec<String> {
        ["actions", "body", INLINE_REPLY_ACTION]
            .map(str::to_owned)
            .to_vec()
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "Heem".to_owned(),
            "Heem".to_owned(),
            env!("CARGO_PKG_VERSION").to_owned(),
            "1.2".to_owned(),
        )
    }
}

/// The service of the running app, set by [`start`].
static SERVICE: OnceLock<NotificationService> = OnceLock::new();

/// Whether this app is the desktop's notification service now. Then nothing
/// draws a notification that is sent to the service.
pub fn app_is_the_service() -> bool {
    SERVICE.get().is_some_and(NotificationService::owns_name)
}

/// The connection to the server that is ready now, and the one the server
/// signed this device in on, if any.
struct Connections {
    ready: Option<SessionSender>,
    signed_in: Option<SessionId>,
}

static SESSION: Mutex<Connections> = Mutex::new(Connections {
    ready: None,
    signed_in: None,
});

/// Start the notification service on the app's async runtime. For the app's
/// setup to call once.
pub fn start() {
    // On KDE Plasma the app captures nothing (decision 1798): it never claims
    // the name, so a plasmashell restart cannot leave it holding it.
    if std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| desktop.contains("KDE")) {
        eprintln!("heem: on KDE Plasma desktop notifications are not captured");
        return;
    }
    let (wake, woken) = unbounded();
    let service = NotificationService::new(wake);
    {
        // The relay may have signed in before this runs: take its state under
        // the lock `on_session_event` uses, so an older state never wins.
        let connections = lock(&SESSION);
        if SERVICE.set(service.clone()).is_err() {
            return;
        }
        service.set_signed_in(connections.signed_in.is_some());
    }
    tauri::async_runtime::spawn(send_to_server(service.clone(), woken));
    tauri::async_runtime::spawn(async move {
        if let Err(error) = service.serve().await {
            eprintln!("heem: the notification service stopped: {error}");
        }
    });
}

/// Send each message of the service, in order, on the connection the device is
/// signed in on. One that cannot be sent stays the next, for the next time the
/// service wakes this: a sign-in while the send was failing did so already.
async fn send_to_server(service: NotificationService, mut woken: UnboundedReceiver<()>) {
    while woken.next().await.is_some() {
        while let Some((place, message)) = service.next_to_send() {
            let sender = {
                let connections = lock(&SESSION);
                connections.signed_in.and(connections.ready.clone())
            };
            let sent = match sender {
                Some(sender) => message.send_on(&sender).await,
                None => false,
            };
            service.was_sent(place, sent);
            if !sent {
                break;
            }
        }
    }
}

/// Keep the connection the notifications go out on.
pub fn on_session_event(event: &SessionEvent) {
    {
        let mut connections = lock(&SESSION);
        match event {
            SessionEvent::Started(sender) => {
                connections.ready = Some(sender.clone());
                connections.signed_in = None;
            }
            SessionEvent::SignedIn(session) => connections.signed_in = Some(*session),
            SessionEvent::Ended(session) => {
                connections.ready = None;
                if connections.signed_in == Some(*session) {
                    connections.signed_in = None;
                }
            }
        }
        // Set the service's state under the same lock, so order is kept.
        if let Some(service) = SERVICE.get() {
            service.set_signed_in(connections.signed_in.is_some());
        }
    }
}

/// Look at a message from the server: a request to open or reply on the
/// source of a forwarded notification is carried out, once, and confirmed.
/// Every other message is left alone.
pub fn on_server_text(text: &str, store: &Arc<DeviceStore>) {
    if !text.contains(SourceActionRequested::TYPE) {
        return;
    }
    let Ok(envelope) = Envelope::from_json(text) else {
        return;
    };
    let Some(Ok(request)) = envelope.decode::<SourceActionRequested>() else {
        return;
    };
    if let Some(service) = SERVICE.get().cloned() {
        if service.begin_request(&request.delivery_id, store) {
            let store = store.clone();
            tauri::async_runtime::spawn(
                async move { service.finish_request(request, &store).await },
            );
        }
        return;
    }
    // This run captures nothing (KDE Plasma): the notification is from an earlier one.
    let Some(sender) = lock(&SESSION).ready.clone() else {
        return;
    };
    let failed =
        reply_not_delivered(&request).filter(|_| !was_carried_out(store, &request.delivery_id));
    tauri::async_runtime::spawn(async move {
        if let Some(failed) = failed
            && !sender.send_message(&failed).await
        {
            // Not confirmed, so the server asks again.
            return;
        }
        sender.send_message(&receipt(&request.delivery_id)).await;
    });
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::Arc;
    use std::time::Duration;

    use heem_core::notifications::{
        FixedOffsetCalendar, LocalTime, MemoryDirectory, NotificationHub, OutgoingMessage, Weekday,
    };
    use heem_protocol::ids::{DeviceId, PersonId, Timestamp};
    use heem_protocol::notifications::NotificationAction;
    use tokio::time::timeout;

    use super::*;

    fn device(name: &str) -> DeviceId {
        DeviceId(name.to_owned())
    }

    #[test]
    fn only_an_application_that_offers_the_inline_reply_can_be_replied_to() {
        let service = signed_in_service();
        // Key, label, key, label: a label that reads like the key is no offer.
        for actions in [
            vec!["default", "Open", INLINE_REPLY_ACTION, "Reply"],
            vec!["default", INLINE_REPLY_ACTION],
        ] {
            let actions: Vec<String> = actions.into_iter().map(str::to_owned).collect();
            service.take_notification(
                ":1.1",
                0,
                "Chat".to_owned(),
                "Sam".to_owned(),
                "Dinner?".to_owned(),
                &actions,
            );
        }
        let sent: Vec<(bool, bool)> = std::iter::from_fn(|| next_sent(&service))
            .map(forwarded_one)
            .map(|message| (message.can_reply, message.needs_answer))
            .collect();
        assert_eq!(sent, [(true, false), (false, false)]);
    }

    /// A service of a signed-in device that said already that it began.
    fn signed_in_service() -> NotificationService {
        let service = NotificationService::new(unbounded().0);
        service.set_signed_in(true);
        let first = next_sent(&service);
        assert!(matches!(first, Some(ToServer::Started(_))));
        service
    }

    /// Send the next message for the server.
    fn next_sent(service: &NotificationService) -> Option<ToServer> {
        let (place, message) = service.next_to_send()?;
        service.was_sent(place, true);
        Some(message)
    }

    /// The next notification the service forwards, once there is one.
    async fn next_forwarded(service: &NotificationService) -> NotificationForwarded {
        timeout(Duration::from_secs(10), async {
            loop {
                if let Some(message) = next_sent(service) {
                    return forwarded_one(message);
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("no notification was forwarded")
    }

    #[test]
    fn what_could_not_be_sent_goes_first_and_what_was_replaced_meanwhile_is_dropped() {
        let service = signed_in_service();
        let show = |title: &str, replaces_id: u32| {
            service.take_notification(
                ":1.1",
                replaces_id,
                "Chat".to_owned(),
                title.to_owned(),
                String::new(),
                &[],
            )
        };
        let id = show("Sam", 0);
        // The connection breaks while Sam's message is being sent, and the application
        // replaces it twice.
        let (place, sam) = service.next_to_send().expect("Sam's message");
        show("Kim", id);
        show("Lee", id);
        service.was_sent(place, false);
        assert_eq!(next_sent(&service), Some(sam.clone()));
        let closed = next_sent(&service);
        let sam_key = forwarded_one(sam).source_key;
        assert!(
            matches!(closed, Some(ToServer::Closed(one)) if one.source_key == sam_key && one.was_replaced)
        );
        // Kim's was replaced before it went out: the server never hears of it.
        let last = next_sent(&service).map(forwarded_one);
        assert_eq!(last.map(|one| one.title).as_deref(), Some("Lee"));
        assert_eq!(next_sent(&service), None);
    }

    /// The notification in a message that forwards one.
    fn forwarded_one(message: ToServer) -> NotificationForwarded {
        match message {
            ToServer::Forwarded(forwarded) => forwarded,
            other => panic!("not a forwarded notification: {other:?}"),
        }
    }

    #[tokio::test]
    async fn a_reply_to_a_replaced_or_closed_message_reaches_nobody_and_is_reported() {
        let service = signed_in_service();
        let next = || next_sent(&service).expect("a message for the server");
        let show = |title: &str, replaces_id: u32| {
            service.take_notification(
                ":1.1",
                replaces_id,
                "Chat".to_owned(),
                title.to_owned(),
                "Dinner?".to_owned(),
                &[INLINE_REPLY_ACTION.to_owned(), "Reply".to_owned()],
            )
        };
        let closed = |source_key: &str, was_replaced: bool| {
            ToServer::Closed(NotificationSourceClosed {
                source_key: source_key.to_owned(),
                was_replaced,
            })
        };
        let reply_to = |source_key: &str| SourceActionRequested {
            delivery_id: DeliveryId("d1".to_owned()),
            notification_id: heem_protocol::notifications::NotificationId("n1".to_owned()),
            application: "Chat".to_owned(),
            source_key: source_key.to_owned(),
            request: SourceRequest::Reply {
                text: "Yes".to_owned(),
            },
        };
        let not_delivered = |source_key: &str| {
            ToServer::ReplyNotDelivered(NotificationReplyNotDelivered {
                notification_id: heem_protocol::notifications::NotificationId("n1".to_owned()),
                source_key: source_key.to_owned(),
            })
        };

        // The chat program puts Kim's message in the place of Sam's, under the same id.
        let id = show("Sam", 0);
        let sam = forwarded_one(next()).source_key;
        assert_eq!(show("Kim", id), id);
        assert_eq!(next(), closed(&sam, true));
        let kim = forwarded_one(next()).source_key;
        assert_ne!(sam, kim);
        assert!(!service.carry_out(&reply_to(&sam)).await);
        assert_eq!(next(), not_delivered(&sam));
        assert!(service.is_shown(id), "the reply to Sam took Kim's message");

        // Another program cannot close it; its own can.
        assert!(!service.close(id, ":1.2"));
        assert!(service.close(id, ":1.1"));
        assert_eq!(next(), closed(&kim, false));
        // One that failed is confirmed after it was reported, and fails again when it comes
        // again: the report may have been lost.
        let folder = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(folder.path().join("device.sqlite")).unwrap();
        for _ in 0..2 {
            let request = reply_to(&kim);
            assert!(service.begin_request(&request.delivery_id, &store));
            service.finish_request(request, &store).await;
            assert_eq!(next(), not_delivered(&kim));
            assert_eq!(next(), received("d1"));
        }
    }

    fn received(delivery_id: &str) -> ToServer {
        ToServer::Received(receipt(&DeliveryId(delivery_id.to_owned())))
    }

    #[test]
    fn a_request_that_comes_twice_is_carried_out_once_also_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(folder.path().join("device.sqlite")).unwrap();
        let request = DeliveryId("d1".to_owned());
        let service = signed_in_service();
        assert!(service.begin_request(&request, &store));
        // It comes again while the application is being told: the first one answers.
        assert!(!service.begin_request(&request, &store));
        assert_eq!(next_sent(&service), None);

        // It was carried out, and the app restarts before the server has the receipt.
        store.keep_unconfirmed_receipt(&request).unwrap();
        let restarted = signed_in_service();
        assert!(!restarted.begin_request(&request, &store));
        assert_eq!(next_sent(&restarted), Some(received("d1")));
    }

    /// A chat program offers the inline reply over the bus; the reply the server asks for
    /// reaches it as the signal `NotificationReplied`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs a session bus: scripts/linux-glue/notification-proof.sh"]
    async fn a_reply_reaches_the_application_that_offered_it() {
        let service = signed_in_service();
        let serving = service.clone();
        tokio::spawn(async move { serving.serve().await });
        timeout(Duration::from_secs(10), async {
            while !service.owns_name() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("the service did not get the notification name");

        let chat = Connection::session().await.expect("a session bus");
        let mut heard = zbus::MessageStream::from(&chat);
        chat.call_method(
            Some(SERVICE_NAME),
            SERVICE_PATH,
            Some(SERVICE_NAME),
            "Notify",
            &(
                "Chat",
                0u32,
                "",
                "Sam",
                "Dinner?",
                vec![INLINE_REPLY_ACTION, "Reply"],
                HashMap::<&str, Variant<'_>>::new(),
                -1i32,
            ),
        )
        .await
        .expect("Notify failed");
        let message = next_forwarded(&service).await;
        assert!(message.can_reply && !message.needs_answer);

        service
            .carry_out(&SourceActionRequested {
                delivery_id: DeliveryId("d1".to_owned()),
                notification_id: heem_protocol::notifications::NotificationId("n1".to_owned()),
                application: message.application,
                source_key: message.source_key,
                request: SourceRequest::Reply {
                    text: "On my way".to_owned(),
                },
            })
            .await;
        let text = timeout(Duration::from_secs(10), async {
            while let Some(Ok(message)) = heard.next().await {
                let is_reply = message
                    .header()
                    .member()
                    .is_some_and(|member| member.as_str() == "NotificationReplied");
                if is_reply {
                    let (_, text): (u32, String) = message.body().deserialize().expect("a reply");
                    return text;
                }
            }
            panic!("the bus closed");
        })
        .await
        .expect("no reply arrived");
        assert_eq!(text, "On my way");
    }

    /// The proof of the "Done when": a notification sent with `notify-send` is
    /// forwarded to a server (the real notification hub of the core), a person
    /// on another device opens it there, and the server's request reaches the
    /// application that sent it: `notify-send` prints the action and exits.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs a session bus: scripts/linux-glue/notification-proof.sh"]
    async fn notify_send_is_forwarded_and_the_action_comes_back() {
        let service = signed_in_service();
        let serving = service.clone();
        tokio::spawn(async move {
            let result = serving.serve().await;
            eprintln!("serve ended: {result:?}");
        });
        timeout(Duration::from_secs(10), async {
            while !service.owns_name() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("the service did not get the notification name");

        // The script may point this at a copy of notify-send (see there).
        let notify_send_program =
            std::env::var("HEEM_NOTIFY_SEND").unwrap_or_else(|_| "notify-send".to_owned());
        let mut notify_send = Command::new(notify_send_program)
            .args([
                "--app-name=Build",
                "--action=default=Open",
                "--wait",
                "Build",
                "finished",
            ])
            .stdout(Stdio::piped())
            .spawn()
            .expect("notify-send is needed");

        // The server: a hub with two devices of one person.
        let ian = PersonId("ian".to_owned());
        let directory = MemoryDirectory::new()
            .add_person(ian.clone(), "Ian", true)
            .add_device(device("desktop"), "Desktop", Some(ian.clone()), false)
            .add_device(device("phone"), "Phone", Some(ian.clone()), true);
        let mut hub = NotificationHub::new(Arc::new(directory), Box::new(|| "n1".to_owned()));
        let at = LocalTime {
            weekday: Weekday::Monday,
            minute_of_day: 12 * 60,
        };
        for name in ["desktop", "phone"] {
            hub.device_connected(&device(name), Timestamp(0), at);
        }

        let message = next_forwarded(&service).await;
        assert_eq!(message.application, "Build");
        assert_eq!(message.title, "Build");
        assert_eq!(message.body, "finished");
        let (notification_id, _) = hub.forward(&device("desktop"), message, Timestamp(1), at);

        // The person opens it on the phone: the hub asks the desktop.
        let calendar = FixedOffsetCalendar { offset_minutes: 0 };
        let outgoing = hub
            .act(
                &device("phone"),
                Some(&ian),
                &notification_id,
                NotificationAction::OpenOnSource,
                Timestamp(2),
                &calendar,
            )
            .expect("the hub refused the action");
        let request = outgoing
            .into_iter()
            .find_map(|outgoing| match outgoing.message {
                OutgoingMessage::SourceAction(request) if outgoing.device == device("desktop") => {
                    Some(request)
                }
                _ => None,
            })
            .expect("the hub did not ask the source device");
        // A key of another service instance is ignored.
        let local_id = request.source_key.split(':').nth(1).expect("scoped key");
        let local_id: u32 = local_id.parse().expect("numeric id");
        let mut foreign = request.clone();
        foreign.source_key = format!("other:{local_id}:0");
        service.carry_out(&foreign).await;
        assert!(service.is_shown(local_id), "a foreign key closed it");
        assert!(
            notify_send.try_wait().expect("poll notify-send").is_none(),
            "a foreign key reached the sender"
        );

        assert!(service.carry_out(&request).await);
        assert!(!service.is_shown(local_id), "the notification stayed");

        let mut stdout = notify_send.stdout.take().expect("piped");
        let printed = timeout(
            Duration::from_secs(10),
            tokio::task::spawn_blocking(move || {
                let mut printed = String::new();
                stdout
                    .read_to_string(&mut printed)
                    .expect("read notify-send");
                let _ = notify_send.wait();
                printed
            }),
        )
        .await
        .expect("notify-send did not exit")
        .expect("reader thread");
        assert_eq!(printed.trim(), "default");
    }
}
