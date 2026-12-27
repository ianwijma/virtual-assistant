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
/// How often it is checked whether the notification still has a reason. Often,
/// since it may say too much from the moment the screen is shared.
const CHECK_EVERY: Duration = Duration::from_millis(100);
/// How long to wait before a notification the desktop closed is shown again.
const SHOW_AGAIN_AFTER: Duration = Duration::from_secs(5);
/// The reason of `NotificationClosed` that says the person closed it.
const CLOSED_BY_PERSON: u32 = 2;

/// What the notification says.
pub struct Words<'a> {
    pub title: &'a str,
    pub text: &'a str,
    /// What a click does, for a desktop that shows it as a button.
    pub click: &'a str,
}

/// How a notification went away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gone {
    /// The person clicked it.
    Clicked,
    /// The person closed it. The portal does not tell this.
    ClosedByPerson,
    /// It has no reason any more, or the bus is gone.
    Ended,
}

/// Show the notification until the person clicks or closes it, or `ended` says
/// that it has no reason any more, and take it away then.
pub async fn show(id: &str, words: &Words<'_>, ended: impl Fn() -> bool) -> zbus::Result<Gone> {
    let connection = Connection::session().await?;
    if app_is_the_service() {
        return through_the_portal(&connection, id, words, ended).await;
    }
    loop {
        if let Some(gone) = through_the_service(&connection, words, &ended).await? {
            return Ok(gone);
        }
        // The desktop closed it by itself, and the timer still rings.
        tokio::time::sleep(SHOW_AGAIN_AFTER).await;
        if ended() {
            return Ok(Gone::Ended);
        }
    }
}

/// None when the desktop closed the notification by itself.
async fn through_the_service(
    connection: &Connection,
    words: &Words<'_>,
    ended: impl Fn() -> bool,
) -> zbus::Result<Option<Gone>> {
    let service = Proxy::new(connection, SERVICE_NAME, SERVICE_PATH, SERVICE_NAME).await?;
    // Listen first, so nothing is missed. One stream keeps a click before the
    // closing that follows it.
    let mut signals = service.receive_all_signals().await?;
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
    let gone = wait_for(
        &mut signals,
        |signal| match signal.header().member()?.as_str() {
            "ActionInvoked" => {
                let (id, _) = signal.body().deserialize::<(u32, String)>().ok()?;
                (id == shown).then_some(Some(Gone::Clicked))
            }
            "NotificationClosed" => {
                let (id, reason) = signal.body().deserialize::<(u32, u32)>().ok()?;
                (id == shown)
                    .then_some((reason == CLOSED_BY_PERSON).then_some(Gone::ClosedByPerson))
            }
            _ => None,
        },
        ended,
    )
    .await;
    // Gone already on a desktop that closes a clicked one.
    let _ = service.call_method("CloseNotification", &(shown,)).await;
    Ok(gone)
}

async fn through_the_portal(
    connection: &Connection,
    id: &str,
    words: &Words<'_>,
    ended: impl Fn() -> bool,
) -> zbus::Result<Gone> {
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
    let gone = wait_for(
        &mut clicks,
        // Its first argument is the id. The others are not needed.
        |signal| {
            let body = signal.body();
            let (clicked, _, _) = body
                .deserialize::<(String, String, Vec<Variant<'_>>)>()
                .ok()?;
            (clicked == id).then_some(Gone::Clicked)
        },
        ended,
    )
    .await;
    let _ = portal.call_method("RemoveNotification", &(id,)).await;
    Ok(gone)
}

/// Wait for the signal that `read` takes as the end of this notification.
/// [`Gone::Ended`] when `ended` came first, or the bus is gone.
async fn wait_for<T: From<Gone>>(
    signals: &mut SignalStream<'_>,
    read: impl Fn(&Message) -> Option<T>,
    ended: impl Fn() -> bool,
) -> T {
    loop {
        match tokio::time::timeout(CHECK_EVERY, signals.next()).await {
            Ok(Some(signal)) => {
                if let Some(gone) = read(&signal) {
                    return gone;
                }
            }
            Ok(None) => return Gone::Ended.into(),
            Err(_) => {}
        }
        if ended() {
            return Gone::Ended.into();
        }
    }
}
