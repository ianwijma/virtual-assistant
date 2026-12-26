//! Push-to-talk through the GlobalShortcuts portal, for Wayland sessions
//! (KDE, GNOME 48 and later, Hyprland), where an app cannot take a global key
//! itself. The desktop may show its own dialog where the person confirms the
//! key.

use std::collections::BTreeMap;
use std::future::Future;
use std::str::FromStr;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use ashpd::desktop::Session;
use ashpd::desktop::global_shortcuts::{Activated, Deactivated, GlobalShortcuts, NewShortcut};
use ashpd::zbus::OwnedObjectPath;
use ashpd::zbus::wire::{self, serialized::Context};
use ashpd::{AppID, zbus};
use futures::future::Either;
use futures::lock::Mutex;
use futures::stream::PollNext;
use futures::{Stream, StreamExt};
use tauri::async_runtime::JoinHandle;

use super::ListeningControl;

/// The id of the shortcut the portal is asked for, for `key`: it comes from
/// the key's own text, so removing another key never gives it a new id
/// (`Control+Shift+Space` becomes `push-to-talk:Control-Shift-Space`).
pub(super) fn push_to_talk_id(key: &str) -> String {
    let text: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("push-to-talk:{text}")
}

/// The app id the portal knows this app by (`identifier` in `tauri.conf.json`).
pub(crate) const APP_ID: &str = "app.heem.client";

/// What the portal tells about a shortcut: pressed or let go. The events are
/// handled in the order the messages came from the bus.
#[derive(Debug, PartialEq, Eq)]
pub struct PortalEvent {
    pub shortcut_id: String,
    pub held: bool,
    /// The grant to bring a window forward for this press (portal version 2,
    /// on a press only).
    pub activation_token: Option<String>,
}

/// Tells the launcher's key when push-to-talk's first bind (at start-up) is
/// still running: both keys go through the portal, and when two binds overlap
/// on GNOME the first one is lost. Until both keys share one portal session,
/// the launcher key binds after push-to-talk.
pub(crate) struct BindGate {
    pending: tokio::sync::watch::Sender<bool>,
}

impl BindGate {
    fn new() -> Self {
        Self {
            pending: tokio::sync::watch::channel(false).0,
        }
    }

    /// A bind has begun. The gate opens again when the guard is dropped: the
    /// bind worked, failed, was cancelled, or its task panicked.
    pub(crate) fn begin(&self) -> BindGuard {
        self.pending.send_replace(true);
        BindGuard {
            pending: self.pending.clone(),
        }
    }

    /// Wait until no bind is running. There is no time limit: the launcher key
    /// comes after push-to-talk, whatever its dialog takes.
    pub(crate) async fn wait(&self) {
        let mut pending = self.pending.subscribe();
        let _ = pending.wait_for(|pending| !*pending).await;
    }
}

/// Holds the gate shut while a bind runs; dropping it opens the gate.
pub(crate) struct BindGuard {
    pending: tokio::sync::watch::Sender<bool>,
}

impl Drop for BindGuard {
    fn drop(&mut self) {
        self.pending.send_replace(false);
    }
}

/// The start-up bind of push-to-talk.
pub(crate) static STARTUP_BIND: LazyLock<BindGate> = LazyLock::new(BindGate::new);

/// Held while keys are asked of the portal. Push-to-talk and the command keys
/// have a session each, and both can be changed at any time: on GNOME two binds
/// that overlap lose the first one.
static BIND_TURN: LazyLock<Mutex<()>> = LazyLock::new(Mutex::default);

/// How long the portal may take to answer a bind. A person confirms the keys in
/// its dialog, and every other key waits meanwhile.
const BIND_WAIT: Duration = Duration::from_secs(120);

/// Why no keys were bound.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BindFailure {
    /// The portal left the bus meanwhile, so its answer never comes.
    PortalGone,
    Failed(String),
}

impl From<String> for BindFailure {
    fn from(reason: String) -> Self {
        Self::Failed(reason)
    }
}

impl std::fmt::Display for BindFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PortalGone => f.write_str("the desktop portal went away"),
            Self::Failed(reason) => f.write_str(reason),
        }
    }
}

