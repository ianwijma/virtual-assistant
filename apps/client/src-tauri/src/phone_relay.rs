//! The phone's one relay. It belongs to the process, not to the screens.
//!
//! The app's screens start it when they open first. When Android made the
//! voice service again in a new process, without the screens, the service
//! starts it ([`start_relay_without_screens`]), and screens that open later
//! take that same one. Both go through [`RELAY`], so there are never two.
//!
//! While the voice service runs, closing the screens does not end the process:
//! the relay goes on, and the screens opened next get a new window on it.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, Weak};

use heem_bridge::Bridge;
use heem_bridge::android_voice;
use heem_bridge::relay::{RelayCore, SessionEvent, SessionSender};
use heem_bridge::tauri::ServedPages;
use heem_protocol::session::{Capabilities, CharacterView};
use tauri::{App, AppHandle, Manager, RunEvent, WindowEvent};

use crate::kiosk_exit::KioskExit;
use crate::phone_sign_in::RefusedSignIn;
use crate::reset::{self, ReadyFolder, ServerRemoval};
use crate::stated_capabilities::StatedCapabilities;
use crate::storage::DeviceStore;
use crate::{
    VoiceTaps, app_log_lines, app_settings, enrolment, kiosk_exit, lock, phone_voice, sounds,
    timers,
};

/// The relay of this process. The lock is held while one is started.
static RELAY: Mutex<Option<PhoneRelay>> = Mutex::new(None);

/// Whether the voice service runs, as Kotlin says.
static SERVICE_RUNS: AtomicBool = AtomicBool::new(false);

/// Whether the server refused this phone's sign-in.
static REFUSED: RefusedSignIn = RefusedSignIn::new();

/// The same for the timers runner: nothing rings on a phone that was removed.
static RINGS_REFUSED: LazyLock<timers::RefusedSignIn> = LazyLock::new(Default::default);

/// Nothing rings until the server signs this phone in again.
pub fn refuse_rings() {
    RINGS_REFUSED.set(true);
}

/// The server signed this phone in.
pub fn allow_rings() {
    RINGS_REFUSED.set(false);
}

/// The connection that is live, to send something on.
static LIVE_CORE: OnceLock<Weak<RelayCore>> = OnceLock::new();

/// A way to send on the live connection. None without one.
pub fn session_sender() -> Option<SessionSender> {
    LIVE_CORE.get()?.upgrade()?.session_sender()
}

/// The server let a pinned screen go while there was no window to do it.
static KIOSK_RELEASE_WAITS: AtomicBool = AtomicBool::new(false);

/// An activity that could not get its window yet: the old one was not gone.
static WAITING_ACTIVITY: Mutex<Option<i32>> = Mutex::new(None);

struct PhoneRelay {
    bridge: Bridge,
    pages: ServedPages,
    store: Arc<DeviceStore>,
    capabilities: StatedCapabilities,
    /// The app, once the screens opened.
    app: Arc<OnceLock<AppHandle>>,
    /// The hold on the data folder, until the app takes it over.
    folder: Option<ReadyFolder>,
}

/// What came of a start without the screens.
#[derive(uniffi::Enum)]
pub enum RelayStart {
    /// The relay runs, started now or before.
    Runs,
    /// This phone is not signed in: the service has nothing to do.
    NotSignedIn,
    /// Its data may not or cannot be opened. The screens show more when they
    /// open.
    Failed,
}

/// Start the relay for a voice service that Android made again without the
/// screens. It may take seconds, so not on the main thread. Nothing is started
/// when the relay runs already.
#[uniffi::export]
pub fn start_relay_without_screens(data_dir: String) -> RelayStart {
    app_log_lines::keep_panics();
    let data_dir = PathBuf::from(data_dir);
    let mut running = lock(&RELAY);
    if running.is_some() {
        return RelayStart::Runs;
    }
    let Ok(folder) = reset::ready_folder(&data_dir) else {
        return RelayStart::Failed;
    };
    let started = signed_in(&data_dir).and_then(|signed_in| {
        if !signed_in {
            return Ok(None);
        }
        PhoneRelay::start(&data_dir, folder).map(Some)
    });
    match started {
        Ok(Some(relay)) => {
            relay.pages.begin_without_a_page(&relay.bridge);
            *running = Some(relay);
            RelayStart::Runs
        }
        Ok(None) => RelayStart::NotSignedIn,
        Err(error) => {
            eprintln!("heem: could not start the relay without the screens: {error}");
            RelayStart::Failed
        }
    }
}

