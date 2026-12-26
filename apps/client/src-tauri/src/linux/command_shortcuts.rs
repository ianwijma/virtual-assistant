//! The command keys on Wayland (`crate::command_keys`). The Tauri
//! global-shortcut plugin only works on X11, so here the keys are asked of the
//! GlobalShortcuts portal, all in one session. Push-to-talk has a session of
//! its own: it closes and opens it whenever its keys change, and that must not
//! take the command keys with it. See `desktop.md`, "Linux desktops". Where the
//! portal is missing or refuses, the failure is logged, the settings say so,
//! and the person binds a command in the desktop's own settings.

use std::future::Future;
use std::str::FromStr;
use std::time::Duration;

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::{AppID, zbus};
use futures::future::{Either, select};
use futures::lock::Mutex;
use futures::stream::PollNext;
use futures::{Stream, StreamExt};
use tauri::AppHandle;
use tauri::async_runtime::JoinHandle;
use tokio::sync::watch;

use crate::command_keys::{
    KeyCommand, KeyRegistration, forget_down, pressed, released, set_registration,
};
use crate::listening::desktop_file;
use crate::listening::portal::{
    APP_ID, BindFailure, PORTAL_BUS_NAME, STARTUP_BIND, SessionItem, bind_in_turn,
    is_wayland_session, owner_loss_items, portal_signals, session_item, session_path, xdg_trigger,
};

/// The keys asked for.
type AskedKeys = Vec<(KeyCommand, String)>;

/// The id of a command's shortcut in the portal session. It has the key in it:
/// a desktop remembers the key it gave to an id, and would keep the old one
/// after a change.
fn shortcut_id(command: KeyCommand, key: &str) -> String {
    let key: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("{}:{key}", command.name())
}

/// The command keys held in a portal session.
#[derive(Default)]
pub struct PortalCommands {
    running: Mutex<Option<Running>>,
}

