//! The launcher's open key on Wayland. The Tauri global-shortcut plugin only
//! works on X11, so here the key is asked of the GlobalShortcuts portal, in a
//! session of its own: push-to-talk closes and opens its session whenever its
//! keys change, and that must not take the launcher key with it. A press does
//! what the plugin's key does: it toggles the launcher
//! ([`crate::launcher::bring_launcher_forward`]). See `desktop.md`, "Linux
//! desktops". Where the portal is missing or refuses, the failure is logged and
//! the person binds a command in the desktop's own settings.

use std::str::FromStr;
use std::time::Duration;

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::{AppID, zbus};
use futures::stream::PollNext;
use futures::{Stream, StreamExt};
use tauri::AppHandle;

use crate::launcher::{LAUNCHER_OPEN_KEY, bring_launcher_forward_with};
use crate::listening::desktop_file;
use crate::listening::portal::{
    APP_ID, PORTAL_BUS_NAME, STARTUP_BIND, SessionItem, is_wayland_session, owner_loss_items,
    portal_signals, session_item, session_path, xdg_trigger,
};

/// The id of the launcher's shortcut in its portal session.
const SHORTCUT_ID: &str = "launcher-open";

/// What the desktop shows the person next to the key.
const SHORTCUT_DESCRIPTION: &str = "Open the launcher";

/// Ask the portal for the launcher key when this is a Wayland session; on X11
/// the plugin has it. Runs in the background: the portal may show a dialog and
/// wait for the person.
pub fn start(app: &AppHandle) {
    if !is_wayland_session(
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
        std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
    ) {
        return;
    }
    // The portal knows the app by its desktop file. Listening writes it too, but
    // only when there is a voice (a microphone and a speaker), so it is made sure
    // of here. It is written once and never overwritten.
    desktop_file::write_in_app();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // After push-to-talk's first bind: two binds at once lose the first
        // one on GNOME. Waits until that bind has completed, failed or been
        // cancelled (decision 1792).
        STARTUP_BIND.wait().await;
        let mut attempts_left = RESTART_ATTEMPTS;
        let mut was_bound = false;
        loop {
            match run(&app).await {
                Ok(()) => {
                    // The session ended (closed, the portal restarted): start again.
                    was_bound = true;
                    attempts_left = RESTART_ATTEMPTS;
                }
                Err(error) => {
                    eprintln!("heem: the launcher key is not registered with the portal: {error}");
                    // A first failure is final (no portal, key refused); after
                    // a working session the portal may still be coming back.
                    attempts_left -= 1;
                    if !was_bound || attempts_left == 0 {
                        return;
                    }
                }
            }
            tokio::time::sleep(RESTART_DELAY).await;
        }
    });
}

/// The wait before the launcher key's session is started again.
const RESTART_DELAY: Duration = Duration::from_secs(5);

/// How many times in a row a restart may fail before it is given up.
const RESTART_ATTEMPTS: u32 = 5;

/// How many times registering the app with the portal is tried.
const REGISTER_ATTEMPTS: u32 = 10;

/// The wait between two tries to register the app with the portal.
const REGISTER_DELAY: Duration = Duration::from_millis(300);

