//! The glue for the Tauri desktop app.
//!
//! The app does three things:
//!
//! 1. Registers the plugin: `.plugin(heem_bridge::tauri::plugin())`. It stops
//!    forwarding when a page starts loading again (a reload).
//! 2. Calls [`attach`] in `setup`.
//! 3. Registers the three commands:
//!    `tauri::generate_handler![heem_bridge::tauri::bridge_send,
//!    heem_bridge::tauri::bridge_ready, heem_bridge::tauri::bridge_closed]`.
//!
//! The page calls `bridge_ready` once it listens for [`EVENT`]; only then are
//! messages emitted. When the page closes its bridge (`bridge_closed`) or
//! reloads, forwarding stops and messages wait until the next `bridge_ready`.
//!
//! More than one page may be served (the main window and the launcher). The
//! core has one subscription, started by the main page; each message is
//! emitted to every page that called `bridge_ready`, by its webview label,
//! except an answer (`re`), which goes only to the page that sent the message
//! it answers. That a conversation is over, or another one is entered, goes to every page. The messages that
//! tell the state of the session go to every page even as an answer, and the latest of each is handed to a page that
//! becomes ready once forwarding has begun. The core is unsubscribed only when
//! no page is left.
//!
//! On a phone the core may run for hours without a page. Such an app makes its
//! pages with [`ServedPages::outlived_by_the_core`]: once forwarding has begun
//! it never stops, so nothing piles up. Without a page only the latest session
//! state is kept, for the page that comes later.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use ::tauri::plugin::{Builder, TauriPlugin};
use ::tauri::webview::PageLoadEvent;
use ::tauri::{AppHandle, Emitter, Manager, Runtime, State, Webview};
use heem_protocol::Envelope;
use heem_protocol::session::Welcome;

use crate::Bridge;

/// The event that carries each message for the UI. The payload is the JSON text.
pub const EVENT: &str = "heem-bridge:message";

/// The label of the main window. Its page starts the core's subscription, so
/// that it gets the messages that wait from the start.
const MAIN_WINDOW: &str = "main";

/// The messages that tell the state of the session. Every page gets them, also
/// when one answers a page's message, and the latest of each is handed to a page
/// that becomes ready later.
const SESSION_STATE_TYPES: [&str; 5] = [
    "session.welcome",
    "session.connect_failed",
    "signin.granted",
    "assistants.assigned",
    "session.page_location",
];

const PAGE_LOCATION: &str = "session.page_location";

/// Those of them that hold only while the device is signed in.
const SIGN_IN_STATE_TYPES: [&str; 3] = ["signin.granted", "assistants.assigned", PAGE_LOCATION];

/// What every page hears also when it answers one page's message: a conversation
/// is over, or the words went into this one, and each window that shows it has to
/// know. It is not kept.
const EVERY_PAGE_TYPES: [&str; 2] = ["voice.closed", "conversations.entered"];

/// The messages that alert the person once. One of these is kept for an awaited
/// page that is not ready: nobody sends it again.
const ALERT_TYPES: [&str; 5] = [
    "notifications.delivered",
    "notifications.changed",
    "notifications.removed",
    "notifications.confirmed",
    "clipboard.device_arrived",
];

/// The most messages kept for one awaited page. The oldest go first.
const MOST_KEPT_ALERTS: usize = 1024;

/// The pages being served.
#[derive(Default)]
struct Served {
    /// The pages that show the alerts, by label, with the alerts that came
    /// while the page was not ready.
    awaited: HashMap<String, VecDeque<String>>,
    /// The labels of the webviews that called `bridge_ready` and did not leave.
    labels: BTreeSet<String>,
    /// Whether the core's subscription is running.
    subscribed: bool,
    /// The id of each message a page sent, with the label of that page.
    asked: HashMap<u32, String>,
    /// The latest message of each session-state type, oldest first.
    latest_state: Vec<(String, String)>,
    /// Forwarding goes on when no page is left.
    core_outlives_pages: bool,
}

/// Emits a message (JSON text) to the page with this label.
type Emit = Box<dyn Fn(&str, &str) + Send + Sync>;

/// The pages that called `bridge_ready` and did not leave. Clones share them.
#[derive(Clone, Default)]
pub struct ServedPages {
    served: Arc<Mutex<Served>>,
    /// Set by [`attach_pages`]. There are no pages before it.
    emit: Arc<OnceLock<Emit>>,
}