/// Kotlin tells that the voice service runs, or that it ended.
#[uniffi::export]
pub fn voice_service_runs(runs: bool) {
    SERVICE_RUNS.store(runs, Ordering::Relaxed);
}

/// Whether the voice service goes on when the screens close: only on a phone
/// that is signed in, and that the server did not refuse.
#[uniffi::export]
pub fn listens_without_screens() -> bool {
    REFUSED.listens_without_screens(sign_in_kept())
}

/// Whether the running relay's store keeps a sign-in.
fn sign_in_kept() -> bool {
    lock(&RELAY).as_ref().is_some_and(|relay| {
        let generation = relay.store.signed_in_generation();
        generation.ok().flatten().is_some()
    })
}

/// Whether the server's settings, as this device keeps them, switched its
/// kiosk mode off.
pub fn kiosk_switched_off() -> bool {
    lock(&RELAY).as_ref().is_some_and(|relay| {
        // Also of a tablet that home removed: it stays switched off.
        let Ok(Some(signed_in)) = relay.store.last_signed_in_generation() else {
            return false;
        };
        relay
            .store
            .setting_values()
            .is_ok_and(|values| kiosk_exit::switched_off(&values, &signed_in.device))
    })
}

fn signed_in(data_dir: &Path) -> Result<bool, Box<dyn Error>> {
    let store = crate::open_device_store(data_dir)?;
    let generation = store.signed_in_generation().map_err(|e| e.to_string())?;
    Ok(generation.is_some())
}

/// The screens open: take the relay that runs, or start it. When the data may
/// not be opened, gives the page that says so, and nothing else may start.
pub fn open_screens(app: &App) -> Result<Result<(), &'static str>, Box<dyn Error>> {
    let data_dir = app.path().app_data_dir()?;
    let mut running = lock(&RELAY);
    let relay = match &mut *running {
        Some(relay) => relay,
        None => {
            let folder = match reset::ready_folder(&data_dir) {
                Ok(folder) => folder,
                Err(not_ready) => return Ok(Err(not_ready.hand_to(app))),
            };
            running.insert(PhoneRelay::start(&data_dir, folder)?)
        }
    };
    relay.attach(app);
    Ok(Ok(()))
}

/// What the app does when its last screen closes and when it is opened again
/// in the same process.
pub fn on_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        // The first window is there.
        RunEvent::Ready => release_kiosk_if_waiting(app),
        // The screens closed. The voice service goes on, on the same relay.
        RunEvent::ExitRequested {
            code: None, api, ..
        } if SERVICE_RUNS.load(Ordering::Relaxed) && listens_without_screens() => {
            api.prevent_exit();
        }
        // Opened again: this activity needs a window of its own. While the old
        // window is not gone yet, the activity waits for that.
        RunEvent::ActivityRequested { activity_id, .. } => {
            if app.get_webview_window("main").is_some() {
                *lock(&WAITING_ACTIVITY) = Some(activity_id);
            } else {
                open_again(app, activity_id);
            }
        }
        RunEvent::WindowEvent {
            event: WindowEvent::Destroyed,
            ..
        } => {
            let waiting = lock(&WAITING_ACTIVITY).take();
            if let Some(activity_id) = waiting {
                open_again(app, activity_id);
            }
        }
        _ => {}
    }
}

/// A new window for an activity that has none.
fn open_again(app: &AppHandle, activity_id: i32) {
    // The set-up may have ended in an earlier window: the messages that said
    // so do not come again.
    let page = if sign_in_kept() {
        "index.html?view=main"
    } else {
        "index.html"
    };
    let window = crate::main_window(app, page).activity_id(activity_id);
    if let Err(error) = window.build() {
        eprintln!("heem: could not open the screens again: {error}");
        return;
    }
    release_kiosk_if_waiting(app);
}