/// Open the session, ask for the key and toggle the launcher on each press,
/// until the session ends.
async fn run(app: &AppHandle) -> Result<(), String> {
    let trigger = xdg_trigger(LAUNCHER_OPEN_KEY)?;
    let connection = zbus::Connection::session()
        .await
        .map_err(|error| format!("no session bus: {error}"))?;
    // An app outside a sandbox has to tell the portal who it is.
    let app_id =
        AppID::from_str(APP_ID).map_err(|error| format!("bad app id {APP_ID}: {error}"))?;
    // The desktop file was written moments ago and the portal only knows it once
    // its file monitor has fired, so a refusal is tried again a few times.
    for attempt in 1..=REGISTER_ATTEMPTS {
        match ashpd::register_host_app_with_connection(connection.clone(), app_id.clone()).await {
            Ok(()) => break,
            Err(error) if attempt == REGISTER_ATTEMPTS => {
                eprintln!("heem: could not register the app with the portal: {error}");
            }
            Err(_) => tokio::time::sleep(REGISTER_DELAY).await,
        }
    }
    let portal = GlobalShortcuts::with_connection(connection.clone())
        .await
        .map_err(|error| format!("no global shortcuts portal: {error}"))?;
    let session = portal
        .create_session(Default::default())
        .await
        .map_err(|error| format!("could not start a shortcut session: {error}"))?;
    // Any failure from here on closes the session again.
    let ready = async {
        // Listened to before the key is asked for, so no press is missed.
        let path = session_path(&session)?.to_string();
        let signals = portal_signals(&connection).await?;
        let owner_lost = owner_loss_items(&connection).await?;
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
        let shortcut =
            NewShortcut::new(SHORTCUT_ID, SHORTCUT_DESCRIPTION).preferred_trigger(trigger.as_str());
        let bound = portal
            .bind_shortcuts(&session, &[shortcut], None, Default::default())
            .await
            .map_err(|error| error.to_string())?
            .response()
            .map_err(|error| error.to_string())?;
        if !bound
            .shortcuts()
            .iter()
            .any(|shortcut| shortcut.id() == SHORTCUT_ID)
        {
            return Err("the desktop did not accept the launcher key".to_owned());
        }
        drop(bound);

        // Only signals sent by the portal's own unique name count.
        let session_items = signals
            .filter_map(move |message| {
                std::future::ready(match message {
                    Ok(message)
                        if message.header().sender().map(|sender| sender.as_str())
                            != Some(portal_owner.as_str()) =>
                    {
                        None
                    }
                    Ok(message) => session_item(&message, &path),
                    Err(_) => Some(SessionItem::Failed),
                })
            })
            .boxed();
        Ok::<_, String>(futures::stream::select_with_strategy(
            owner_lost,
            session_items,
            |_: &mut ()| PollNext::Left,
        ))
    }
    .await;
    let items = match ready {
        Ok(items) => items,
        Err(error) => {
            let _ = session.close().await;
            return Err(error);
        }
    };
    follow_launcher_key(items, |activation_token| {
        eprintln!("heem: launcher key pressed (portal)");
        bring_launcher_forward_with(app, activation_token);
    })
    .await;
    let _ = session.close().await;
    Ok(())
}

/// Call `on_press` for each press of the launcher's shortcut, with the press's
/// activation token, until the session ends (closed, the portal gone, a message
/// that could not be read).
async fn follow_launcher_key(
    mut items: impl Stream<Item = SessionItem> + Unpin,
    mut on_press: impl FnMut(Option<&str>),
) {
    while let Some(item) = items.next().await {
        match item {
            SessionItem::Event(event) if event.shortcut_id == SHORTCUT_ID && event.held => {
                on_press(event.activation_token.as_deref());
            }
            SessionItem::Event(_) => {}
            SessionItem::Closed | SessionItem::OwnerLost | SessionItem::Failed => {
                eprintln!("heem: the launcher key's portal session ended");
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listening::portal::PortalEvent;

    fn event(shortcut_id: &str, held: bool) -> SessionItem {
        SessionItem::Event(PortalEvent {
            shortcut_id: shortcut_id.to_owned(),
            held,
            activation_token: Some("token-1".to_owned()),
        })
    }

    #[test]
    fn the_launcher_key_is_a_portal_trigger() {
        assert_eq!(xdg_trigger(LAUNCHER_OPEN_KEY).unwrap(), "CTRL+space");
    }

    #[tokio::test]
    async fn only_a_press_of_the_launcher_shortcut_toggles_it() {
        let items = futures::stream::iter(vec![
            event(SHORTCUT_ID, true),
            event(SHORTCUT_ID, false),
            event("push-to-talk:F9", true),
            event(SHORTCUT_ID, true),
            SessionItem::Closed,
            event(SHORTCUT_ID, true),
        ]);
        let mut tokens = Vec::new();
        follow_launcher_key(items, |token| tokens.push(token.map(str::to_owned))).await;
        assert_eq!(tokens, vec![Some("token-1".to_owned()); 2]);
    }
}