impl ServedPages {
    /// For a core that also runs without pages: see the module's text.
    pub fn outlived_by_the_core() -> Self {
        let pages = Self::default();
        pages.served().core_outlives_pages = true;
        pages
    }

    /// Begin forwarding now, before any page: only the latest session state is
    /// kept of what comes until a page is ready.
    pub fn begin_without_a_page(&self, bridge: &Bridge) {
        self.served().subscribed = true;
        self.forward_from(bridge);
    }

    /// Begin forwarding when nothing has begun it yet.
    fn begin_unless_begun(&self, bridge: &Bridge) {
        if !std::mem::replace(&mut self.served().subscribed, true) {
            self.forward_from(bridge);
        }
    }

    /// The page with this label shows the alerts, such as the notification
    /// cards. While it is not ready, before its first load or during a reload,
    /// the alerts are kept for it. Call it before the main page is made.
    pub fn await_page(&self, label: &str) {
        self.served().awaited.entry(label.to_owned()).or_default();
    }

    /// Give every message of the core to the pages.
    fn forward_from(&self, bridge: &Bridge) {
        let pages = self.clone();
        bridge.subscribe(move |text| {
            for label in pages.receivers(text) {
                if let Some(emit) = pages.emit.get() {
                    emit(&label, text);
                }
            }
        });
    }

    fn served(&self) -> MutexGuard<'_, Served> {
        self.served
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Note which page sent the message, so its answer goes back to that page.
    /// The place a page says it is at takes the place of the kept one: a page
    /// that comes later does not go back to a step that was done.
    fn note_sender(&self, label: &str, message: &str) {
        let mut served = self.served();
        if let Some(id) = envelope_number(message, "id") {
            served.asked.insert(id, label.to_owned());
        }
        if envelope_type(message).as_deref() == Some(PAGE_LOCATION) {
            for (kind, kept) in &mut served.latest_state {
                if kind == PAGE_LOCATION {
                    message.clone_into(kept);
                }
            }
        }
    }

    /// The labels a message goes to: the page that asked, for an answer to a
    /// recorded message; every page otherwise, and always for a session-state
    /// message, which is also kept for a page that comes later.
    fn receivers(&self, message: &str) -> Vec<String> {
        let mut served = self.served();
        let asker = envelope_number(message, "re").and_then(|re| served.asked.remove(&re));
        let kind = envelope_type(message);
        if kind
            .as_deref()
            .is_some_and(|kind| ALERT_TYPES.contains(&kind))
        {
            let Served {
                awaited, labels, ..
            } = &mut *served;
            for (label, kept) in awaited.iter_mut() {
                if !labels.contains(label) {
                    kept.push_back(message.to_owned());
                    if kept.len() > MOST_KEPT_ALERTS {
                        kept.pop_front();
                    }
                }
            }
        }
        let for_every_page = kind
            .as_deref()
            .is_some_and(|kind| EVERY_PAGE_TYPES.contains(&kind));
        if for_every_page {
            // Nothing to keep.
        } else if let Some(kind) = kind
            && SESSION_STATE_TYPES.contains(&kind.as_str())
        {
            // Home does not know this device: what was told of its last
            // sign-in is not for a page that comes later.
            let ends_sign_in = rejects_the_device(message);
            served.latest_state.retain(|(kept, _)| {
                *kept != kind && !(ends_sign_in && SIGN_IN_STATE_TYPES.contains(&kept.as_str()))
            });
            if ends_sign_in {
                served.awaited.values_mut().for_each(VecDeque::clear);
            }
            served.latest_state.push((kind, message.to_owned()));
        } else if let Some(label) = asker {
            return vec![label];
        }
        served.labels.iter().cloned().collect()
    }
}

/// The `type` field of the envelope's JSON text.
fn envelope_type(message: &str) -> Option<String> {
    let envelope: serde_json::Value = serde_json::from_str(message).ok()?;
    envelope.get("type")?.as_str().map(str::to_owned)
}

/// Whether home says here that it does not know this device: a whole welcome
/// that names none. A broken one says nothing.
fn rejects_the_device(message: &str) -> bool {
    let welcome = Envelope::from_json(message)
        .ok()
        .and_then(|envelope| envelope.decode::<Welcome>());
    matches!(welcome, Some(Ok(welcome)) if welcome.device.is_none())
}

/// A number field of the envelope's JSON text, such as `id` or `re`.
fn envelope_number(message: &str, field: &str) -> Option<u32> {
    let envelope: serde_json::Value = serde_json::from_str(message).ok()?;
    u32::try_from(envelope.get(field)?.as_u64()?).ok()
}

