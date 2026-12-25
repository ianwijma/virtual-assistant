//! A system notification for a ringing timer, where the cards have no window of
//! their own and the person does not have the main window in front of them.
//!
//! It goes to the desktop's notification service. When this app is that service
//! itself, nothing would draw it, so it goes through the desktop's portal.

use std::collections::HashMap;
use std::time::Duration;

use futures::StreamExt;
use zbus::proxy::SignalStream;
use zbus::{Connection, Message, Proxy, Variant};

use crate::linux::notifications::app_is_the_service;
use crate::listening::portal::APP_ID;

const SERVICE_NAME: &str = "org.freedesktop.Notifications";
const SERVICE_PATH: &str = "/org/freedesktop/Notifications";
const PORTAL_NAME: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_INTERFACE: &str = "org.freedesktop.portal.Notification";

/// The action of a click on the notification itself.
const CLICK: &str = "default";
/// How often it is checked whether the notification still has a reason.
const CHECK_EVERY: Duration = Duration::from_secs(1);

/// What the notification says.
pub struct Words<'a> {
    pub title: &'a str,
    pub text: &'a str,
    /// What a click does, for a desktop that shows it as a button.
    pub click: &'a str,
}

/// Show the notification until it is clicked (true) or `ended` says that it has
/// no reason any more (false), and take it away then.
pub async fn show_until_clicked(
    id: &str,
    words: Words<'_>,
    ended: impl Fn() -> bool,
) -> zbus::Result<bool> {
    let connection = Connection::session().await?;
    if app_is_the_service() {
        through_the_portal(&connection, id, words, ended).await
    } else {
        through_the_service(&connection, words, ended).await
    }
}

async fn through_the_service(
    connection: &Connection,
    words: Words<'_>,
    ended: impl Fn() -> bool,
) -> zbus::Result<bool> {
    let service = Proxy::new(connection, SERVICE_NAME, SERVICE_PATH, SERVICE_NAME).await?;
    // Listen first, so no click is missed.
    let mut clicks = service.receive_signal("ActionInvoked").await?;
    let hints = HashMap::from([
        // Critical: the desktop does not take it away by itself.
        ("urgency", Variant::from(2u8)),
        ("desktop-entry", Variant::from(APP_ID)),
    ]);
    let shown: u32 = service
        .call(
            "Notify",
            &(
                "Heem",
                0u32,
                "",
                words.title,
                words.text,
                vec![CLICK, words.click],
                hints,
                0i32,
            ),
        )
        .await?;
    let clicked = clicked_before(
        &mut clicks,
        |signal| {
            signal
                .body()
                .deserialize::<(u32, String)>()
                .is_ok_and(|(clicked, _)| clicked == shown)
        },
        ended,
    )
    .await;
    // Gone already on a desktop that closes a clicked one.
    let _ = service.call_method("CloseNotification", &(shown,)).await;
    Ok(clicked)
}

async fn through_the_portal(
    connection: &Connection,
    id: &str,
    words: Words<'_>,
    ended: impl Fn() -> bool,
) -> zbus::Result<bool> {
    // The portal shows a notification only for an app it knows. An older
    // portal has no such call and finds the app by itself.
    if let Ok(app_id) = APP_ID.parse()
        && let Err(error) =
            ashpd::register_host_app_with_connection(connection.clone(), app_id).await
    {
        eprintln!("heem: the portal did not take the app's name: {error}");
    }
    let portal = Proxy::new(connection, PORTAL_NAME, PORTAL_PATH, PORTAL_INTERFACE).await?;
    let mut clicks = portal.receive_signal("ActionInvoked").await?;
    let notification = HashMap::from([
        ("title", Variant::from(words.title)),
        ("body", Variant::from(words.text)),
        ("priority", Variant::from("urgent")),
        ("default-action", Variant::from(CLICK)),
    ]);
    portal
        .call_method("AddNotification", &(id, notification))
        .await?;
    let clicked = clicked_before(
        &mut clicks,
        // Its first argument is the id. The others are not needed.
        |signal| {
            signal
                .body()
                .deserialize::<(String, String, Vec<Variant<'_>>)>()
                .is_ok_and(|(clicked, _, _)| clicked == id)
        },
        ended,
    )
    .await;
    let _ = portal.call_method("RemoveNotification", &(id,)).await;
    Ok(clicked)
}

/// Wait for the click on this notification. False when `ended` came first, or
/// the bus is gone.
async fn clicked_before(
    clicks: &mut SignalStream<'_>,
    is_ours: impl Fn(&Message) -> bool,
    ended: impl Fn() -> bool,
) -> bool {
    loop {
        match tokio::time::timeout(CHECK_EVERY, clicks.next()).await {
            Ok(Some(signal)) if is_ours(&signal) => return true,
            Ok(None) => return false,
            Ok(Some(_)) | Err(_) => {}
        }
        if ended() {
            return false;
        }
    }
}