/// Run `bind` in turn with the other binds. It ends when the portal leaves the
/// bus or after [`BIND_WAIT`], so the next bind never waits for good.
pub(crate) async fn bind_in_turn<T>(
    owner_lost: &mut (impl Stream<Item = SessionItem> + Unpin),
    bind: impl Future<Output = Result<T, String>>,
) -> Result<T, BindFailure> {
    bind_within(BIND_WAIT, owner_lost, bind).await
}

async fn bind_within<T>(
    wait: Duration,
    owner_lost: &mut (impl Stream<Item = SessionItem> + Unpin),
    bind: impl Future<Output = Result<T, String>>,
) -> Result<T, BindFailure> {
    let _turn = BIND_TURN.lock().await;
    while_present(wait, owner_lost, bind).await
}

/// How long the portal may take to open or close a session, which no person
/// has to confirm.
const SESSION_WAIT: Duration = Duration::from_secs(10);

/// Wait for an answer of the portal: until it comes, the portal leaves the bus,
/// or `wait` is over. Without this an answer that never comes holds up every
/// later change of a key.
async fn while_present<T>(
    wait: Duration,
    owner_lost: &mut (impl Stream<Item = SessionItem> + Unpin),
    answer: impl Future<Output = Result<T, String>>,
) -> Result<T, BindFailure> {
    let answer = std::pin::pin!(tokio::time::timeout(wait, answer));
    match futures::future::select(owner_lost.next(), answer).await {
        Either::Left(_) => Err(BindFailure::PortalGone),
        Either::Right((Ok(answered), _)) => answered.map_err(BindFailure::Failed),
        Either::Right((Err(_), _)) => Err(BindFailure::Failed(
            "the desktop portal did not answer in time".to_owned(),
        )),
    }
}

/// Start a session. `owner_lost` was subscribed to before.
pub(crate) async fn create_session(
    portal: &GlobalShortcuts,
    owner_lost: &mut (impl Stream<Item = SessionItem> + Unpin),
) -> Result<Session<GlobalShortcuts>, BindFailure> {
    let session = async {
        portal
            .create_session(Default::default())
            .await
            .map_err(|error| format!("could not start a shortcut session: {error}"))
    };
    while_present(SESSION_WAIT, owner_lost, session).await
}

/// Close a session, and wait for it only so long.
pub(crate) async fn close_session(session: &Session<GlobalShortcuts>) {
    match tokio::time::timeout(SESSION_WAIT, session.close()).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => eprintln!("heem: could not close the shortcut session: {error}"),
        Err(_) => eprintln!("heem: the portal did not close the shortcut session in time"),
    }
}

/// The portal's bus name.
pub(crate) const PORTAL_BUS_NAME: &str = "org.freedesktop.portal.Desktop";
const SHORTCUTS_INTERFACE: &str = "org.freedesktop.portal.GlobalShortcuts";
const SESSION_INTERFACE: &str = "org.freedesktop.portal.Session";

/// What the stream of the listener carries: an event of the session's
/// shortcuts, or a reason the session no longer counts.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SessionItem {
    Event(PortalEvent),
    /// The session was closed.
    Closed,
    /// The portal left the bus: no release will come.
    OwnerLost,
    /// A message could not be read.
    Failed,
}

/// Hold the microphone open while a push-to-talk shortcut is active. `keys`
/// are the keys asked for. Other shortcuts are ignored, and so are events of
/// an older registration (`generation`).
pub fn on_portal_event(
    control: &ListeningControl,
    generation: u64,
    keys: &[String],
    event: PortalEvent,
) {
    if let Some(key) = keys
        .iter()
        .find(|key| push_to_talk_id(key) == event.shortcut_id)
    {
        control.push_to_talk(generation, key, event.held);
    }
}