/// Let the pinned screen go when that waited for a window.
fn release_kiosk_if_waiting(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main")
        && KIOSK_RELEASE_WAITS.swap(false, Ordering::SeqCst)
        && let Err(error) = app_settings::call_activity(&window, "leaveKiosk")
    {
        eprintln!("heem: could not leave kiosk mode: {error}");
    }
}

impl PhoneRelay {
    /// Build the relay and let it run. With a kept sign-in it connects at once.
    fn start(data_dir: &Path, folder: ReadyFolder) -> Result<Self, Box<dyn Error>> {
        let app: Arc<OnceLock<AppHandle>> = Arc::default();
        let kiosk_store: Arc<OnceLock<Arc<DeviceStore>>> = Arc::default();
        // What the server answers to this device's removal decides what may be
        // cleared.
        let removal = ServerRemoval::of_process();
        // An admin's accepted code allows leaving kiosk mode once, on this
        // connection only.
        let kiosk_exit = KioskExit::of_process();
        let taps = feed_kiosk_release(voice_taps(), app.clone(), kiosk_store.clone());
        let taps = crate::feed_removal(taps, removal.clone());
        let taps = crate::feed_kiosk_exit(taps, kiosk_exit.clone());
        let ((core, store, copy), finder, _) = crate::relay_core_with_finder(data_dir, taps)?;
        // Another person who pairs this phone starts with a cleared one.
        let restarted = app.clone();
        let core = core.with_grant_gate(reset::another_person::grant_gate(
            data_dir.to_owned(),
            store.clone(),
            removal.clone(),
            phone_voice::end_rings,
            move || reset::restart_app(restarted.get()),
        ));
        // Before the store says that home removed this phone.
        copy.removal_ahead_notice()
            .set(|()| phone_voice::end_rings());
        copy.signed_in_notice().set(|()| phone_voice::begin_rings());
        let capabilities = StatedCapabilities::of(&core);
        let _ = kiosk_store.set(store.clone());
        // A reset waits on a household tablet, which the kept sign-in tells.
        let kept = store.clone();
        removal.read_kept_sign_in_with(move || crate::signed_in_as_household(&kept));
        phone_voice::attach_store(&store);
        // The server refused it before this process: that holds until it signs
        // the phone in again.
        if store.sign_in_refused().map_err(|e| e.to_string())? {
            REFUSED.refused();
            RINGS_REFUSED.set(true);
        }
        // A phone rings its own alarms and timers from its copy, also without
        // the server.
        timers::start_on_a_phone(
            store.clone(),
            copy.timers_notice(),
            RINGS_REFUSED.clone(),
            phone_voice::from_kotlin(),
            Arc::new(phone_voice::ToKotlin),
        );
        // Kotlin reads this device's alert settings from the same store.
        let settings_store = store.clone();
        android_voice::set_alert_settings_source(move || {
            let settings = sounds::own_alert_settings(&settings_store);
            android_voice::AlertSettings {
                conversation_sounds: settings.conversation_sounds,
                other_sounds: settings.other_sounds,
                vibration: settings.vibration,
            }
        });
        // An admin may remove this phone while its screens are closed.
        let core = core.with_refused_sign_in_observer(|| {
            REFUSED.refused();
            RINGS_REFUSED.set(true);
            phone_voice::keep_sign_in_refused(true);
            android_voice::sign_in_refused();
        });
        let core = crate::observed_core(core, &removal, &kiosk_exit);
        phone_voice::follow_calls(&core);
        // The phone's microphone frames and playback reports go out on the
        // relay, queued short and dropped when the connection ends.
        let _ = LIVE_CORE.set(Arc::downgrade(&core));
        android_voice::attach(core.clone(), tauri::async_runtime::handle().inner().clone());
        let bridge = Bridge::new(core.clone());
        let ui = bridge.ui();
        crate::device_copy::tell_page_of_changes(&core, &ui, &copy);
        // Also without the screens: the voice service needs the server too.
        tauri::async_runtime::spawn(finder.follow(Arc::downgrade(&core)));
        tauri::async_runtime::spawn(async move { core.run(ui).await });
        Ok(Self {
            bridge,
            pages: ServedPages::outlived_by_the_core(),
            store,
            capabilities,
            app,
            folder: Some(folder),
        })
    }

