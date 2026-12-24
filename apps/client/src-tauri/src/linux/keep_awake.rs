//! While the household screen is full screen, the computer is asked not to blank
//! or lock the screen by itself (decision 2191). A lock the person starts by
//! hand still works. The desktop's `org.freedesktop.ScreenSaver` is asked first,
//! then the Inhibit portal; both are there on X11 and on Wayland.

use std::collections::HashMap;
use std::time::Duration;

use gtk::prelude::WidgetExt;
use tokio::sync::watch;
use zbus::connection::Builder;
use zbus::{Connection, OwnedObjectPath, Variant};

const REASON: &str = "The household screen is shown";

const SCREEN_SAVER: &str = "org.freedesktop.ScreenSaver";
const SCREEN_SAVER_PATH: &str = "/org/freedesktop/ScreenSaver";

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_INHIBIT: &str = "org.freedesktop.portal.Inhibit";
const PORTAL_REQUEST: &str = "org.freedesktop.portal.Request";
/// The portal's flag for "the session does not become idle".
const PORTAL_IDLE: u32 = 8;

/// How long the desktop gets to answer one call.
const CALL_LIMIT: Duration = Duration::from_secs(5);
/// How often it is asked while the screen stays full, and the pause between: at
/// log-in the app may be there before the desktop's services.
const TRIES: u32 = 6;
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(10);

/// What was asked, to take it back. The desktop also lets go of it when the
/// connection closes, such as when the app ends.
enum Held {
    ScreenSaver(Connection, u32),
    Portal(Connection, OwnedObjectPath),
}

/// Follow the household window: awake while it is full screen, however it got
/// there. For the app's setup to call once, on the main thread.
pub fn start(window: &tauri::WebviewWindow) {
    let gtk_window = match window.gtk_window() {
        Ok(gtk_window) => gtk_window,
        Err(error) => {
            eprintln!("heem: cannot keep the screen awake: {error}");
            return;
        }
    };
    let (full_screen, changes) = watch::channel(false);
    gtk_window.connect_window_state_event(move |_, event| {
        let now = event
            .new_window_state()
            .contains(gtk::gdk::WindowState::FULLSCREEN);
        full_screen.send_if_modified(|full| std::mem::replace(full, now) != now);
        gtk::glib::Propagation::Proceed
    });
    tauri::async_runtime::spawn(follow(changes));
}

async fn follow(mut full_screen: watch::Receiver<bool>) {
    let mut held = None;
    let mut tries_left = 0;
    let mut failure_logged = false;
    loop {
        if tries_left > 0 && held.is_none() {
            tries_left -= 1;
            match hold().await {
                Ok(taken) => held = Some(taken),
                Err(error) if !failure_logged => {
                    failure_logged = true;
                    eprintln!("heem: the desktop does not keep the screen awake: {error}");
                }
                Err(_) => {}
            }
        }
        let changed = if tries_left > 0 && held.is_none() {
            match tokio::time::timeout(TRY_AGAIN_AFTER, full_screen.changed()).await {
                Ok(changed) => changed,
                Err(_) => continue,
            }
        } else {
            full_screen.changed().await
        };
        if changed.is_err() {
            return;
        }
        if *full_screen.borrow_and_update() {
            tries_left = TRIES;
            continue;
        }
        tries_left = 0;
        if let Some(held) = held.take()
            && let Err(error) = release(held).await
        {
            eprintln!("heem: could not let the screen blank again: {error}");
        }
    }
}

async fn hold() -> zbus::Result<Held> {
    let connection = Builder::session()
        .method_timeout(CALL_LIMIT)
        .build()
        .await?;
    let asked = connection
        .call_method(
            Some(SCREEN_SAVER),
            SCREEN_SAVER_PATH,
            Some(SCREEN_SAVER),
            "Inhibit",
            &("Heem", REASON),
        )
        .await;
    if let Ok(reply) = asked {
        let cookie = reply.body().deserialize()?;
        return Ok(Held::ScreenSaver(connection, cookie));
    }
    let options = HashMap::from([("reason", Variant::from(REASON))]);
    let reply = connection
        .call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some(PORTAL_INHIBIT),
            "Inhibit",
            &("", PORTAL_IDLE, options),
        )
        .await?;
    let request = reply.body().deserialize()?;
    Ok(Held::Portal(connection, request))
}

async fn release(held: Held) -> zbus::Result<()> {
    match held {
        Held::ScreenSaver(connection, cookie) => {
            connection
                .call_method(
                    Some(SCREEN_SAVER),
                    SCREEN_SAVER_PATH,
                    Some(SCREEN_SAVER),
                    "UnInhibit",
                    &(cookie,),
                )
                .await?;
        }
        Held::Portal(connection, request) => {
            connection
                .call_method(Some(PORTAL), &request, Some(PORTAL_REQUEST), "Close", &())
                .await?;
        }
    }
    Ok(())
}
