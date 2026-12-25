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

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use heem_bridge::relay::{SessionEvent, SessionId, SessionSender};
use heem_protocol::notifications::{NotificationForwarded, SourceActionRequested, SourceRequest};
use heem_protocol::{Envelope, Message};
use zbus::connection::Builder;
use zbus::fdo::{DBusProxy, RequestNameFlags, RequestNameReply};
use zbus::{Connection, Variant, interface};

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
/// nothing here is worth keeping across a restart.
struct State {
    /// The id given to the next notification that does not replace one.
    next_id: u32,
    /// The notifications shown, by notification id.
    shown: BTreeMap<u32, Shown>,
    /// Notifications that arrived while the device was not signed in. They
    /// are sent, in order, when it signs in.
    waiting_for_sign_in: Vec<NotificationForwarded>,
    /// Whether the server has signed this device in on the live connection.
    signed_in: bool,
}

/// One notification an application sent.
struct Shown {
    /// The unique bus name of the application that sent it. Only that peer
    /// may replace or close it, and only it hears the signals about it.
    sender: String,
    /// The action keys it offered.
    offered_actions: Vec<String>,
}

struct Inner {
    /// Tells this service instance apart from another one (an earlier run, or
    /// another device): it prefixes every key sent to the server, so a request
    /// for a key of another instance is not taken for one of ours.
    instance_id: String,
    state: Mutex<State>,
    /// Where forwarded notifications go. The wiring sends them to the server.
    forwarded: UnboundedSender<NotificationForwarded>,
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
    /// A service that sends each forwarded notification on `forwarded`. It
    /// starts signed out: notifications wait until [`Self::set_signed_in`].
    pub fn new(forwarded: UnboundedSender<NotificationForwarded>) -> Self {
        Self {
            inner: Arc::new(Inner {
                instance_id: uuid::Uuid::new_v4().simple().to_string(),
                state: Mutex::new(State {
                    next_id: 1,
                    shown: BTreeMap::new(),
                    waiting_for_sign_in: Vec::new(),
                    signed_in: false,
                }),
                forwarded,
                connection: Mutex::new(None),
                owns_name: AtomicBool::new(false),
            }),
        }
    }

    /// Say whether the device is signed in on the server. Signing in sends
    /// what waited, in order.
    pub fn set_signed_in(&self, signed_in: bool) {
        let mut state = lock(&self.inner.state);
        state.signed_in = signed_in;
        if signed_in {
            for message in state.waiting_for_sign_in.drain(..) {
                let _ = self.inner.forwarded.unbounded_send(message);
            }
        }
    }

    /// Whether this app owns the notification name on the bus now.
    pub fn owns_name(&self) -> bool {
        self.inner.owns_name.load(Ordering::SeqCst)
    }

    /// Put a notification that could not be sent back at the front of the
    /// queue, so it goes out on the next sign-in.
    fn requeue(&self, message: NotificationForwarded) {
        let mut state = lock(&self.inner.state);
        state.waiting_for_sign_in.insert(0, message);
        if state.waiting_for_sign_in.len() > MOST_REMEMBERED {
            state.waiting_for_sign_in.pop();
        }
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
        let replaced = state
            .shown
            .get(&replaces_id)
            .is_some_and(|shown| shown.sender == sender);
        let id = if replaced {
            replaces_id
        } else {
            let id = state.next_id;
            state.next_id = state.next_id.wrapping_add(1).max(1);
            id
        };
        // The actions come as key, label, key, label.
        let offered_actions: Vec<String> = actions.iter().step_by(2).cloned().collect();
        let can_reply = offered_actions.iter().any(|key| key == INLINE_REPLY_ACTION);
        state.shown.insert(
            id,
            Shown {
                sender: sender.to_owned(),
                offered_actions,
            },
        );
        while state.shown.len() > MOST_REMEMBERED {
            state.shown.pop_first();
        }
        let message = NotificationForwarded {
            application,
            source_key: format!("{}:{id}", self.inner.instance_id),
            title,
            body,
            needs_answer: false,
            can_reply,
        };
        if state.signed_in {
            let _ = self.inner.forwarded.unbounded_send(message);
        } else {
            state.waiting_for_sign_in.push(message);
            if state.waiting_for_sign_in.len() > MOST_REMEMBERED {
                state.waiting_for_sign_in.remove(0);
            }
        }
        id
    }