/// Put the bridge in the app's state. Messages are held until the page calls `bridge_ready`.
pub fn attach<R: Runtime>(app: &AppHandle<R>, bridge: Bridge) {
    attach_pages(app, bridge, ServedPages::default());
}

/// Like [`attach`], with pages made before the app, for a core that may
/// already run.
pub fn attach_pages<R: Runtime>(app: &AppHandle<R>, bridge: Bridge, pages: ServedPages) {
    let emitter = app.clone();
    let _ = pages.emit.set(Box::new(move |label, text| {
        // The window may be gone while the app shuts down. Nothing to do then.
        let _ = emitter.emit_to(label, EVENT, text);
    }));
    app.manage(pages);
    app.manage(bridge);
}

/// Home removed this device: the messages that wait for a page are of its last
/// person, and no page gets them. Call it before the pages load again.
pub fn drop_waiting_messages<R: Runtime>(app: &AppHandle<R>) {
    if let Some(pages) = app.try_state::<ServedPages>()
        && let Some(bridge) = app.try_state::<Bridge>()
    {
        forget_last_person(&pages, &bridge);
    }
}

/// Drop the alerts kept for a page, and what the bridge still holds, such as
/// after a start without the main window. Only that the connection failed stays,
/// and the welcome that rejects the device; one from before still names it.
fn forget_last_person(pages: &ServedPages, bridge: &Bridge) {
    let stays = |text: &str| {
        rejects_the_device(text) || envelope_type(text).as_deref() == Some("session.connect_failed")
    };
    // One lock for all of it: a page that is ready now gets none of it.
    let mut served = pages.served();
    served.awaited.values_mut().for_each(VecDeque::clear);
    served.latest_state.retain(|(_, text)| stays(text));
    bridge.drop_waiting(stays);
}

/// There is no main window: it is gone, or this start makes none, such as one in
/// the tray or with the launcher. When its page was never ready, nothing began
/// the core's subscription, and the other pages would hear nothing for the rest
/// of the run: it begins now.
pub fn begin_without_a_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(pages) = app.try_state::<ServedPages>()
        && let Some(bridge) = app.try_state::<Bridge>()
    {
        pages.begin_unless_begun(&bridge);
    }
}

/// Take one page off the list; the core is unsubscribed when none is left,
/// unless it outlives its pages. Only the main page subscribes it again, so
/// without a main window it goes on for the other pages, which may only be
/// loading again.
fn release_page(pages: &ServedPages, bridge: &Bridge, label: &str, has_main_window: bool) {
    let mut served = pages.served();
    served.labels.remove(label);
    served.asked.retain(|_, asker| asker != label);
    if served.labels.is_empty() && !served.core_outlives_pages && has_main_window {
        served.subscribed = false;
        bridge.unsubscribe();
    }
}

/// The plugin that stops forwarding to a page that starts loading. It has no commands.
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("heem-bridge")
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started
                && let Some(bridge) = webview.try_state::<Bridge>()
                && let Some(pages) = webview.try_state::<ServedPages>()
            {
                let has_main_window = webview.get_webview_window(MAIN_WINDOW).is_some();
                release_page(&pages, &bridge, webview.label(), has_main_window);
            }
        })
        .build()
}

/// The command the page calls: `invoke("bridge_send", { message })`.
#[::tauri::command]
pub async fn bridge_send<R: Runtime>(
    webview: Webview<R>,
    bridge: State<'_, Bridge>,
    pages: State<'_, ServedPages>,
    message: String,
) -> Result<(), String> {
    pages.note_sender(webview.label(), &message);
    bridge.send(&message).await.map_err(|e| e.to_string())
}

/// The command the page calls once it listens: `invoke("bridge_ready")`.
/// It hands over the waiting messages, then every new one, as the event [`EVENT`].
/// The calling page is added to the pages that get the messages; the main
/// page starts the core's subscription (another page is only recorded).
#[::tauri::command]
pub fn bridge_ready<R: Runtime>(
    app: AppHandle<R>,
    webview: Webview<R>,
    bridge: State<'_, Bridge>,
    pages: State<'_, ServedPages>,
) {
    {
        let mut served = pages.served();
        served.labels.insert(webview.label().to_owned());
        // What was kept is of the last person when another one pairs now.
        let quiet = bridge.is_quiet();
        if served.subscribed && !quiet {
            // Forwarding began before this page was ready: hand it the latest
            // session state first. The lock is held, so no newer message
            // overtakes it.
            for (_, text) in &served.latest_state {
                let _ = app.emit_to(webview.label(), EVENT, text);
            }
        }
        // The alerts that came while this page was not ready, in order.
        if !quiet && let Some(kept) = served.awaited.get_mut(webview.label()) {
            for text in kept.drain(..) {
                let _ = app.emit_to(webview.label(), EVENT, text);
            }
        }
        if webview.label() != MAIN_WINDOW || served.subscribed {
            return;
        }
        served.subscribed = true;
    }
    pages.forward_from(&bridge);
}

