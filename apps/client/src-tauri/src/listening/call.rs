//! The microphone during a call. The relay core knows when a call of a page
//! starts and every way it ends, so the microphone follows the relay and not
//! the page: a page that is gone cannot leave it open.

use std::sync::Arc;
use std::time::Duration;

use heem_bridge::relay::RelayCore;
use tauri::{AppHandle, Manager};

use super::ListeningControl;
use crate::assistant_window::ASSISTANT_WINDOW;

/// Whether the window `label` shows the call: the assistant's own window, or
/// the main window where there is none (a household computer).
fn shows_the_call(label: &str, assistant_has_own_window: bool) -> bool {
    label == ASSISTANT_WINDOW || (label == "main" && !assistant_has_own_window)
}

/// How long telling the server of a mute may take.
const SEND_WAIT: Duration = Duration::from_secs(5);

/// The relay core, kept in the app's state to end a call whose page is gone.
struct CallRelay(Arc<RelayCore>);

/// Open the microphone of `control` for the calls of `relay`, and let it end
/// them: a lock ends a call (decision 2193).
pub fn follow_calls(relay: &Arc<RelayCore>, control: ListeningControl) {
    // Weak: the relay's hook holds the control.
    let ending = Arc::downgrade(relay);
    control.set_call_ender(Arc::new(move || {
        if let Some(relay) = ending.upgrade() {
            end_call(relay);
        }
    }));
    tell_mutes(relay, &control);
    relay.on_call(move |on| control.set_call(on));
}

/// Tell the server when the microphone is muted or unmuted, so that an open
/// conversation is muted with it: its silence does not close it. A call that
/// starts while muted is told after its start. One task sends all of them, each
/// as it is at that moment, so the last one sent is how it is now.
fn tell_mutes(relay: &Arc<RelayCore>, control: &ListeningControl) {
    let (tell, mut told) = tokio::sync::watch::channel(false);
    let tell = Arc::new(tell);
    let tell_again = tell.clone();
    control.set_mute_teller(Arc::new(move |muted| {
        tell.send_replace(muted);
    }));
    // The mute that is in effect now, not the last one told: that one may have
    // ended with its conversation.
    let muting = control.clone();
    relay.on_call_start_sent(move || {
        if muting.starts_calls_muted() {
            tell_again.send_replace(true);
        }
    });
    let relay = Arc::downgrade(relay);
    tauri::async_runtime::spawn(async move {
        while told.changed().await.is_ok() {
            let muted = *told.borrow_and_update();
            let Some(relay) = relay.upgrade() else { return };
            // A write that hangs on a dead connection must not hold up the
            // next one, on a new connection.
            let _ = tokio::time::timeout(SEND_WAIT, relay.send_microphone_muted(muted)).await;
        }
    });
}

/// End the call that is on, on a task of its own: the server is told, and its
/// answer tells the page.
fn end_call(relay: Arc<RelayCore>) {
    tauri::async_runtime::spawn(async move { relay.end_call().await });
}

/// Follow the calls in the app.
pub fn follow_in_app(app: &AppHandle, relay: &Arc<RelayCore>, control: ListeningControl) {
    follow_calls(relay, control);
    app.manage(CallRelay(relay.clone()));
}

/// How long the end of a conversation may take to go out. The microphone is
/// closed by then in any case.
const END_WAIT: Duration = Duration::from_secs(1);

/// End the conversation that is open, whoever started it: the talk key, the
/// toggle and a call let go of the microphone at once, and the server is told.
/// An error when this app has no voice, and so no such conversation.
pub async fn end_conversation(app: &AppHandle) -> Result<(), String> {
    let told = app
        .try_state::<ListeningControl>()
        .ok_or("this app has no voice")?
        .end_conversation();
    // One that is slow stays in its place in the queue.
    let _ = tokio::time::timeout(END_WAIT, told).await;
    Ok(())
}

/// End in the assistant's window. It is over here once this returns.
#[tauri::command]
pub async fn conversation_end(app: AppHandle) -> Result<(), String> {
    end_conversation(&app).await
}

/// The page of the window `label` went away (closed or loaded again). The new
/// page knows of no call, so a call it had is ended.
pub fn page_gone(app: &AppHandle, label: &str) {
    let own_window = app.get_webview_window(ASSISTANT_WINDOW).is_some();
    if !shows_the_call(label, own_window) {
        return;
    }
    if let Some(relay) = app.try_state::<CallRelay>() {
        end_call(relay.0.clone());
    }
}