    /// The screens use this relay from now on. Once in a process.
    fn attach(&mut self, app: &App) {
        if let Some(folder) = self.folder.take() {
            folder.hand_to(app);
        }
        let handle = app.handle();
        let _ = self.app.set(handle.clone());
        // Pairing states the same capabilities as connecting.
        app.manage(self.capabilities.clone());
        timers::keep_device_ids(handle, self.store.clone());
        // The enrolment screens record takes from the phone's voice service,
        // with the same commands and events as the desktop.
        android_voice::set_enrolment_events(enrolment::emit_events(handle.clone()));
        app.manage(enrolment::EnrolmentLink(Arc::new(
            android_voice::enrolment_command,
        )));
        // The page times the figure's tags by what the person hears, and moves
        // its mouth by how loud that is.
        let heard_by = handle.clone();
        android_voice::set_heard_watcher(move |played, loudness| {
            crate::emit_heard(&heard_by, played, loudness);
        });
        heem_bridge::tauri::attach_pages(handle, self.bridge.clone(), self.pages.clone());
    }
}

/// The voice service also hears the server: notifications and speech frames go
/// to it (`android_voice::attach` is the way back out).
fn voice_taps() -> VoiceTaps {
    VoiceTaps {
        text: Some(Box::new(|message, stored| {
            android_voice::server_text(message, stored);
            phone_voice::server_text(message);
        })),
        binary: Some(Box::new(android_voice::server_binary)),
        // Audio is queued and sent for one connection only, through its own
        // handle: what was queued for a connection is never sent on the next.
        session: Some(Box::new(|event| match event {
            SessionEvent::Started(sender) => {
                phone_voice::send_server_ring_acts(sender.clone());
                android_voice::session_started(sender);
            }
            SessionEvent::Ended(_) => android_voice::session_ended(),
            SessionEvent::SignedIn(_) => {
                REFUSED.signed_in();
                phone_voice::keep_sign_in_refused(false);
            }
        })),
        capabilities: Some(Capabilities {
            screen: true,
            // The app draws the live character from the figure's package.
            character: Some(CharacterView::Live),
            text_input: true,
            microphone: true,
            speaker: true,
            ..Capabilities::default()
        }),
    }
}

/// Lets a pinned screen go when the server says that this device is no
/// household device: it was removed, or it is a person's. The page cannot ask
/// for that itself. The lock may outlive the window, so without one the
/// release waits for the next.
fn feed_kiosk_release(
    mut taps: VoiceTaps,
    app: Arc<OnceLock<AppHandle>>,
    store: Arc<OnceLock<Arc<DeviceStore>>>,
) -> VoiceTaps {
    if let Some(text) = taps.text.take() {
        taps.text = Some(Box::new(move |message, stored| {
            text(message, stored);
            // The copy has marked a removed device by now, so the kept sign-in
            // is asked for whatever home said.
            let signed_in = || {
                store.get().is_some_and(|store| {
                    let generation = store.last_signed_in_generation();
                    generation.ok().flatten().is_some()
                })
            };
            if kiosk_exit::ends_kiosk(message, signed_in) {
                // Asked first: a window that comes now takes it up itself.
                KIOSK_RELEASE_WAITS.store(true, Ordering::SeqCst);
                if let Some(app) = app.get() {
                    release_kiosk_if_waiting(app);
                }
            } else if message.contains("session.welcome") || message.contains("signin.granted") {
                // A household device after all: a release that waits is old.
                KIOSK_RELEASE_WAITS.store(false, Ordering::SeqCst);
            }
        }));
    }
    taps
}