/// A signal of the portal as an item of the session at `session_path`: an
/// Activated or Deactivated of the GlobalShortcuts interface for this session,
/// or the Closed of this session. Any other message is `None`.
pub(crate) fn session_item(message: &zbus::Message, session_path: &str) -> Option<SessionItem> {
    let header = message.header();
    let interface = header.interface()?.as_str();
    let member = header.member()?.as_str();
    if interface == SESSION_INTERFACE {
        let own_path = header
            .path()
            .is_some_and(|path| path.as_str() == session_path);
        return (member == "Closed" && own_path).then_some(SessionItem::Closed);
    }
    if interface != SHORTCUTS_INTERFACE {
        return None;
    }
    let body = message.body();
    let (held, session, shortcut_id, activation_token) = match member {
        "Activated" => {
            let signal: Activated = body.deserialize().ok()?;
            let activation_token = signal
                .options()
                .get("activation_token")
                .and_then(|token| token.downcast_ref::<&str>().ok())
                .map(str::to_owned);
            (
                true,
                signal.session_handle().to_string(),
                signal.shortcut_id().to_owned(),
                activation_token,
            )
        }
        "Deactivated" => {
            let signal: Deactivated = body.deserialize().ok()?;
            (
                false,
                signal.session_handle().to_string(),
                signal.shortcut_id().to_owned(),
                None,
            )
        }
        _ => return None,
    };
    (session == session_path).then_some(SessionItem::Event(PortalEvent {
        shortcut_id,
        held,
        activation_token,
    }))
}

/// Follow the items of a session, in order, and apply its events. Returns at
/// the first end of the session (closed, the portal gone, a message that could
/// not be read) or when the stream ends. Then no release may come, so the keys
/// held no longer count.
pub(super) async fn follow_session(
    mut items: impl Stream<Item = SessionItem> + Unpin,
    control: &ListeningControl,
    generation: u64,
    keys: &[String],
) {
    while let Some(item) = items.next().await {
        match item {
            SessionItem::Event(event) => on_portal_event(control, generation, keys, event),
            SessionItem::Closed | SessionItem::OwnerLost | SessionItem::Failed => break,
        }
    }
    control.clear_held(generation);
}

/// Whether the session is a Wayland one: the session type says so, or, when it
/// says nothing, a Wayland display is set.
pub fn is_wayland_session(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    match session_type {
        Some(session_type) if !session_type.is_empty() => {
            session_type.eq_ignore_ascii_case("wayland")
        }
        _ => wayland_display.is_some_and(|display| !display.is_empty()),
    }
}

/// The key as the shortcuts specification of the desktop writes it: our text
/// (`Control+Shift+Space`) becomes `CTRL+SHIFT+space`. The modifiers are CTRL,
/// ALT, SHIFT and LOGO, the key is an xkb keysym name.
pub fn xdg_trigger(key: &str) -> Result<String, String> {
    let (mut ctrl, mut alt, mut shift, mut logo) = (false, false, false, false);
    let mut keysym: Option<String> = None;
    for part in key.split('+').map(str::trim) {
        match part.to_ascii_lowercase().as_str() {
            "control" | "ctrl" | "commandorcontrol" | "cmdorctrl" | "commandorctrl" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "super" | "meta" | "command" | "cmd" => logo = true,
            _ => {
                if keysym.replace(keysym_name(part)?).is_some() {
                    return Err(format!("{key} has more than one key"));
                }
            }
        }
    }
    let keysym = keysym.ok_or_else(|| format!("{key} has no key"))?;
    let mut trigger = Vec::new();
    for (held, name) in [
        (ctrl, "CTRL"),
        (alt, "ALT"),
        (shift, "SHIFT"),
        (logo, "LOGO"),
    ] {
        if held {
            trigger.push(name.to_owned());
        }
    }
    trigger.push(keysym);
    Ok(trigger.join("+"))
}

/// The xkb keysym name of a key as Tauri names it.
fn keysym_name(name: &str) -> Result<String, String> {
    let fixed = match name {
        "Space" => "space",
        "Enter" => "Return",
        "Escape" | "Esc" => "Escape",
        "Tab" => "Tab",
        "Backspace" => "BackSpace",
        "Delete" => "Delete",
        "Insert" => "Insert",
        "Home" => "Home",
        "End" => "End",
        "PageUp" => "Page_Up",
        "PageDown" => "Page_Down",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        _ => "",
    };
    if !fixed.is_empty() {
        return Ok(fixed.to_owned());
    }
    let is_function_key = name.strip_prefix('F').is_some_and(|number| {
        number
            .parse::<u8>()
            .is_ok_and(|number| (1..=24).contains(&number))
    });
    if is_function_key {
        return Ok(name.to_owned());
    }
    let single = name
        .strip_prefix("Key")
        .or_else(|| name.strip_prefix("Digit"))
        .unwrap_or(name);
    let mut chars = single.chars();
    match (chars.next(), chars.next()) {
        (Some(letter), None) if letter.is_ascii_alphanumeric() => {
            Ok(letter.to_ascii_lowercase().to_string())
        }
        _ => Err(format!("{name} is not a key the desktop portal knows")),
    }
}