/// Emit one message (JSON text) as the event [`EVENT`] to every page that
/// called `bridge_ready`. It is not kept for a page that comes later, and it is
/// not a session-state type. Nothing happens when the pages are not served.
pub fn emit_to_pages<R: Runtime>(app: &AppHandle<R>, message: &str) {
    let Some(pages) = app.try_state::<ServedPages>() else {
        return;
    };
    if app
        .try_state::<Bridge>()
        .is_some_and(|bridge| bridge.is_quiet())
    {
        return;
    }
    let labels: Vec<String> = pages.served().labels.iter().cloned().collect();
    for label in labels {
        // The window may be gone while the app shuts down. Nothing to do then.
        let _ = app.emit_to(label, EVENT, message);
    }
}

/// The command the page calls when it closes its bridge: `invoke("bridge_closed")`.
/// Messages wait again once no page is left, until the next `bridge_ready`.
#[::tauri::command]
pub fn bridge_closed<R: Runtime>(
    webview: Webview<R>,
    bridge: State<'_, Bridge>,
    pages: State<'_, ServedPages>,
) {
    let has_main_window = webview.get_webview_window(MAIN_WINDOW).is_some();
    release_page(&pages, &bridge, webview.label(), has_main_window);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_goes_only_to_the_page_that_asked() {
        let pages = ServedPages::default();
        pages
            .served()
            .labels
            .extend(["main".into(), "launcher".into()]);
        pages.note_sender("launcher", r#"{"type":"a","id":7,"body":{}}"#);
        assert_eq!(
            pages.receivers(r#"{"type":"b","id":1,"re":7,"body":{}}"#),
            vec!["launcher".to_owned()]
        );
        // The entry is used up; other messages go to every page.
        assert_eq!(
            pages.receivers(r#"{"type":"b","id":2,"re":7,"body":{}}"#),
            vec!["launcher".to_owned(), "main".to_owned()]
        );
        assert_eq!(pages.receivers(r#"{"type":"c","id":3,"body":{}}"#).len(), 2);
    }

    #[test]
    fn every_page_hears_that_the_conversation_of_one_page_is_over() {
        let pages = ServedPages::default();
        pages
            .served()
            .labels
            .extend(["main".into(), "assistant".into()]);
        pages.note_sender("assistant", r#"{"type":"call.start","id":7,"body":{}}"#);
        assert_eq!(
            pages.receivers(r#"{"type":"voice.closed","id":1,"re":7,"body":{}}"#),
            vec!["assistant".to_owned(), "main".to_owned()]
        );
        // So does the one that a page's words went into.
        pages.note_sender("main", r#"{"type":"voice.typed","id":8,"body":{}}"#);
        assert_eq!(
            pages.receivers(r#"{"type":"conversations.entered","id":2,"re":8,"body":{}}"#),
            vec!["assistant".to_owned(), "main".to_owned()]
        );
        assert!(pages.served().latest_state.is_empty());
    }

    #[test]
    fn a_main_window_closed_before_it_was_ready_does_not_silence_the_others() {
        let bridge = Bridge::new(Arc::new(crate::PingCore));
        let pages = ServedPages::default();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hearing = heard.clone();
        let _ = pages.emit.set(Box::new(move |label, _| {
            hearing.lock().unwrap().push(label.to_owned());
        }));
        pages.served().labels.insert("cards".into());
        let send = || {
            let text = r#"{"type":"device_copy.timers_changed","id":1,"body":{}}"#;
            let envelope = heem_protocol::Envelope::from_json(text).unwrap();
            bridge.ui().forward(&envelope).unwrap();
        };
        // Held: only the main page begins it, and it never became ready.
        send();
        assert!(heard.lock().unwrap().is_empty());
        pages.begin_unless_begun(&bridge);
        assert_eq!(*heard.lock().unwrap(), ["cards"]);
        // Begun once: nothing comes twice.
        pages.begin_unless_begun(&bridge);
        send();
        assert_eq!(heard.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_start_without_a_main_window_serves_the_launcher_when_it_is_ready() {
        let bridge = Bridge::new(Arc::new(crate::PingCore));
        let pages = ServedPages::default();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hearing = heard.clone();
        let _ = pages.emit.set(Box::new(move |label, _| {
            hearing.lock().unwrap().push(label.to_owned());
        }));
        let send = |text: &str| {
            let envelope = heem_protocol::Envelope::from_json(text).unwrap();
            bridge.ui().forward(&envelope).unwrap();
        };
        // It begins before any page is ready: the state of the session is kept.
        pages.begin_unless_begun(&bridge);
        send(r#"{"type":"session.connect_failed","id":1,"body":{}}"#);
        assert_eq!(pages.served().latest_state.len(), 1);
        pages.served().labels.insert("launcher".into());
        pages.note_sender(
            "launcher",
            r#"{"type":"device_copy.lists_read","id":5,"body":{}}"#,
        );
        send(r#"{"type":"device_copy.lists","id":2,"re":5,"body":{}}"#);
        assert_eq!(*heard.lock().unwrap(), ["launcher"]);
    }

    #[test]
    fn an_awaited_page_that_is_not_ready_keeps_the_alerts_only() {
        let pages = ServedPages::default();
        pages.await_page("cards");
        pages.served().labels.insert("main".into());
        let delivered = r#"{"type":"notifications.delivered","id":1,"body":{}}"#;
        assert_eq!(pages.receivers(delivered), ["main"]);
        pages.receivers(r#"{"type":"voice.state","id":2,"body":{}}"#);
        assert_eq!(pages.served().awaited["cards"], [delivered]);
        // Ready: it is a receiver, and nothing more is kept.
        pages.served().labels.insert("cards".into());
        assert_eq!(pages.receivers(delivered), ["cards", "main"]);
        assert_eq!(pages.served().awaited["cards"].len(), 1);
    }

    #[test]
    fn a_core_that_outlives_its_pages_keeps_only_the_session_state_without_one() {
        let bridge = Bridge::new(Arc::new(crate::PingCore));
        let pages = ServedPages::outlived_by_the_core();
        pages.begin_without_a_page(&bridge);
        let send = |text: &str| {
            let envelope = heem_protocol::Envelope::from_json(text).unwrap();
            bridge.ui().forward(&envelope).unwrap();
        };
        let kept = || -> Vec<String> {
            let served = pages.served();
            let kinds = served.latest_state.iter().map(|(kind, _)| kind.clone());
            kinds.collect()
        };
        send(r#"{"type":"session.welcome","id":1,"body":{}}"#);
        send(r#"{"type":"voice.text","id":2,"body":{}}"#);
        assert_eq!(kept(), ["session.welcome"]);

        // A page comes and goes: forwarding goes on, and nothing waits.
        pages.served().labels.insert("main".into());
        release_page(&pages, &bridge, "main", true);
        assert!(pages.served().subscribed);
        send(r#"{"type":"assistants.assigned","id":3,"body":{}}"#);
        assert_eq!(kept(), ["session.welcome", "assistants.assigned"]);
        let waiting = Arc::new(Mutex::new(0));
        let count = waiting.clone();
        bridge.subscribe(move |_| *count.lock().unwrap() += 1);
        assert_eq!(*waiting.lock().unwrap(), 0);
    }

    #[test]
    fn a_main_window_opened_after_a_removal_hears_nothing_from_before() {
        let bridge = Bridge::new(Arc::new(crate::PingCore));
        let pages = ServedPages::default();
        // Nothing has begun yet, as after a start in the tray.
        let known = r#"{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h","device":"d1"}"#;
        let unknown = known.replace(r#","device":"d1""#, "");
        let forward = |kind: &str, body: &str| {
            let text = format!(r#"{{"type":"{kind}","id":1,"body":{body}}}"#);
            let envelope = Envelope::from_json(&text).unwrap();
            bridge.ui().forward(&envelope).unwrap();
        };
        forward("session.welcome", known);
        for kind in ["assistants.assigned", "notifications.delivered"] {
            forward(kind, "{}");
        }
        forward("session.connect_failed", r#"{"reason":"gone"}"#);
        // What a page that is ready before the rejection would get at once.
        pages.receivers(&format!(
            r#"{{"type":"session.welcome","id":1,"body":{known}}}"#
        ));
        pages.receivers(r#"{"type":"assistants.assigned","id":2,"body":{}}"#);
        forget_last_person(&pages, &bridge);
        assert!(pages.served().latest_state.is_empty());
        // The host hears of the removal before the welcome goes to the pages.
        forward("session.welcome", &unknown);
        // Once more: the welcome that rejects the device stays.
        forget_last_person(&pages, &bridge);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hearing = heard.clone();
        bridge.subscribe(move |text| {
            hearing
                .lock()
                .unwrap()
                .push((envelope_type(text).unwrap(), rejects_the_device(text)));
        });
        assert_eq!(
            *heard.lock().unwrap(),
            [
                ("session.connect_failed".to_owned(), false),
                ("session.welcome".to_owned(), true)
            ]
        );
    }

    #[test]
    fn without_a_main_window_the_other_pages_may_all_load_again_at_once() {
        for has_main_window in [false, true] {
            let bridge = Bridge::new(Arc::new(crate::PingCore));
            let pages = ServedPages::default();
            pages.begin_unless_begun(&bridge);
            for label in ["cards", "launcher"] {
                pages.served().labels.insert(label.into());
            }
            for label in ["cards", "launcher"] {
                release_page(&pages, &bridge, label, has_main_window);
            }
            // With one, its page begins it again.
            assert_eq!(pages.served().subscribed, !has_main_window);
        }
    }

    #[test]
    fn a_page_that_comes_later_starts_where_the_last_one_said_it_was() {
        let at = |id: u32, place: &str| {
            format!(
                r#"{{"type":"session.page_location","id":{id},"body":{{"location":"{place}"}}}}"#
            )
        };
        let pages = ServedPages::default();
        pages.receivers(&at(1, "setup_voice"));
        pages.note_sender("main", &at(2, "main"));
        assert_eq!(pages.served().latest_state[0].1, at(2, "main"));
    }

    #[test]
    fn session_state_goes_to_every_page_and_the_latest_is_kept() {
        let pages = ServedPages::default();
        pages
            .served()
            .labels
            .extend(["main".into(), "launcher".into()]);
        pages.note_sender("main", r#"{"type":"signin.request","id":7,"body":{}}"#);
        let first = r#"{"type":"signin.granted","id":1,"re":7,"body":{"device":"a"}}"#;
        assert_eq!(pages.receivers(first).len(), 2);
        let other = r#"{"type":"session.welcome","id":2,"body":{}}"#;
        let second = r#"{"type":"signin.granted","id":3,"body":{"device":"b"}}"#;
        pages.receivers(other);
        pages.receivers(second);
        pages.receivers(r#"{"type":"voice.state","id":4,"body":{}}"#);
        let failed = r#"{"type":"session.connect_failed","id":5,"body":{}}"#;
        pages.receivers(failed);
        let kept: Vec<String> = pages
            .served()
            .latest_state
            .iter()
            .map(|(_, text)| text.clone())
            .collect();
        assert_eq!(
            kept,
            vec![other.to_owned(), second.to_owned(), failed.to_owned()]
        );
        // A welcome after the failure comes last in the replay, so it wins.
        let again = r#"{"type":"session.welcome","id":6,"body":{"device":"b"}}"#;
        pages.receivers(again);
        let kept = || -> Vec<String> {
            let served = pages.served();
            let texts = served.latest_state.iter().map(|(_, text)| text.clone());
            texts.collect()
        };
        assert_eq!(kept(), [second, failed, again]);

        // Home removed the device: a page that loads again hears nothing of
        // the last sign-in, and gets none of its alerts.
        pages.await_page("cards");
        pages.receivers(r#"{"type":"notifications.delivered","id":7,"body":{}}"#);
        pages.receivers(r#"{"type":"assistants.assigned","id":8,"body":{}}"#);
        // A broken welcome says nothing about that.
        pages.receivers(r#"{"type":"session.welcome","id":9,"body":{"device":1}}"#);
        assert_eq!(kept().len(), 4);
        assert_eq!(pages.served().awaited["cards"].len(), 1);
        let removed = r#"{"type":"session.welcome","id":10,"body":{"version":{"major":1,"minor":0},"server_version":"x","household_name":"h"}}"#;
        pages.receivers(removed);
        assert_eq!(kept(), [failed, removed]);
        assert!(pages.served().awaited["cards"].is_empty());
    }
}