/// The task that keeps the session, and the way to stop it.
struct Running {
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl PortalCommands {
    /// On a Wayland session; on X11 the plugin has the keys.
    pub fn if_wayland() -> Option<Self> {
        is_wayland_session(
            std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
            std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
        )
        .then(Self::default)
    }

    /// Make `keys` the command keys: the session before is closed first. It
    /// returns before the new ones are bound, since the portal may show a
    /// dialog; the outcome comes through [`set_registration`].
    pub async fn take(&self, app: &AppHandle, keys: AskedKeys) {
        let mut running = self.running.lock().await;
        if let Some(old) = running.take() {
            old.stop.send_replace(true);
            let _ = old.task.await;
        }
        if keys.is_empty() {
            return;
        }
        // The portal knows the app by its desktop file. Listening writes it too,
        // but only when there is a voice, so it is made sure of here.
        desktop_file::write_in_app();
        let (stop, mut stopped) = watch::channel(false);
        let app = app.clone();
        let task = tauri::async_runtime::spawn(async move {
            // After push-to-talk's first bind (decision 1792).
            if unless_stopped(&mut stopped, STARTUP_BIND.wait())
                .await
                .is_some()
            {
                keep_bound(&app, &keys, &mut stopped).await;
            }
        });
        *running = Some(Running { stop, task });
    }
}

/// What `work` gives, or None when it was stopped first.
async fn unless_stopped<T>(
    stopped: &mut watch::Receiver<bool>,
    work: impl Future<Output = T>,
) -> Option<T> {
    let work = std::pin::pin!(work);
    let stop = std::pin::pin!(stopped.wait_for(|stopped| *stopped));
    match select(work, stop).await {
        Either::Left((result, _)) => Some(result),
        Either::Right(_) => None,
    }
}

/// The wait before the session is started again.
const RESTART_DELAY: Duration = Duration::from_secs(5);

/// How many times in a row a restart may fail before it is given up.
const RESTART_ATTEMPTS: u32 = 5;

/// How many times registering the app with the portal is tried.
const REGISTER_ATTEMPTS: u32 = 10;

/// The wait between two tries to register the app with the portal.
const REGISTER_DELAY: Duration = Duration::from_millis(300);

/// Hold a session with the keys, and start it again when it ends by itself.
async fn keep_bound(app: &AppHandle, keys: &AskedKeys, stopped: &mut watch::Receiver<bool>) {
    let mut attempts_left = RESTART_ATTEMPTS;
    let mut was_bound = false;
    loop {
        match run(app, keys, stopped).await {
            Ok(Ended::Stopped) => return,
            Ok(Ended::BySystem) => {
                // The session ended (closed, the portal restarted): start again.
                was_bound = true;
                attempts_left = RESTART_ATTEMPTS;
                // Until then no key works.
                set_registration(app, keys, |_| (KeyRegistration::Waiting, None));
            }
            Err(error) => {
                eprintln!("heem: the command keys are not registered with the portal: {error}");
                // A first failure is final (no portal, keys refused); after
                // a working session, or when it went away during the bind, the
                // portal may still be coming back.
                attempts_left -= 1;
                was_bound |= error == BindFailure::PortalGone;
                if !was_bound || attempts_left == 0 {
                    set_registration(app, keys, |_| (KeyRegistration::Refused, None));
                    return;
                }
            }
        }
        if unless_stopped(stopped, tokio::time::sleep(RESTART_DELAY))
            .await
            .is_none()
        {
            return;
        }
    }
}

/// Why a session is over.
enum Ended {
    /// The keys change or go.
    Stopped,
    BySystem,
}

/// Open the session, ask for the keys and run their commands, until the
/// session ends.
async fn run(
    app: &AppHandle,
    keys: &AskedKeys,
    stopped: &mut watch::Receiver<bool>,
) -> Result<Ended, BindFailure> {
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
    let commands = async {
        // Listened to before the keys are asked for, so no press is missed.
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
        let shortcuts = keys
            .iter()
            .map(|(command, key)| {
                let trigger = xdg_trigger(key)?;
                Ok(
                    NewShortcut::new(shortcut_id(*command, key), command.description())
                        .preferred_trigger(trigger.as_str()),
                )
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut owner_lost = owner_lost;
        let bind = async {
            portal
                .bind_shortcuts(&session, &shortcuts, None, Default::default())
                .await
                .map_err(|error| error.to_string())?
                .response()
                .map_err(|error| error.to_string())
        };
        let bound = bind_in_turn(&mut owner_lost, bind).await?;
        set_registration(app, keys, |command| {
            let taken = keys
                .iter()
                .find(|(asked, _)| *asked == command)
                .map(|(_, key)| shortcut_id(command, key))
                .and_then(|id| bound.shortcuts().iter().find(|taken| taken.id() == id));
            match taken {
                Some(taken) => (
                    KeyRegistration::Registered,
                    Some(taken.trigger_description().to_owned()),
                ),
                None => (KeyRegistration::Refused, None),
            }
        });
        if bound.shortcuts().is_empty() {
            return Err(BindFailure::from(
                "the desktop did not accept the keys".to_owned(),
            ));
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
        let items =
            futures::stream::select_with_strategy(owner_lost, session_items, |_: &mut ()| {
                PollNext::Left
            });
        follow_keys(items, keys, |command, held, activation_token| {
            if held {
                pressed(app, command, activation_token);
            } else {
                released(app, command);
            }
        })
        .await;
        Ok(())
    };
    let ended = unless_stopped(stopped, commands).await;
    // No release comes any more for a key that is down.
    forget_down(app);
    let _ = session.close().await;
    match ended {
        None => Ok(Ended::Stopped),
        Some(result) => result.map(|()| Ended::BySystem),
    }
}

/// Call `on_key` for each press and release of a command's shortcut, with the
/// press's activation token, until the session ends (closed, the portal gone, a
/// message that could not be read).
async fn follow_keys(
    mut items: impl Stream<Item = SessionItem> + Unpin,
    keys: &AskedKeys,
    mut on_key: impl FnMut(KeyCommand, bool, Option<&str>),
) {
    while let Some(item) = items.next().await {
        match item {
            SessionItem::Event(event) => {
                if let Some((command, _)) = keys
                    .iter()
                    .find(|(command, key)| shortcut_id(*command, key) == event.shortcut_id)
                {
                    on_key(*command, event.held, event.activation_token.as_deref());
                }
            }
            SessionItem::Closed | SessionItem::OwnerLost | SessionItem::Failed => {
                eprintln!("heem: the portal session of the command keys ended");
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listening::portal::PortalEvent;

    #[tokio::test]
    async fn a_press_runs_the_command_of_its_shortcut_until_the_session_ends() {
        let keys = vec![
            (KeyCommand::OpenLauncher, "Control+Space".to_owned()),
            (KeyCommand::ToggleMute, "Control+Alt+KeyM".to_owned()),
        ];
        let event = |shortcut_id: &str, held: bool| {
            SessionItem::Event(PortalEvent {
                shortcut_id: shortcut_id.to_owned(),
                held,
                activation_token: held.then(|| "token-1".to_owned()),
            })
        };
        let items = futures::stream::iter(vec![
            event("open_launcher:Control-Space", true),
            event("open_launcher:Control-Space", false),
            // The key it had before, and a key of push-to-talk.
            event("open_launcher:Alt-Space", true),
            event("push-to-talk:F9", true),
            event("toggle_mute:Control-Alt-KeyM", true),
            SessionItem::Closed,
            event("open_launcher:Control-Space", true),
        ]);
        let mut heard = Vec::new();
        follow_keys(items, &keys, |command, held, token| {
            heard.push((command, held, token.map(str::to_owned)));
        })
        .await;
        let token = || Some("token-1".to_owned());
        assert_eq!(
            heard,
            [
                (KeyCommand::OpenLauncher, true, token()),
                (KeyCommand::OpenLauncher, false, None),
                (KeyCommand::ToggleMute, true, token()),
            ]
        );
    }

    #[tokio::test]
    async fn a_stop_ends_what_waits() {
        let (stop, mut stopped) = watch::channel(false);
        assert_eq!(unless_stopped(&mut stopped, async { 1 }).await, Some(1));
        stop.send_replace(true);
        let forever = std::future::pending::<()>();
        assert_eq!(unless_stopped(&mut stopped, forever).await, None);
    }
}