/// A session with the portal and the task that listens to it.
struct OpenSession {
    session: Arc<Session<GlobalShortcuts>>,
    listener: JoinHandle<()>,
}

impl OpenSession {
    async fn close(self) {
        self.listener.abort();
        close_session(&self.session).await;
    }
}

/// The push-to-talk keys held in a portal session.
#[derive(Default)]
pub struct PortalKeys {
    open: Mutex<Option<OpenSession>>,
}

impl PortalKeys {
    /// Make `keys` the push-to-talk keys: the old session is closed, a new one
    /// is opened and one shortcut asked for per key. An empty list leaves no
    /// session. A key that cannot be written for the portal is an error, and
    /// then nothing changes: the old session stays. When the portal fails, no
    /// key is held and the error comes back. The keys the portal did not
    /// register, and the keys it reports for the others, come back. `None`
    /// says a newer registration took over (`generation` is no longer the
    /// current one): nothing was changed.
    pub async fn bind(
        &self,
        control: &ListeningControl,
        generation: u64,
        keys: &[String],
    ) -> Result<Option<BindOutcome>, String> {
        let triggers = keys
            .iter()
            .map(|key| xdg_trigger(key))
            .collect::<Result<Vec<_>, _>>()?;
        let mut open = self.open.lock().await;
        if control.generation() != generation {
            return Ok(None);
        }
        if let Some(old) = open.take() {
            old.close().await;
        }
        if triggers.is_empty() {
            return Ok(Some(BindOutcome::default()));
        }
        let (session, outcome) = open_session(control, generation, keys, &triggers).await?;
        if control.generation() != generation {
            session.close().await;
            return Ok(None);
        }
        *open = Some(session);
        Ok(Some(outcome))
    }
}

/// What the portal made of the keys asked for.
#[derive(Debug, Default)]
pub struct BindOutcome {
    /// Keys the portal left out of its answer.
    pub unregistered: Vec<String>,
    /// For a key the portal registered: the key as the desktop describes it.
    pub system_keys: BTreeMap<String, String>,
}

/// Every signal of the portal on the session bus, in the order they arrive:
/// one stream, so a press cannot be applied after the close that came before
/// it. The subscription is made when this returns.
pub(crate) async fn portal_signals(
    connection: &zbus::Connection,
) -> Result<zbus::MessageStream, String> {
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(PORTAL_BUS_NAME)
        .build()
        .map_err(|error| error.to_string())?;
    zbus::MessageStream::for_match_rule(rule, connection, None)
        .await
        .map_err(|error| error.to_string())
}

/// Told when the portal leaves the bus (its name has no owner any more). The
/// subscription is made when this returns.
pub(crate) async fn owner_loss_items(
    connection: &zbus::Connection,
) -> Result<impl Stream<Item = SessionItem> + Unpin + use<>, String> {
    let bus = zbus::fdo::DBusProxy::new(connection)
        .await
        .map_err(|error| error.to_string())?;
    let changes = bus
        .receive_name_owner_changed_with_args(&[(0, PORTAL_BUS_NAME)])
        .await
        .map_err(|error| error.to_string())?;
    Ok(changes
        .filter_map(|change| {
            std::future::ready(match change.args() {
                Ok(args) => args.new_owner().is_none().then_some(SessionItem::OwnerLost),
                Err(_) => Some(SessionItem::Failed),
            })
        })
        .boxed())
}

/// The object path of a session.
pub(crate) fn session_path(session: &Session<GlobalShortcuts>) -> Result<OwnedObjectPath, String> {
    let context = Context::new(wire::LE, 0);
    let bytes = wire::to_bytes(context, session).map_err(|error| error.to_string())?;
    bytes
        .deserialize::<OwnedObjectPath>()
        .map(|(path, _)| path)
        .map_err(|error| error.to_string())
}

