//! Push-to-talk through the GlobalShortcuts portal, for Wayland sessions
//! (KDE, GNOME 48 and later, Hyprland), where an app cannot take a global key
//! itself. The desktop may show its own dialog where the person confirms the
//! key.

use std::str::FromStr;

use ashpd::desktop::Session;
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::{AppID, zbus};
use futures::StreamExt;
use futures::lock::Mutex;
use tauri::async_runtime::JoinHandle;

use super::ListeningControl;

/// The one shortcut this app asks the portal for.
const PUSH_TO_TALK_ID: &str = "push-to-talk";

/// The app id the portal knows this app by (`identifier` in `tauri.conf.json`).
const APP_ID: &str = "app.heem.client";

/// What the portal tells about the shortcut.
#[derive(Debug, PartialEq, Eq)]
pub enum PortalEvent {
    Activated { shortcut_id: String },
    Deactivated { shortcut_id: String },
}

/// Hold the microphone open while the push-to-talk shortcut is active. Other
/// shortcuts are ignored.
pub fn on_portal_event(control: &ListeningControl, event: PortalEvent) {
    match event {
        PortalEvent::Activated { shortcut_id } if shortcut_id == PUSH_TO_TALK_ID => {
            control.push_to_talk(true);
        }
        PortalEvent::Deactivated { shortcut_id } if shortcut_id == PUSH_TO_TALK_ID => {
            control.push_to_talk(false);
        }
        _ => {}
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
    session: Session<GlobalShortcuts>,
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

/// The push-to-talk key held in a portal session.
#[derive(Default)]
pub struct PortalKeys {
    open: Mutex<Option<(String, OpenSession)>>,
}

impl PortalKeys {
    /// Make `key` the push-to-talk key: the old session is closed, a new one is
    /// opened and the key asked for. When that fails, the old key is asked for
    /// again and the error comes back.
    pub async fn bind(&self, control: &ListeningControl, key: &str) -> Result<(), String> {
        let trigger = xdg_trigger(key)?;
        let mut open = self.open.lock().await;
        let old_key = open.as_ref().map(|(old_key, _)| old_key.clone());
        if let Some((_, old)) = open.take() {
            old.close().await;
        }
        // A key held down at the change no longer counts.
        control.push_to_talk(false);
        match open_session(control, &trigger).await {
            Ok(session) => {
                *open = Some((key.to_owned(), session));
                Ok(())
            }
            Err(error) => {
                if let Some(old_key) = old_key
                    && let Ok(old_trigger) = xdg_trigger(&old_key)
                    && let Ok(session) = open_session(control, &old_trigger).await
                {
                    *open = Some((old_key, session));
                }
                Err(error)
            }
        }
    }

    /// Close the session: no push-to-talk key.
    pub async fn clear(&self, control: &ListeningControl) {
        if let Some((_, old)) = self.open.lock().await.take() {
            old.close().await;
        }
        control.push_to_talk(false);
    }
}

/// Create a session, ask for the one shortcut and listen to it.
async fn open_session(control: &ListeningControl, trigger: &str) -> Result<OpenSession, String> {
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
        .map(|signal| PortalEvent::Activated {
            shortcut_id: signal.shortcut_id().to_owned(),
        });
    let deactivated = portal
        .receive_deactivated()
        .await
        .map_err(|error| error.to_string())?
        .map(|signal| PortalEvent::Deactivated {
            shortcut_id: signal.shortcut_id().to_owned(),
        });
    let shortcut = NewShortcut::new(PUSH_TO_TALK_ID, "Push to talk").preferred_trigger(trigger);
    let bound = match portal
        .bind_shortcuts(&session, &[shortcut], None, Default::default())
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
    drop(bound);
    let control = control.clone();
    let mut events = Box::pin(futures::stream::select(activated, deactivated));
    let listener = tauri::async_runtime::spawn(async move {
        while let Some(event) = events.next().await {
            on_portal_event(&control, event);
        }
    });
    Ok(OpenSession { session, listener })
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
