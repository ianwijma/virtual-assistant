//! Push-to-talk through the GlobalShortcuts portal, for Wayland sessions
//! (KDE, GNOME 48 and later, Hyprland), where an app cannot take a global key
//! itself. The desktop may show its own dialog where the person confirms the
//! key.

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Arc;

use ashpd::desktop::Session;
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::{AppID, zbus};
use futures::StreamExt;
use futures::lock::Mutex;
use tauri::async_runtime::JoinHandle;

use super::ListeningControl;

/// The id of the shortcut the portal is asked for, for `key`: it comes from
/// the key's own text, so removing another key never gives it a new id
/// (`Control+Shift+Space` becomes `push-to-talk:Control-Shift-Space`).
fn push_to_talk_id(key: &str) -> String {
    let text: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("push-to-talk:{text}")
}

/// The app id the portal knows this app by (`identifier` in `tauri.conf.json`).
const APP_ID: &str = "app.heem.client";

/// What the portal tells about a shortcut: pressed or let go, and when.
#[derive(Debug, PartialEq, Eq)]
pub struct PortalEvent {
    pub shortcut_id: String,
    pub held: bool,
    /// The portal's own timestamp, in microseconds.
    pub timestamp: u64,
}

/// Keeps the order of the portal's events. Activated and deactivated signals
/// come in two streams that can interleave, so an event older than the last
/// one handled for the same shortcut is ignored.
#[derive(Default)]
pub struct EventOrder {
    last_timestamp: HashMap<String, u64>,
}

impl EventOrder {
    /// Whether the event is to be handled: it is not older than the last one
    /// of its shortcut.
    pub fn accepts(&mut self, shortcut_id: &str, timestamp: u64) -> bool {
        match self.last_timestamp.get(shortcut_id) {
            Some(&last) if timestamp < last => false,
            _ => {
                self.last_timestamp
                    .insert(shortcut_id.to_owned(), timestamp);
                true
            }
        }
    }
}

/// Hold the microphone open while a push-to-talk shortcut is active. `keys`
/// are the keys asked for. Other shortcuts are ignored, and so are events of
/// an older registration (`generation`).
pub fn on_portal_event(
    control: &ListeningControl,
    generation: u64,
    keys: &[String],
    order: &mut EventOrder,
    event: PortalEvent,
) {
    if let Some(key) = keys
        .iter()
        .find(|key| push_to_talk_id(key) == event.shortcut_id)
        && order.accepts(&event.shortcut_id, event.timestamp)
    {
        control.push_to_talk(generation, key, event.held);
    }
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
        if let Err(error) = self.session.close().await {
            eprintln!("heem: could not close the shortcut session: {error}");
        }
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
    /// register come back in the list.
    pub async fn bind(
        &self,
        control: &ListeningControl,
        generation: u64,
        keys: &[String],
    ) -> Result<Vec<String>, String> {
        let triggers = keys
            .iter()
            .map(|key| xdg_trigger(key))
            .collect::<Result<Vec<_>, _>>()?;
        let mut open = self.open.lock().await;
        if let Some(old) = open.take() {
            old.close().await;
        }
        if triggers.is_empty() {
            return Ok(Vec::new());
        }
        let (session, unregistered) = open_session(control, generation, keys, &triggers).await?;
        *open = Some(session);
        Ok(unregistered)
    }
}

/// Create a session, ask for one shortcut per key and listen to them. Also
/// returns the keys the portal left out of its answer.
async fn open_session(
    control: &ListeningControl,
    generation: u64,
    keys: &[String],
    triggers: &[String],
) -> Result<(OpenSession, Vec<String>), String> {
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
    let portal = GlobalShortcuts::with_connection(connection)
        .await
        .map_err(|error| format!("no global shortcuts portal: {error}"))?;
    let session = portal
        .create_session(Default::default())
        .await
        .map_err(|error| format!("could not start a shortcut session: {error}"))?;
    let activated = portal
        .receive_activated()
        .await
        .map_err(|error| error.to_string())?
        .map(|signal| {
            Some(PortalEvent {
                shortcut_id: signal.shortcut_id().to_owned(),
                held: true,
                timestamp: signal.timestamp().as_micros() as u64,
            })
        });
    let deactivated = portal
        .receive_deactivated()
        .await
        .map_err(|error| error.to_string())?
        .map(|signal| {
            Some(PortalEvent {
                shortcut_id: signal.shortcut_id().to_owned(),
                held: false,
                timestamp: signal.timestamp().as_micros() as u64,
            })
        });
    let shortcuts = keys
        .iter()
        .zip(triggers)
        .map(|(key, trigger)| {
            NewShortcut::new(push_to_talk_id(key), "Push to talk")
                .preferred_trigger(trigger.as_str())
        })
        .collect::<Vec<_>>();
    let bound = match portal
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await
        .map_err(|error| error.to_string())
        .and_then(|request| request.response().map_err(|error| error.to_string()))
    {
        Ok(bound) if !bound.shortcuts().is_empty() => bound,
        Ok(_) => {
            let _ = session.close().await;
            return Err("the desktop did not accept the push-to-talk key".to_owned());
        }
        Err(error) => {
            let _ = session.close().await;
            return Err(format!("the desktop refused the push-to-talk key: {error}"));
        }
    };
    // A requested id the portal left out is not registered.
    let unregistered = keys
        .iter()
        .filter(|key| {
            let id = push_to_talk_id(key);
            !bound.shortcuts().iter().any(|shortcut| shortcut.id() == id)
        })
        .cloned()
        .collect();
    drop(bound);
    let (control, keys) = (control.clone(), keys.to_vec());
    let session = Arc::new(session);
    let watched = session.clone();
    let listener = tauri::async_runtime::spawn(async move {
        // `None` says the session was closed.
        let closed = match watched.receive_closed().await {
            Ok(closed) => closed.map(|_| None).boxed(),
            Err(error) => {
                eprintln!("heem: could not watch the shortcut session: {error}");
                futures::stream::empty().boxed()
            }
        };
        let mut events =
            futures::stream::select(futures::stream::select(activated, deactivated), closed)
                .boxed();
        let mut order = EventOrder::default();
        while let Some(Some(event)) = events.next().await {
            on_portal_event(&control, generation, &keys, &mut order, event);
        }
        // The session closed or its streams ended: a release may never come.
        control.clear_held(generation);
    });
    Ok((OpenSession { session, listener }, unregistered))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn events_in_the_wrong_order_do_not_leave_a_key_held() {
        // Arrival order: press A (1), release B (3), press B (2), release A (4).
        let events = [
            ("a", true, 1),
            ("b", false, 3),
            ("b", true, 2),
            ("a", false, 4),
        ];
        let mut order = EventOrder::default();
        let mut held = std::collections::HashSet::new();
        for (id, pressed, timestamp) in events {
            if order.accepts(id, timestamp) {
                if pressed {
                    held.insert(id);
                } else {
                    held.remove(id);
                }
            }
        }
        assert!(held.is_empty());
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