/// Create a session, ask for one shortcut per key and listen to them. Also
/// returns what the portal made of the keys.
async fn open_session(
    control: &ListeningControl,
    generation: u64,
    keys: &[String],
    triggers: &[String],
) -> Result<(OpenSession, BindOutcome), String> {
    let connection = zbus::Connection::session()
        .await
        .map_err(|error| format!("no session bus: {error}"))?;
    // An app outside a sandbox has to tell the portal who it is.
    match AppID::from_str(APP_ID) {
        Ok(app_id) => {
            if let Err(error) =
                ashpd::register_host_app_with_connection(connection.clone(), app_id).await
            {
                eprintln!("heem: could not register the app with the portal: {error}");
            }
        }
        Err(error) => eprintln!("heem: bad app id {APP_ID}: {error}"),
    }
    let portal = GlobalShortcuts::with_connection(connection.clone())
        .await
        .map_err(|error| format!("no global shortcuts portal: {error}"))?;
    let mut owner_lost = owner_loss_items(&connection).await?;
    let session = create_session(&portal, &mut owner_lost)
        .await
        .map_err(|error| error.to_string())?;
    // Both subscriptions are made before the keys are asked for. When one
    // cannot be made, the registration fails: a key could be held with no
    // way to hear its release, the end of the session or the portal leaving.
    let watches = async {
        let path = session_path(&session)?;
        let signals = portal_signals(&connection).await?;
        // The bus cannot match a well-known sender on our side, so only
        // signals sent by the portal's own unique name count.
        let portal_owner = zbus::fdo::DBusProxy::new(&connection)
            .await
            .map_err(|error| error.to_string())?
            .get_name_owner(
                PORTAL_BUS_NAME
                    .try_into()
                    .map_err(|error| format!("{error}"))?,
            )
            .await
            .map_err(|error| error.to_string())?
            .to_string();
        Ok::<_, String>((path, signals, portal_owner))
    }
    .await;
    let (path, signals, portal_owner) = match watches {
        Ok(watches) => watches,
        Err(error) => {
            close_session(&session).await;
            return Err(format!("could not watch the shortcut session: {error}"));
        }
    };
    let shortcuts = keys
        .iter()
        .zip(triggers)
        .map(|(key, trigger)| {
            NewShortcut::new(push_to_talk_id(key), "Push to talk")
                .preferred_trigger(trigger.as_str())
        })
        .collect::<Vec<_>>();
    let bind = async {
        portal
            .bind_shortcuts(&session, &shortcuts, None, Default::default())
            .await
            .map_err(|error| error.to_string())
            .and_then(|request| request.response().map_err(|error| error.to_string()))
    };
    let bound = match bind_in_turn(&mut owner_lost, bind).await {
        Ok(bound) if !bound.shortcuts().is_empty() => bound,
        Ok(_) => {
            close_session(&session).await;
            return Err("the desktop did not accept the push-to-talk key".to_owned());
        }
        Err(error) => {
            close_session(&session).await;
            return Err(format!("the desktop refused the push-to-talk key: {error}"));
        }
    };
    // A requested id the portal left out is not registered.
    let mut outcome = BindOutcome::default();
    for key in keys {
        let id = push_to_talk_id(key);
        match bound
            .shortcuts()
            .iter()
            .find(|shortcut| shortcut.id() == id)
        {
            None => outcome.unregistered.push(key.clone()),
            Some(shortcut) if !shortcut.trigger_description().is_empty() => {
                outcome
                    .system_keys
                    .insert(key.clone(), shortcut.trigger_description().to_owned());
            }
            Some(_) => {}
        }
    }
    drop(bound);
    let (control, keys) = (control.clone(), keys.to_vec());
    let session_path = path.to_string();
    let listener = tauri::async_runtime::spawn(async move {
        // The session's signals in bus order (one stream, so nothing is
        // applied after the close that came before it), and the portal
        // leaving the bus, which counts first.
        let session_items = signals
            .filter_map(move |message| {
                std::future::ready(match message {
                    Ok(message)
                        if message.header().sender().map(|sender| sender.as_str())
                            != Some(portal_owner.as_str()) =>
                    {
                        None
                    }
                    Ok(message) => session_item(&message, &session_path),
                    Err(_) => Some(SessionItem::Failed),
                })
            })
            .boxed();
        let items =
            futures::stream::select_with_strategy(owner_lost, session_items, |_: &mut ()| {
                PollNext::Left
            });
        follow_session(items, &control, generation, &keys).await;
    });
    Ok((
        OpenSession {
            session: Arc::new(session),
            listener,
        },
        outcome,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_bind_ends_when_the_portal_goes_or_takes_too_long() {
        let hangs = || std::future::pending::<Result<(), String>>();
        let mut gone = futures::stream::iter([SessionItem::OwnerLost]);
        let bound = bind_in_turn(&mut gone, hangs()).await;
        assert_eq!(bound, Err(BindFailure::PortalGone));

        // Both let the next one have its turn.
        let mut stays = futures::stream::pending::<SessionItem>();
        let bound = bind_within(Duration::from_millis(20), &mut stays, hangs()).await;
        assert!(matches!(bound, Err(BindFailure::Failed(_))));
        let bound = bind_in_turn(&mut stays, async { Ok(7) }).await;
        assert_eq!(bound, Ok(7));
    }

    #[test]
    fn a_tauri_key_becomes_a_portal_trigger() {
        assert_eq!(
            xdg_trigger("Control+Shift+Space").unwrap(),
            "CTRL+SHIFT+space"
        );
        assert_eq!(xdg_trigger("Control+Alt+KeyH").unwrap(), "CTRL+ALT+h");
        assert_eq!(xdg_trigger("Super+F5").unwrap(), "LOGO+F5");
        assert_eq!(xdg_trigger("Alt+Digit1").unwrap(), "ALT+1");
        assert_eq!(xdg_trigger("Shift+ArrowUp").unwrap(), "SHIFT+Up");
    }

    #[test]
    fn a_key_the_portal_does_not_know_is_refused() {
        assert!(xdg_trigger("Control+Banana").is_err());
        assert!(xdg_trigger("Control+Shift").is_err());
        assert!(xdg_trigger("Control+A+B").is_err());
    }

    #[tokio::test]
    async fn the_launcher_key_waits_until_the_bind_is_over() {
        let gate = BindGate::new();
        gate.wait().await;
        let guard = gate.begin();
        // Still shut after a while: there is no time limit.
        let waited = tokio::time::timeout(Duration::from_millis(200), gate.wait()).await;
        assert!(waited.is_err());
        // Dropping the guard (also on a panic or a cancel) opens it.
        drop(guard);
        tokio::time::timeout(Duration::from_secs(5), gate.wait())
            .await
            .unwrap();
    }

    #[test]
    fn a_shortcut_id_comes_from_its_key() {
        assert_eq!(
            push_to_talk_id("Control+Shift+Space"),
            "push-to-talk:Control-Shift-Space"
        );
    }

    #[test]
    fn the_session_type_picks_wayland() {
        assert!(is_wayland_session(Some("wayland"), None));
        assert!(!is_wayland_session(Some("x11"), Some("wayland-0")));
        assert!(is_wayland_session(None, Some("wayland-0")));
        assert!(!is_wayland_session(None, None));
    }

    /// A real portal session, with no key asked for (that would open a
    /// dialog): the session is made and its shortcuts listed.
    #[tokio::test]
    #[ignore = "needs a Wayland session with the GlobalShortcuts portal and app.heem.client.desktop installed"]
    async fn real_portal_session_lists_its_shortcuts() {
        let connection = zbus::Connection::session().await.unwrap();
        // Needs the app's desktop file installed; without it the portal says
        // so below.
        let registered = ashpd::register_host_app_with_connection(
            connection.clone(),
            AppID::from_str(APP_ID).unwrap(),
        )
        .await;
        eprintln!("registered with the portal: {registered:?}");
        let portal = GlobalShortcuts::with_connection(connection).await.unwrap();
        let session = portal.create_session(Default::default()).await.unwrap();
        let listed = portal
            .list_shortcuts(&session, Default::default())
            .await
            .unwrap()
            .response()
            .unwrap();
        assert!(listed.shortcuts().is_empty(), "nothing was bound");
        session.close().await.unwrap();
    }
}