    /// Do what the server asked on the application that showed the
    /// notification: open it (the `default` action) or reply to it (the KDE
    /// inline reply). When the application did not offer that, log it. After
    /// the application is told, the notification is closed (reason 2 of the
    /// specification, "dismissed by the user": the person dealt with it) and
    /// forgotten.
    pub async fn carry_out(&self, request: SourceActionRequested) {
        let id = request
            .source_key
            .split_once(':')
            .filter(|(instance, _)| *instance == self.inner.instance_id)
            .and_then(|(_, id)| id.parse::<u32>().ok());
        let Some(id) = id else {
            eprintln!("heem: the server asked for a notification with a key I did not give");
            return;
        };
        let connection = lock(&self.inner.connection).clone();
        let Some(connection) = connection else {
            eprintln!("heem: no notification service on the bus to answer on");
            return;
        };
        // Claim the notification before any await: it is removed in the same
        // lock that checks it, so two requests for it cannot both act. When
        // the send then fails, it stays removed (logged, not retried).
        let peer = {
            let mut state = lock(&self.inner.state);
            let Some(shown) = state.shown.get(&id) else {
                eprintln!("heem: the server asked for notification {id}, which is gone");
                return;
            };
            let wanted = match request.request {
                SourceRequest::Open => DEFAULT_ACTION,
                SourceRequest::Reply { .. } => INLINE_REPLY_ACTION,
            };
            if !shown.offered_actions.iter().any(|key| key == wanted) {
                eprintln!(
                    "heem: the application of notification {id} did not offer the action the server asked for"
                );
                return;
            }
            let peer = shown.sender.clone();
            state.shown.remove(&id);
            peer
        };
        let result = match request.request {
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
            eprintln!("heem: could not tell the application about its notification: {error}");
            return;
        }
        if let Err(error) = emit(&connection, &peer, "NotificationClosed", &(id, 2u32)).await {
            eprintln!("heem: could not tell the application its notification closed: {error}");
        }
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
        let owned = {
            let mut state = lock(&self.service.inner.state);
            if state
                .shown
                .get(&id)
                .is_some_and(|shown| shown.sender == caller)
            {
                state.shown.remove(&id);
                true
            } else {
                false
            }
        };
        if !owned {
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
    let (forwarded, to_send) = unbounded();
    let service = NotificationService::new(forwarded);
    {
        // The relay may have signed in before this runs: take its state under
        // the lock `on_session_event` uses, so an older state never wins.
        let connections = lock(&SESSION);
        if SERVICE.set(service.clone()).is_err() {
            return;
        }
        service.set_signed_in(connections.signed_in.is_some());
    }
    tauri::async_runtime::spawn(send_to_server(to_send));
    tauri::async_runtime::spawn(async move {
        if let Err(error) = service.serve().await {
            eprintln!("heem: the notification service stopped: {error}");
        }
    });
}

/// Send each forwarded notification on the connection the device is signed
/// in on. A notification that cannot be sent goes back in the queue of the
/// service, for the next sign-in.
async fn send_to_server(mut to_send: UnboundedReceiver<NotificationForwarded>) {
    while let Some(message) = to_send.next().await {
        let (used, sender) = {
            let connections = lock(&SESSION);
            (
                connections.signed_in,
                connections.signed_in.and(connections.ready.clone()),
            )
        };
        let sent = match sender {
            Some(sender) => sender.send_message(&message).await,
            None => false,
        };
        if !sent && let Some(service) = SERVICE.get() {
            service.requeue(message);
            // A new session may have signed in and drained the queue while
            // this send was failing: then send the queue again on it.
            let current = lock(&SESSION).signed_in;
            if current.is_some() && current != used {
                service.set_signed_in(true);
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
/// source of a forwarded notification is carried out. Every other message is
/// left alone.
pub fn on_server_text(text: &str) {
    if !text.contains(SourceActionRequested::TYPE) {
        return;
    }
    let Some(service) = SERVICE.get().cloned() else {
        return;
    };
    let Ok(envelope) = Envelope::from_json(text) else {
        return;
    };
    let Some(Ok(request)) = envelope.decode::<SourceActionRequested>() else {
        return;
    };
    tauri::async_runtime::spawn(async move { service.carry_out(request).await });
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
        let (forwarded, mut to_server) = unbounded();
        let service = NotificationService::new(forwarded);
        service.set_signed_in(true);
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
        let sent: Vec<(bool, bool)> = std::iter::from_fn(|| to_server.try_recv().ok())
            .map(|message| (message.can_reply, message.needs_answer))
            .collect();
        assert_eq!(sent, [(true, false), (false, false)]);
    }

    /// A chat program offers the inline reply over the bus; the reply the server asks for
    /// reaches it as the signal `NotificationReplied`.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs a session bus: scripts/linux-glue/notification-proof.sh"]
    async fn a_reply_reaches_the_application_that_offered_it() {
        let (forwarded, mut to_server) = unbounded();
        let service = NotificationService::new(forwarded);
        service.set_signed_in(true);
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
        let message = to_server.next().await.expect("nothing was forwarded");
        assert!(message.can_reply && !message.needs_answer);

        service
            .carry_out(SourceActionRequested {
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
        let (forwarded, mut to_server) = unbounded();
        let service = NotificationService::new(forwarded);
        service.set_signed_in(true);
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

        let message = timeout(Duration::from_secs(10), to_server.next())
            .await
            .expect("no notification was forwarded")
            .expect("the channel closed");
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
        let (_, local_id) = request.source_key.split_once(':').expect("scoped key");
        let local_id: u32 = local_id.parse().expect("numeric id");
        let mut foreign = request.clone();
        foreign.source_key = format!("other:{local_id}");
        service.carry_out(foreign).await;
        assert!(service.is_shown(local_id), "a foreign key closed it");
        assert!(
            notify_send.try_wait().expect("poll notify-send").is_none(),
            "a foreign key reached the sender"
        );

        service.carry_out(request).await;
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
