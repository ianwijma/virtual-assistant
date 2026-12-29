//! The Heem app (desktop and Android): the page talks to the bridge, and the
//! bridge to the real relay core, which talks to the server over a TLS
//! connection pinned to the server's key. The set-up page finds servers on
//! the home network with a running search (`discovery_start` and
//! `discovery_stop`, with the servers as events). A fake core that
//! answers by rules stands in for screenshot walks (`HEEM_CLIENT_WALK`) and
//! for `HEEM_CLIENT_FAKE=1`.

// Must stay the first `mod`: its `eprintln!` shadows the standard one in every
// module declared after it, so that what the app logs is kept for a bug report.
#[macro_use]
mod app_log_lines;
// The app's own updates, of the Linux desktop client.
#[cfg(target_os = "linux")]
mod app_update;
#[cfg(desktop)]
mod applications;
// The assistant's own window, in its three sizes.
#[cfg(desktop)]
mod assistant_window;
// "Open settings" on the phone: the app's page in the system settings.
#[cfg(mobile)]
mod app_settings;
// How much a notification card shows, while the screen is shared and otherwise.
#[cfg(desktop)]
mod card_text;
// The window of the notification cards, apart from the main window.
#[cfg(desktop)]
mod card_window;
// What a program the app starts gets as environment, out of an AppImage too.
mod child_environment;
mod clipboard_contents;
#[cfg(desktop)]
mod clipboard_sources;
mod clipboard_watch;
// Whether a card in the assistant's area was closed on this device.
mod closed_cards;
// The global keys of the launcher and the mute.
#[cfg(desktop)]
mod command_keys;
// The volume and the brightness of a household computer.
#[cfg(desktop)]
mod computer_comfort;
mod device_clipboard;
mod device_copy;
mod device_list_writes;
mod device_lists;
mod device_refused_changes;
mod device_timer_writes;
#[cfg(any(desktop, target_os = "android"))]
mod discovery;
// The enrolment recorder's commands and events: the same on both apps.
mod enrolment;
#[cfg(debug_assertions)]
mod fake_core;
mod figures;
// The way to the server, at home and away.
mod home_finder;
// Leaving kiosk mode on a household tablet: the server's yes to an admin's code.
#[cfg(any(mobile, test))]
mod kiosk_exit;
#[cfg(desktop)]
mod launcher;
// The Linux glue: tray, the launcher key on Wayland, the notification service,
// the GNOME extension. Its use from `setup` is wired in a pull request of its own.
#[cfg(target_os = "linux")]
#[allow(dead_code)]
mod linux;
#[cfg(desktop)]
mod listening;
// "Open in mail" on an email card.
#[cfg(desktop)]
mod mail_opener;
// Opening the page a card in Chat points at.
mod open_page;
// The phone's one relay, which also runs without the screens.
// The alarms and timers a phone rings from its own copy.
#[cfg(any(target_os = "android", test))]
mod phone_alarms;
// When a phone hears the wake word.
#[cfg(any(target_os = "android", test))]
mod phone_listening;
#[cfg(target_os = "android")]
mod phone_relay;
// What the page asks of the phone's own settings, and Kotlin of both.
#[cfg(mobile)]
mod phone_voice;
// Whether a phone goes on listening without its screens.
#[cfg(any(target_os = "android", test))]
mod phone_sign_in;
// The device store and what it is built on, in a crate of their own.
use heem_device_store::{self as storage, refused_values, system_calendar};
// Reset and sign out: the marker, and the wipe at the next start.
mod reset;
// The page's way to the server's media and to YouTube's player.
#[cfg(desktop)]
mod media_relay;
#[cfg(desktop)]
mod microphone;
mod sounds;
mod stated_capabilities;
mod stored_server;
// A desktop runs the timers runner with rings; a phone only keeps the copy.
#[cfg_attr(not(any(desktop, target_os = "android")), allow(dead_code))]
mod timers;
#[cfg(desktop)]
mod voice;
// What the app's own windows tell each other.
#[cfg(desktop)]
mod window_messages;
#[cfg(desktop)]
mod windows;

use std::error::Error;
use std::path::Path;
#[cfg(desktop)]
use std::sync::OnceLock;
#[cfg(desktop)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

#[cfg(debug_assertions)]
use fake_core::FakeCore;
use heem_bridge::native_network::PinnedNetwork;
use heem_bridge::relay::{RelayCore, SessionEvent, connection_url};
use heem_bridge::{Bridge, Ui};
#[cfg(debug_assertions)]
use heem_core::fakes::reference_conversation;
#[cfg(desktop)]
use heem_core::layouts::A2UI_CATALOG;
#[cfg(desktop)]
use heem_core::ports::sound::{SoundIn, SoundOut};
#[cfg(desktop)]
use heem_core::ports::storage::LastPageStore;
use heem_core::sync::SyncClient;
use heem_protocol::Message;
#[cfg(desktop)]
use heem_protocol::people::HouseholdPeople;
#[cfg(desktop)]
use heem_protocol::session::CharacterView;
use heem_protocol::session::{Capabilities, Welcome};
#[cfg(desktop)]
use heem_voice::audio::device::{DeviceSoundIn, DeviceSoundOut};
use home_finder::HomeFinder;
use storage::DeviceStore;
use stored_server::ServerChoice;
use tauri::{App, Manager, WebviewUrl, WebviewWindowBuilder};

// What Kotlin calls in this library itself (`phone_relay`).
#[cfg(target_os = "android")]
uniffi::setup_scaffolding!();

/// The page, for `HEEM_CLIENT_WALK`: the page walks itself through the
/// screens, for screenshots. Empty or `1` is the plain walk, anything else
/// names a variant, such as `refused` or `household`. In development builds
/// only: a release always opens the plain page.
#[cfg(debug_assertions)]
fn page() -> String {
    match std::env::var("HEEM_CLIENT_WALK") {
        Err(_) => "index.html".to_owned(),
        Ok(walk) if walk.is_empty() || walk == "1" => "index.html?walk".to_owned(),
        Ok(walk) => format!("index.html?walk={walk}"),
    }
}

#[cfg(not(debug_assertions))]
fn page() -> String {
    "index.html".to_owned()
}

/// Build the main window, loading `page`. The start-up and the launcher (when
/// the main window was closed) both make it here.
fn build_main_window(manager: &impl Manager<tauri::Wry>, page: &str) -> tauri::Result<()> {
    main_window(manager, page).build()?;
    Ok(())
}

/// The main window, not built yet.
fn main_window<'a, M: Manager<tauri::Wry>>(
    manager: &'a M,
    page: &str,
) -> WebviewWindowBuilder<'a, tauri::Wry, M> {
    let window = WebviewWindowBuilder::new(manager, "main", WebviewUrl::App(page.into()));
    #[cfg(desktop)]
    let window = window
        .title(launcher::main_window_title(page.contains("view=settings")))
        .inner_size(960.0, 640.0)
        .decorations(true);
    #[cfg(desktop)]
    let window = if launcher::has_the_areas(manager) {
        window.initialization_script(launcher::AREAS_IN_LAUNCHER_SCRIPT)
    } else {
        window
    };
    // The cards have a window of their own: this page draws none.
    #[cfg(desktop)]
    let window = match manager.get_webview_window(card_window::CARDS_WINDOW) {
        Some(_) => window.initialization_script(card_window::CARDS_APART_SCRIPT),
        None => window,
    };
    // The assistant too: this page has no area for it then.
    #[cfg(desktop)]
    let window = match manager.get_webview_window(assistant_window::ASSISTANT_WINDOW) {
        Some(_) => window.initialization_script(assistant_window::ASSISTANT_APART_SCRIPT),
        None => window,
    };
    // After a wipe, the page storage is cleared too.
    match manager.try_state::<reset::PageStorageToken>() {
        Some(token) => window.initialization_script(token.page_storage_script()),
        None => window,
    }
}

/// Whether the fake core answers: for a walk, or when asked for. In
/// development builds only: a release always uses the real core.
#[cfg(debug_assertions)]
fn use_fake_core() -> bool {
    std::env::var_os("HEEM_CLIENT_WALK").is_some()
        || std::env::var("HEEM_CLIENT_FAKE").is_ok_and(|value| value == "1")
}

#[cfg(not(debug_assertions))]
fn use_fake_core() -> bool {
    false
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The bridge in front of the fake core. Development builds only.
#[cfg(debug_assertions)]
fn fake_bridge() -> Bridge {
    let run = futures::executor::block_on(reference_conversation())
        .expect("the reference conversation runs");
    Bridge::new(Arc::new(FakeCore::new(run.steps)))
}

/// Opens the device store in the app data folder, creating the folder first.
fn open_device_store(data_dir: &Path) -> Result<Arc<DeviceStore>, Box<dyn Error>> {
    std::fs::create_dir_all(data_dir)?;
    let store = DeviceStore::open(data_dir.join("device.sqlite")).map_err(|e| e.to_string())?;
    Ok(Arc::new(store))
}

/// The device store, and the sync client that keeps its state in it.
fn device_sync(data_dir: &Path) -> Result<(Arc<DeviceStore>, SyncClient), Box<dyn Error>> {
    let store = open_device_store(data_dir)?;
    let sync = SyncClient::new(store.sync_stores());
    Ok((store, sync))
}

/// The bridge in front of the real relay core. With a `server.json`, it
/// connects to that server at once, with its pin; the relay loads the kept
/// sign-in from the device store. Without, it waits for the page's
/// `session.connect`. It keeps the address and pin in `server.json` after
/// the first successful connection. Android's is in `phone_relay`.
#[cfg(not(target_os = "android"))]
fn relay_bridge(app: &App) -> Result<Bridge, Box<dyn Error>> {
    // A desktop has a microphone and a speaker, and streams its voice.
    #[cfg(desktop)]
    let microphone = microphone::MicrophoneChoice::default();
    #[cfg(desktop)]
    let (taps, voice) = desktop_voice_taps(&microphone);
    // The app's own sounds hear the server's `voice.state` and the end of a
    // session through the same taps; they are set up once the store exists.
    #[cfg(desktop)]
    let sounds_slot: Arc<OnceLock<Arc<sounds::Sounds>>> = Arc::default();
    #[cfg(desktop)]
    let taps = feed_sounds(taps, sounds_slot.clone());
    #[cfg(desktop)]
    let taps = feed_listening(taps, app.handle().clone());
    #[cfg(desktop)]
    let kind_at_start: Arc<OnceLock<(Arc<DeviceStore>, bool)>> = Arc::default();
    #[cfg(desktop)]
    let taps = feed_desktop_kind(taps, app.handle().clone(), kind_at_start.clone());
    #[cfg(not(desktop))]
    let taps = VoiceTaps::default();
    // What the server answers to this device's removal decides what may be
    // cleared.
    let removal = app.state::<reset::ServerRemoval>().inner().clone();
    let taps = feed_removal(taps, removal.clone());
    // An admin's accepted code allows leaving kiosk mode once, on this
    // connection only.
    #[cfg(mobile)]
    let kiosk_exit = app.state::<kiosk_exit::KioskExit>().inner().clone();
    #[cfg(mobile)]
    let taps = feed_kiosk_exit(taps, kiosk_exit.clone());
    let data_dir = app.path().app_data_dir()?;
    let ((core, store, copy), finder) = relay_core_with_finder(&data_dir, taps)?;
    // Another person who pairs this device starts with a cleared one.
    let restarted = app.handle().clone();
    let core = core.with_grant_gate(reset::another_person::grant_gate(
        data_dir,
        store.clone(),
        removal.clone(),
        // A desktop rings only while it runs, and from its store.
        || {},
        move || reset::restart_app(Some(&restarted)),
    ));
    // Pairing states the same capabilities as connecting.
    app.manage(stated_capabilities::StatedCapabilities::of(&core));
    // A reset waits on a household tablet, which the kept sign-in tells.
    let kept = store.clone();
    removal.read_kept_sign_in_with(move || signed_in_as_household(&kept));
    // Whether this run starts as a household computer.
    #[cfg(desktop)]
    let household = signed_in_as_household(&store);
    #[cfg(desktop)]
    let _ = kind_at_start.set((store.clone(), household));
    #[cfg(desktop)]
    let refused = timers::RefusedSignIn::default();
    #[cfg(desktop)]
    {
        // A desktop rings its own timers from its copy, also without the server.
        timers::start(
            app.handle(),
            store.clone(),
            copy.timers_notice(),
            refused.clone(),
        );
        // The launcher commands reach the store through the app's state.
        app.manage(store.clone());
        // The chosen microphone is read from the store before the voice opens it.
        microphone.set(store.chosen_microphone().ok().flatten());
        app.manage(microphone.clone());
        // The installed applications are indexed before the first open.
        if !household {
            applications::refresh_at_start(store.clone());
        }
        // The server's commands to this device act on the app's windows.
        windows::attach(app.handle());
        // What is copied is kept in the history while a person is signed in.
        if !household {
            clipboard_watch::start(store.clone(), copy.connection());
        }
        app.manage(media_relay::MediaRelay::new(copy.connection()));
    }
    #[cfg(not(desktop))]
    drop(store);
    let core = observed_core(
        core,
        &removal,
        #[cfg(mobile)]
        &kiosk_exit,
        #[cfg(desktop)]
        &refused,
    );
    #[cfg(desktop)]
    {
        let DeviceVoice {
            voice,
            listening,
            speaker,
        } = voice;
        // A new microphone choice reopens an open microphone through the switch.
        microphone.attach(listening.clone());
        // The own sounds play on the voice's second speaker. Settings are
        // read from the device store each time a sound is due.
        let own_sounds = listening.own_sounds();
        let settings_store = store.clone();
        match sounds::Sounds::new(
            move |kind, samples| own_sounds.play(kind, samples),
            move || sounds::own_alert_settings(&settings_store),
        ) {
            Ok(sounds) => {
                let sounds = Arc::new(sounds);
                app.manage(sounds.clone());
                let _ = sounds_slot.set(sounds);
            }
            Err(error) => eprintln!("heem: running without own sounds: {error}"),
        }
        // The microphone starts closed. The listening setting opens it while
        // the computer is unlocked, and the control that holds the switch is
        // kept in the app's state.
        // The enrolment screens record takes from the same microphone.
        app.manage(listening.enrolment());
        let control = listening::start_in_app(app.handle(), store.clone(), listening, household)?;
        // Both are shown wherever the listening is shown.
        let shows = control.clone();
        speaker.watch(Arc::new(move |missing| shows.on_speaker_missing(missing)));
        let shows = control.clone();
        let voice =
            voice.with_microphone_watcher(move |missing| shows.on_microphone_missing(missing));
        // A call opens the microphone for as long as it lasts.
        listening::call::follow_in_app(app.handle(), &core, control);
        // The pages also get each report of how much speech was heard, as a
        // `voice.played`, to time the figure's tags by what the person hears,
        // and the loudness of the speech from there on, to move its mouth.
        let handle = app.handle().clone();
        let voice =
            voice.with_heard_watcher(move |played, loudness| emit_heard(&handle, played, loudness));
        let voice = voice.with_enrolment(enrolment::emit_events(app.handle().clone()));
        tauri::async_runtime::spawn(voice.run(core.clone()));
    }
    let bridge = Bridge::new(core.clone());
    let ui = bridge.ui();
    tell_page_of_copy_changes(&core, &ui, &copy);
    // First, so that a window opened while the removal is written gets nothing
    // of the last person.
    #[cfg(desktop)]
    copy.removal_ahead_notice().set({
        let app = app.handle().clone();
        move |()| heem_bridge::tauri::drop_waiting_messages(&app)
    });
    #[cfg(desktop)]
    copy.home_removed_notice().set({
        let app = app.handle().clone();
        move |()| start_side_windows_again(&app)
    });
    tauri::async_runtime::spawn(finder.follow(Arc::downgrade(&core)));
    tauri::async_runtime::spawn(async move { core.run(ui).await });
    Ok(bridge)
}

/// Home removed this device: the launcher, the cards and the assistant go out
/// of sight, and their pages load again, so that nothing of the last person
/// stays in them. The main window's page does so itself (`followSession.ts`).
#[cfg(desktop)]
fn start_side_windows_again(app: &tauri::AppHandle) {
    for label in [
        launcher::LAUNCHER_WINDOW,
        card_window::CARDS_WINDOW,
        assistant_window::ASSISTANT_WINDOW,
    ] {
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        let _ = window.hide();
        if let Err(error) = window.reload() {
            eprintln!("heem: could not load the page of the window {label} again: {error}");
        }
    }
}

/// The relay, which tells the reset (and on a phone the kiosk exit) what it
/// hears of this device's sign-in and removal.
fn observed_core(
    core: RelayCore,
    removal: &reset::ServerRemoval,
    #[cfg(mobile)] kiosk_exit: &kiosk_exit::KioskExit,
    #[cfg(desktop)] refused: &timers::RefusedSignIn,
) -> Arc<RelayCore> {
    #[cfg(desktop)]
    let core = {
        let refused = refused.clone();
        core.with_refused_sign_in_observer(move || refused.set(true))
    };
    #[cfg(desktop)]
    let refused = refused.clone();
    let signed_in = removal.clone();
    let paused = removal.clone();
    let answered = removal.clone();
    #[cfg(mobile)]
    let core = {
        let checked = kiosk_exit.clone();
        core.with_code_check_observer(move |check| {
            checked.heard(check, std::time::Instant::now());
        })
    };
    #[cfg(mobile)]
    let kiosk_exit = kiosk_exit.clone();
    let core = Arc::new(
        core.with_sign_in_observer(move |person| {
            #[cfg(mobile)]
            kiosk_exit.drop_permission();
            #[cfg(desktop)]
            refused.set(false);
            signed_in.signed_in(person);
        })
        .with_removal_observer(move |answer| answered.set(answer))
        .with_pause_observer(move || paused.relay_paused()),
    );
    // Weak: the relay's observers hold the removal.
    let relay = Arc::downgrade(&core);
    removal
        .retry_connection_with(move || relay.upgrade().is_some_and(|relay| relay.start_afresh()));
    core
}

/// Give the pages a report of how much speech was heard, as a `voice.played`,
/// after the loudness of the speech from there on.
fn emit_heard(
    app: &tauri::AppHandle,
    played: &heem_protocol::voice::Played,
    loudness: Option<&heem_protocol::voice::SpeechLoudness>,
) {
    if let Some(loudness) = loudness {
        emit_voice_message(app, loudness);
    }
    emit_voice_message(app, played);
}

/// Give the pages a message of the voice part.
fn emit_voice_message<M: heem_protocol::Message>(app: &tauri::AppHandle, message: &M) {
    // Id 0 is a valid id for the page's bridge. Nothing answers this
    // message (no `re` refers to it), and the page does not use the
    // ids of the messages it receives, so one fixed id is enough.
    if let Ok(envelope) = heem_protocol::Envelope::new(heem_protocol::MessageId(0), message)
        && let Ok(text) = envelope.to_json()
    {
        heem_bridge::tauri::emit_to_pages(app, &text);
    }
}

/// Tell the page when the device's copy changed, so that it reads it again.
fn tell_page_of_copy_changes(core: &Arc<RelayCore>, ui: &Ui, copy: &device_copy::DeviceCopy) {
    // After a sync changed the timers, the page reads them again.
    copy.timers_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move || core.tell_ui(&ui, &heem_protocol::device_copy::DeviceTimersChanged {})
    });
    // After a waiting setting change was settled, the page reads the settings
    // again; after a figure package was stored, it reads that package again.
    copy.settings_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |results| {
            core.tell_ui(
                &ui,
                &heem_protocol::device_copy::DeviceSettingsChanged { results },
            );
        }
    });
    copy.lists_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |()| core.tell_ui(&ui, &heem_protocol::device_copy::DeviceListsChanged {})
    });
    copy.people_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |()| core.tell_ui(&ui, &heem_protocol::device_copy::DevicePeopleChanged {})
    });
    // The outbox or the connection changed: the page reads the sync state again.
    copy.sync_state_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |()| core.tell_ui(&ui, &heem_protocol::device_copy::DeviceSyncStateChanged {})
    });
    copy.wallpaper_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |()| core.tell_ui(&ui, &heem_protocol::device_copy::DeviceWallpaperChanged {})
    });
    // An item another device sent here: the clipboard view shows a short notice.
    copy.clipboard_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |(clipboard_item_id, from_device_id)| {
            core.tell_ui(
                &ui,
                &heem_protocol::clipboard::ClipboardDeviceArrived {
                    clipboard_item_id,
                    from_device_id,
                },
            );
        }
    });
    copy.layouts_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |screen| {
            core.tell_ui(
                &ui,
                &heem_protocol::device_copy::DeviceLayoutsChanged { screen },
            );
        }
    });
    copy.figure_notice().set({
        let (core, ui) = (core.clone(), ui.clone());
        move |assistant_id| {
            core.tell_ui(
                &ui,
                &heem_protocol::device_copy::DeviceFigurePackageChanged { assistant_id },
            );
        }
    });
}

/// What the relay hands to the voice: the text and binary messages of the
/// server, and the capabilities of a device that has a microphone and a speaker.
#[derive(Default)]
struct VoiceTaps {
    text: Option<TextTap>,
    binary: Option<BinaryTap>,
    /// Told when a connection is signed in or ends, so audio goes out only
    /// after sign-in and the speech stops with the connection.
    session: Option<SessionTap>,
    capabilities: Option<Capabilities>,
}

/// The text of a message, and whether the device store holds it (false only
/// for a delivery it could not write).
type TextTap = Box<dyn Fn(&str, bool) + Send + Sync>;
type BinaryTap = Box<dyn Fn(Vec<u8>) + Send + Sync>;
type SessionTap = Box<dyn Fn(SessionEvent) + Send + Sync>;

/// The session's tap, which also tells the reset that a connection ended.
fn feed_removal(mut taps: VoiceTaps, removal: reset::ServerRemoval) -> VoiceTaps {
    let session = taps.session.take();
    taps.session = Some(Box::new(move |event| {
        if matches!(event, SessionEvent::Ended(_)) {
            removal.connection_ended();
        }
        if let Some(session) = &session {
            session(event);
        }
    }));
    taps
}

/// The session's tap, which also tells the kiosk exit that a connection ended.
#[cfg(mobile)]
fn feed_kiosk_exit(mut taps: VoiceTaps, exit: kiosk_exit::KioskExit) -> VoiceTaps {
    let session = taps.session.take();
    taps.session = Some(Box::new(move |event| {
        if matches!(event, SessionEvent::Ended(_)) {
            exit.drop_permission();
        }
        if let Some(session) = &session {
            session(event);
        }
    }));
    taps
}

/// Whether the sign-in kept on this device is a household one, as the server
/// said. A missing person alone does not say so.
fn signed_in_as_household(store: &DeviceStore) -> bool {
    store.signed_in_generation().ok().flatten().is_some()
        && store.signed_in_household().unwrap_or(false)
}

/// A household device is a tablet, a phone or a computer (decision 2180). It
/// shows the idle screen, and the server sends glance bars only to a device
/// that announces one. A personal device must not announce it, as the model is
/// told what the device can do. A household computer does not let an assistant
/// act on windows or open the personal settings.
fn with_idle_screen_if_household(
    mut capabilities: Capabilities,
    store: &DeviceStore,
) -> Capabilities {
    if signed_in_as_household(store) {
        capabilities.always_on = true;
        capabilities.idle_screen = true;
        capabilities.window_control = false;
        capabilities.open_settings = false;
    }
    capabilities
}

/// Acts on what the server says this desktop is. `at_start` holds the store and
/// whether the run started as a household computer.
///
/// A run that started otherwise and becomes a household computer restarts the
/// app once, so that it starts without the personal desktop parts. The store it
/// asks is the one the next start reads too, so that start is a household one
/// and cannot restart again. One that is a person's gets the GNOME extension.
///
/// A household computer that was removed stops listening at once.
#[cfg(desktop)]
fn feed_desktop_kind(
    mut taps: VoiceTaps,
    app: tauri::AppHandle,
    at_start: Arc<OnceLock<(Arc<DeviceStore>, bool)>>,
) -> VoiceTaps {
    let text = taps.text.take();
    let restarted = AtomicBool::new(false);
    taps.text = Some(Box::new(move |message, stored| {
        if let Some(text) = &text {
            text(message, stored);
        }
        // The copy has kept who this device is by now.
        if !message.contains(HouseholdPeople::TYPE) && !message.contains("session.welcome") {
            return;
        }
        let Some((store, started_as_household)) = at_start.get() else {
            return;
        };
        let household = signed_in_as_household(store);
        if *started_as_household {
            if let Some(control) = app.try_state::<listening::ListeningControl>() {
                control.set_household(household);
            }
        } else if household {
            if restarted.swap(true, Ordering::Relaxed) {
                return;
            }
            // The next start opens on the main screens. The page says so itself
            // when the set-up ends, but the restart may come before that.
            let main = LastPageStore::keep(&**store, "main".to_owned());
            if let Err(error) = futures::executor::block_on(main) {
                eprintln!("heem: could not keep the last page: {error}");
            }
            app.request_restart();
        } else {
            #[cfg(target_os = "linux")]
            {
                settle_in_for_person(store);
                // Whether somebody is signed in may have changed.
                linux::tray::refresh_soon(&app);
            }
        }
    }));
    taps
}

/// The GNOME extension and the start at login are only for a desktop that is
/// known to be a person's.
#[cfg(target_os = "linux")]
fn settle_in_for_person(store: &DeviceStore) {
    if store.signed_in_person().ok().flatten().is_some() {
        linux::gnome_extension::install_for_person();
        linux::login_start::keep_for_person();
    }
}

/// Whether this start goes on with the voice step of the set-up.
#[cfg(desktop)]
fn voice_step_is_left(store: &DeviceStore) -> bool {
    let page = futures::executor::block_on(LastPageStore::kept(store));
    page.is_ok_and(|page| page.as_deref() == Some(storage::VOICE_STEP_PAGE))
}

/// The voice's taps, which also tell the own sounds (once they exist) about
/// each `voice.state` and the end of a session.
#[cfg(desktop)]
fn feed_sounds(mut taps: VoiceTaps, slot: Arc<OnceLock<Arc<sounds::Sounds>>>) -> VoiceTaps {
    if let Some(text) = taps.text.take() {
        let slot = slot.clone();
        taps.text = Some(Box::new(move |message, stored| {
            text(message, stored);
            if let Some(sounds) = slot.get() {
                sounds.on_server_text(message);
            }
        }));
    }
    if let Some(session) = taps.session.take() {
        taps.session = Some(Box::new(move |event| {
            if matches!(event, SessionEvent::Ended(_))
                && let Some(sounds) = slot.get()
            {
                sounds.session_ended();
            }
            session(event);
        }));
    }
    taps
}

/// The voice's taps, which also tell the listening (once it exists) what the
/// server does, so that the microphone is open while the server listens on.
#[cfg(desktop)]
fn feed_listening(mut taps: VoiceTaps, app: tauri::AppHandle) -> VoiceTaps {
    if let Some(text) = taps.text.take() {
        let app = app.clone();
        taps.text = Some(Box::new(move |message, stored| {
            text(message, stored);
            #[cfg(target_os = "linux")]
            linux::tray::on_server_text(&app, message);
            if let Some(control) = app.try_state::<listening::ListeningControl>() {
                listening::conversation::on_server_text(&control, message);
            }
        }));
    }
    if let Some(session) = taps.session.take() {
        taps.session = Some(Box::new(move |event| {
            if matches!(event, SessionEvent::Ended(_))
                && let Some(control) = app.try_state::<listening::ListeningControl>()
            {
                listening::conversation::session_ended(&control);
            }
            session(event);
        }));
    }
    taps
}

/// The desktop's voice, with the devices it runs on.
#[cfg(desktop)]
struct DeviceVoice {
    voice: voice::DesktopVoice,
    listening: voice::ListeningSwitch,
    /// The reply's speaker, which tells when it is missing.
    speaker: Arc<DeviceSoundOut>,
}

/// The desktop's voice and what the relay hands to it. There need not be a
/// microphone or a speaker yet: at login the sound server may still be starting,
/// and each is found when it comes.
#[cfg(desktop)]
fn desktop_voice_taps(microphone: &microphone::MicrophoneChoice) -> (VoiceTaps, DeviceVoice) {
    let speaker = Arc::new(DeviceSoundOut::new());
    let own_sounds = Arc::new(DeviceSoundOut::after(&speaker));
    // The microphone stamps each frame with the enrolment recorder's capture
    // generation, so no sound of a recording run is streamed to the server.
    let capture_generation = heem_bridge::enrolment_run::CaptureGeneration::default();
    let (taps, voice, listening) = voice_taps(
        Arc::new(
            DeviceSoundIn::new()
                .with_capture_generation(capture_generation.clone())
                .with_chosen_device(microphone.as_source()),
        ),
        speaker.clone(),
        voice::EchoCancelling::On,
    );
    // The app's own sounds have a second speaker, so they never touch the
    // reply's.
    let voice = voice
        .with_own_sounds(own_sounds)
        .with_capture_generation(capture_generation);
    (
        taps,
        DeviceVoice {
            voice,
            listening,
            speaker,
        },
    )
}

/// The voice on this microphone and speaker, with the taps that feed it from
/// the relay. Free of devices, so a test starts the desktop through it too.
#[cfg(desktop)]
fn voice_taps(
    sound_in: Arc<dyn SoundIn>,
    sound_out: Arc<dyn SoundOut>,
    echo: voice::EchoCancelling,
) -> (VoiceTaps, voice::DesktopVoice, voice::ListeningSwitch) {
    let (inbox, listening, voice) = voice::desktop_voice(sound_in, sound_out, echo);
    let text_inbox = inbox.clone();
    let session_inbox = inbox.clone();
    let taps = VoiceTaps {
        text: Some(Box::new(move |text, _stored| {
            text_inbox.on_server_text(text)
        })),
        binary: Some(Box::new(move |bytes| inbox.on_server_binary(bytes))),
        session: Some(Box::new(move |event| session_inbox.on_session_event(event))),
        capabilities: Some(Capabilities {
            microphone: true,
            speaker: true,
            ..desktop_capabilities()
        }),
    };
    (taps, voice, listening)
}

/// What every desktop can do, with or without a voice.
#[cfg(desktop)]
fn desktop_capabilities() -> Capabilities {
    Capabilities {
        screen: true,
        text_input: true,
        // The desktop draws the live character from the figure's package.
        character: Some(CharacterView::Live),
        window_control: windows::window_control_available(),
        // The desktop opens its own settings when asked.
        open_settings: true,
        // Chat draws the cards an assistant composes.
        a2ui_catalog: Some(A2UI_CATALOG),
        // The media player card plays music and videos.
        media: true,
        ..Capabilities::default()
    }
}

/// The relay core as the app sets it up from its data folder, with the device
/// store it keeps its sign-in, last page and sync state in.
#[cfg(test)]
fn relay_core(data_dir: &Path) -> Result<(RelayCore, Arc<DeviceStore>), Box<dyn Error>> {
    relay_core_with(data_dir, VoiceTaps::default())
}

/// Like [`relay_core`], with the voice's taps on the relay.
#[cfg(test)]
fn relay_core_with(
    data_dir: &Path,
    voice: VoiceTaps,
) -> Result<(RelayCore, Arc<DeviceStore>), Box<dyn Error>> {
    let (core, store, _copy) = relay_core_with_copy(data_dir, voice)?;
    Ok((core, store))
}

/// Whether this is the welcome of a Heem server.
fn is_welcome(text: &str) -> bool {
    text.contains(Welcome::TYPE)
        && heem_protocol::Envelope::from_json(text)
            .is_ok_and(|envelope| matches!(envelope.decode::<Welcome>(), Some(Ok(_))))
}

/// The relay core, its device store and the device's copy the page reads.
type CoreParts = (RelayCore, Arc<DeviceStore>, Arc<device_copy::DeviceCopy>);

/// Like [`relay_core_with`], and the device's copy the page reads
/// (`device_copy.*`), which the relay answers from.
#[cfg(test)]
fn relay_core_with_copy(data_dir: &Path, voice: VoiceTaps) -> Result<CoreParts, Box<dyn Error>> {
    relay_core_with_finder(data_dir, voice).map(|(parts, _finder)| parts)
}

/// Like [`relay_core_with_copy`], and the finder of the way home, which has to
/// follow the network once the relay runs.
fn relay_core_with_finder(
    data_dir: &Path,
    voice: VoiceTaps,
) -> Result<(CoreParts, Arc<HomeFinder>), Box<dyn Error>> {
    let file = stored_server::path(data_dir);
    let (store, sync) = device_sync(data_dir)?;
    let stored = stored_server::read(&file);

    let pinned = Arc::new(PinnedNetwork::new(
        stored.as_ref().and_then(|server| server.pin.clone()),
    ));
    // The server the page chose last, and the last one written to disk: the
    // address of the set-up, which stands for the server also when another one
    // is used, and the server's key.
    let choice = Arc::new(ServerChoice::new(file, stored.clone()));
    // The way there, over whichever of the server's addresses works.
    let finder = Arc::new(HomeFinder::new(pinned.clone(), store.clone()));
    let core = match &stored {
        Some(server) => RelayCore::new(finder.clone(), connection_url(&server.address)),
        None => RelayCore::waiting(finder.clone()),
    };
    // The relay keeps the sign-in and the last page in the device store, and
    // runs the device's side of sync over the same store.
    let core = core
        .with_stores(store.clone(), store.clone())
        .with_sync(sync);
    // The figure files service acts on the figures the server tells, one
    // message at a time in the order they came. It knows the server the app is
    // connected to, and only with a pinned key.
    let connection = figures::connection_source(choice.chosen(), store.clone(), {
        let finder = finder.clone();
        move || finder.reached_connection()
    });
    // The page's reads of the device's copy: answered from the store, and told
    // about the server's push results.
    let copy = Arc::new(device_copy::DeviceCopy::new(
        store.clone(),
        connection.clone(),
    ));
    let time_keeping_copy = copy.clone();
    tauri::async_runtime::spawn(async move {
        time_keeping_copy.keep_up_to_date_time_each_minute().await;
    });
    let figure_queue = figures::start(
        figures::FigureService::new(connection, &store).with_stored_notice(copy.figure_notice()),
    );
    let voice_text = voice.text;
    let copy_text = copy.clone();
    let mut core = core.with_device_copy(copy.clone());
    let finder_text = finder.clone();
    let (welcomed_choice, welcomed_pin) = (choice.clone(), pinned.clone());
    #[cfg(target_os = "linux")]
    let request_store = store.clone();
    core = core.with_server_message_observer(move |text| {
        // Before anything that asks for the connection: its key counts from here.
        if is_welcome(text) {
            welcomed_choice.welcomed(welcomed_pin.pinned());
            finder_text.welcomed();
        }
        finder_text.on_server_text(text);
        figure_queue.push(text);
        // What the device store could not take is not confirmed by the phone,
        // so the server sends it again: a delivery is still shown, a change
        // or a removal is not passed on.
        let stored = copy_text.on_server_text(text);
        #[cfg(desktop)]
        windows::on_server_text(text);
        #[cfg(target_os = "linux")]
        linux::notifications::on_server_text(text, &request_store);
        if let Some(voice_text) = &voice_text {
            voice_text(text, stored);
        }
    });
    if let Some(binary) = voice.binary {
        core = core.with_binary_observer(binary);
    }
    // The device's copy keeps the connection it asks the server for the people
    // on; the voice hears the same events.
    let copy_session = copy.clone();
    let voice_session = voice.session;
    let finder_session = finder.clone();
    core = core.with_session_observer(move |event| {
        finder_session.on_session_event(&event);
        copy_session.on_session_event(&event);
        #[cfg(desktop)]
        windows::on_session_event(&event);
        #[cfg(target_os = "linux")]
        {
            linux::notifications::on_session_event(&event);
            linux::tray::on_session_event(&event);
        }
        if let Some(voice_session) = &voice_session {
            voice_session(event);
        }
    });
    if let Some(capabilities) = voice.capabilities {
        // The idle-screen flags are resolved at each hello, from the sign-in
        // stored at that moment, not from the state at process start.
        let resolve_store = store.clone();
        core = core
            .with_capabilities(capabilities)
            .with_capabilities_resolver(move |capabilities| {
                with_idle_screen_if_household(capabilities, &resolve_store)
            });
    }
    // A credential goes only with the key it was granted under.
    let core = core.with_connection_key({
        let pinned = pinned.clone();
        move || pinned.pinned()
    });

    // The page chose a server: pin its key (none: trust the first connection).
    core.on_connect({
        let finder = finder.clone();
        move |connect| {
            let fingerprint = connect.server_key_fingerprint.clone();
            let pin = choice.choose(&connect.address, fingerprint, |key| finder.known_at(key));
            pinned.set_pinned(pin);
        }
    });

    Ok(((core, store, copy), finder))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    app_log_lines::keep_panics();
    // Before anything is set up: it may start the program again.
    #[cfg(target_os = "linux")]
    command_keys::pass_activation_token_on();
    // Before GTK starts: it is the app id of every window on Wayland, and their
    // `WM_CLASS` on X11. A desktop finds the icon by the desktop file of that name.
    // Not Tauri's `enableGTKAppId`: with it GTK itself hands a second start to this
    // process, before the single-instance plugin sees `--toggle-microphone`.
    #[cfg(target_os = "linux")]
    gtk::glib::set_prgname(Some(listening::portal::APP_ID));
    let page = page();
    let fake = use_fake_core();

    // The enrolment recorder and a call end when the page that started them
    // goes away.
    let builder = tauri::Builder::default()
        .manage(enrolment::EnrolmentOwner::default())
        // What the server answers to this device's removal, for a reset.
        .manage(reset::ServerRemoval::of_process())
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Started) {
                enrolment::page_gone(webview.app_handle(), webview.label());
                #[cfg(desktop)]
                listening::call::page_gone(webview.app_handle(), webview.label());
                #[cfg(desktop)]
                assistant_window::page_gone(webview.app_handle(), webview.label());
            }
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                enrolment::page_gone(window.app_handle(), window.label());
                #[cfg(desktop)]
                listening::call::page_gone(window.app_handle(), window.label());
                #[cfg(desktop)]
                if window.label() == "main" {
                    card_window::main_window_gone(window.app_handle());
                    heem_bridge::tauri::begin_without_a_main_window(window.app_handle());
                }
            }
        });
    #[cfg(desktop)]
    let builder = builder
        .manage(card_window::Surroundings::default())
        .manage(card_text::CardText::default());
    #[cfg(target_os = "linux")]
    let builder = builder.manage(app_update::AppUpdates::default());
    #[cfg(mobile)]
    let builder = builder.manage(kiosk_exit::KioskExit::of_process());
    // Toggles that come before the controller exists are counted here.
    #[cfg(desktop)]
    let builder = builder.manage(listening::MicrophoneToggles::new(
        std::env::args().any(|arg| arg == listening::TOGGLE_MICROPHONE_FLAG),
    ));
    #[cfg(desktop)]
    let builder = builder.manage(command_keys::EarlyRequests::new(
        &std::env::args().collect::<Vec<_>>(),
    ));
    // First of the plugins: a second start hands its command line to this
    // process and quits. `--toggle-microphone` opens or closes the microphone,
    // `--toggle-mute` mutes or unmutes it, `--open-launcher` opens the launcher.
    // Without a flag the app comes forward: the launcher, or the main window.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        if argv
            .iter()
            .any(|arg| arg == listening::TOGGLE_MICROPHONE_FLAG)
            && let Some(toggles) = app.try_state::<listening::MicrophoneToggles>()
        {
            toggles.toggle();
        }
        if let Some(requests) = app.try_state::<command_keys::EarlyRequests>() {
            requests.hand_over(app, &argv);
        }
    }));
    let builder = builder
        .plugin(heem_bridge::tauri::plugin())
        .setup(move |app| {
            // The phone's relay may run already, without the screens.
            #[cfg(target_os = "android")]
            if !fake {
                let page = match phone_relay::open_screens(app)? {
                    Ok(()) => page.as_str(),
                    Err(failed) => failed,
                };
                build_main_window(app, page)?;
                return Ok(());
            }
            // The data folder's lock, and a reset or sign out left to do, come
            // before anything opens the device store. The fake core has none.
            #[cfg(not(target_os = "android"))]
            if !fake && let Err(page) = reset::before_the_store(app, &app.path().app_data_dir()?) {
                build_main_window(app, page)?;
                return Ok(());
            }
            #[cfg(all(debug_assertions, target_os = "android"))]
            let bridge = fake_bridge();
            #[cfg(all(debug_assertions, not(target_os = "android")))]
            let bridge = if fake {
                fake_bridge()
            } else {
                relay_bridge(app)?
            };
            #[cfg(all(not(debug_assertions), not(target_os = "android")))]
            // `fake` is false in a release: no fake core is built.
            let bridge = relay_bridge(app)?;
            #[cfg(any(debug_assertions, not(target_os = "android")))]
            heem_bridge::tauri::attach(app.handle(), bridge);
            // Hand the toggles counted so far (the first start's own flag too)
            // to the controller. With no controller they stay counted.
            #[cfg(desktop)]
            if let Some(control) = app.try_state::<listening::ListeningControl>() {
                app.state::<listening::MicrophoneToggles>()
                    .attach(control.inner().clone());
            }
            // A household computer has none of a personal desktop's parts: no
            // launcher, tray or captured notifications.
            #[cfg(desktop)]
            let household = app
                .try_state::<Arc<DeviceStore>>()
                .is_some_and(|store| signed_in_as_household(&store));
            #[cfg(desktop)]
            if !household {
                command_keys::start(app.handle());
                // The tray and the notification service are the Linux glue's.
                #[cfg(target_os = "linux")]
                {
                    linux::tray::build_tray(app.handle());
                    let store = app.try_state::<Arc<DeviceStore>>();
                    linux::notifications::start(store.as_ref().map(|store| (**store).clone()));
                    if let Some(store) = store {
                        settle_in_for_person(&store);
                    }
                }
            }
            // Before the main window, which draws the cards itself without it.
            // A household computer has them in its full screen.
            #[cfg(desktop)]
            if !household {
                card_text::start(app.handle());
                card_window::create(app);
                // Also before the main window, which keeps the assistant's
                // page where there is no such window.
                assistant_window::create(app);
                // The launcher's own window, hidden, so its page listens from
                // the start. The main window has no areas when this one does.
                launcher::create_launcher_window(app)?;
            }
            // A start at login opens no window. The tray, the launcher and a
            // second start open it. With nobody signed in the window opens: a
            // sign-out starts the app again with the same flag. So it does with
            // the voice step left, after another person paired the computer.
            // Once the set-up is done the launcher opens in its place.
            #[cfg(target_os = "linux")]
            let in_tray = linux::login_start::started_in_tray()
                && app.try_state::<Arc<DeviceStore>>().is_some_and(|store| {
                    store.signed_in_person().ok().flatten().is_some() && !voice_step_is_left(&store)
                });
            #[cfg(not(target_os = "linux"))]
            let in_tray = false;
            #[cfg(desktop)]
            let opens_launcher = launcher::stands_for_the_app(app);
            #[cfg(not(desktop))]
            let opens_launcher = false;
            if in_tray || opens_launcher {
                heem_bridge::tauri::begin_without_a_main_window(app.handle());
            } else {
                build_main_window(app, &page)?;
            }
            #[cfg(target_os = "linux")]
            if household {
                linux::gnome_extension::remove_for_household();
                linux::login_start::remove_for_household();
                if let Some(window) = app.get_webview_window("main") {
                    linux::keep_awake::start(&window);
                }
            }
            #[cfg(desktop)]
            if !household {
                let requests = app.state::<command_keys::EarlyRequests>();
                if !in_tray && opens_launcher {
                    requests.app_started();
                }
                requests.launcher_ready(app.handle());
            }
            #[cfg(target_os = "linux")]
            app_update::start(app.handle());
            Ok(())
        });
    // Finding servers: the desktop browses itself, Android uses the system's
    // API (`discovery`).
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(computer_comfort::ComputerControls::default())
        .manage(discovery::desktop::Searching::default());
    #[cfg(desktop)]
    let builder = builder.invoke_handler(card_window::guarded(tauri::generate_handler![
        heem_bridge::tauri::bridge_send,
        heem_bridge::tauri::bridge_ready,
        heem_bridge::tauri::bridge_closed,
        discovery::desktop::discovery_start,
        discovery::desktop::discovery_stop,
        listening::commands::listening_setting,
        listening::commands::listening_set_muted,
        listening::commands::listening_set_conversation_muted,
        listening::commands::listening_set_always,
        listening::commands::listening_set_push_to_talk_keys,
        command_keys::command_keys,
        command_keys::command_keys_set,
        sounds::player::notification_sound,
        sounds::player::clipboard_arrival_sound,
        card_text::card_text_status,
        card_text::card_text_choose_detail,
        card_text::card_text_treat_as_shared,
        card_text::cards_need_new_sign_in,
        card_window::card_surroundings,
        card_window::cards_show,
        card_window::cards_hide,
        card_window::timers_in_sight,
        card_window::timer_card_click,
        microphone::microphone_inputs,
        microphone::microphone_chosen,
        microphone::microphone_choose,
        enrolment::enrolment_recorder_start,
        enrolment::enrolment_recorder_pause,
        enrolment::enrolment_recorder_cancel,
        enrolment::enrolment_recorder_finish,
        closed_cards::card_closed,
        closed_cards::card_close,
        closed_cards::closed_wake_word_phrases,
        closed_cards::wake_word_card_close,
        computer_comfort::computer_comfort_read,
        computer_comfort::computer_volume_set,
        computer_comfort::computer_brightness_set,
        applications::launch_application,
        applications::launcher_application_icons,
        applications::launcher_applications,
        mail_opener::open_email_in_mail,
        open_page::open_page,
        assistant_window::assistant_window_open,
        window_messages::window_message_send,
        assistant_window::assistant_window_ready,
        assistant_window::assistant_window_close_taken,
        assistant_window::main_window_is_open,
        listening::call::conversation_end,
        assistant_window::assistant_window_show,
        assistant_window::assistant_window_arrange,
        assistant_window::assistant_window_hide,
        assistant_window::assistant_window_settings,
        assistant_window::assistant_window_settings_save,
        launcher::launcher_action_scores,
        launcher::launcher_action_used,
        launcher::launcher_hide,
        launcher::launcher_hand_over,
        launcher::launcher_after_set_up,
        launcher::launcher_page_listens,
        launcher::main_window_close,
        launcher::main_window_show_again,
        launcher::main_window_shows,
        launcher::launcher_set_size,
        launcher::launcher_keep_size,
        media_relay::media_relay_address,
        media_relay::media_relay_youtube_address,
        stated_capabilities::device_capabilities,
        app_log_lines::app_log_lines_keep,
        reset::reset_begin,
        reset::reset_restart,
        reset::start_again,
        reset::reset_instead,
        #[cfg(target_os = "linux")]
        app_update::app_update_status,
        #[cfg(target_os = "linux")]
        app_update::check_app_update,
        #[cfg(target_os = "linux")]
        app_update::set_release_candidates_allowed,
        #[cfg(target_os = "linux")]
        app_update::start_app_upgrade,
        #[cfg(target_os = "linux")]
        app_update::cancel_app_upgrade,
        #[cfg(target_os = "linux")]
        app_update::open_update_screen
    ]));
    // The phone opens the admin panel's one-time link in its browser. The
    // desktop opens its links itself (`open_page`).
    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri_plugin_opener::init());
    #[cfg(mobile)]
    let builder = builder.invoke_handler(tauri::generate_handler![
        heem_bridge::tauri::bridge_send,
        heem_bridge::tauri::bridge_ready,
        heem_bridge::tauri::bridge_closed,
        #[cfg(target_os = "android")]
        discovery::android::discovery_start,
        #[cfg(target_os = "android")]
        discovery::android::discovery_stop,
        enrolment::enrolment_recorder_start,
        enrolment::enrolment_recorder_pause,
        enrolment::enrolment_recorder_cancel,
        enrolment::enrolment_recorder_finish,
        closed_cards::card_closed,
        closed_cards::card_close,
        closed_cards::closed_wake_word_phrases,
        closed_cards::wake_word_card_close,
        app_settings::open_app_settings,
        app_settings::open_do_not_disturb_settings,
        phone_voice::phone_listening_read,
        phone_voice::phone_listening_choose,
        phone_voice::phone_alarm_can_show,
        phone_voice::phone_alarm_rings_through_do_not_disturb,
        phone_voice::phone_alarm_ring_through_do_not_disturb,
        open_page::open_page,
        kiosk_exit::leave_kiosk,
        kiosk_exit::leave_kiosk_if_switched_off,
        stated_capabilities::device_capabilities,
        app_log_lines::app_log_lines_keep,
        reset::reset_begin,
        reset::reset_restart,
        reset::start_again,
        reset::reset_instead
    ]);
    #[cfg(target_os = "android")]
    builder
        .build(tauri::generate_context!())
        .expect("error while starting Heem")
        .run(phone_relay::on_run_event);
    #[cfg(not(target_os = "android"))]
    builder
        .run(tauri::generate_context!())
        .expect("error while running Heem");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sync_client_keeps_the_saved_copy_and_outbox_over_a_restart() {
        use futures::executor::block_on;
        use heem_protocol::ids::{ChangeId, LogId, Seq, Timestamp};
        use heem_protocol::sync::{Change, Events, LogEvent};

        let dir = tempfile::tempdir().unwrap();
        // The app's own set-up opens the store; the sync client works on it.
        let (_core, store) = relay_core(dir.path()).unwrap();
        let sync = SyncClient::new(store.sync_stores());
        for id in ["c1", "c2"] {
            block_on(sync.change(Change {
                change: ChangeId(id.to_owned()),
                log: LogId::Household,
                record_key: None,
                based_on: None,
                creates_record: false,
                kind: "list.item_added".to_owned(),
                data: serde_json::json!({ "id": id }),
            }))
            .unwrap();
        }
        let event = LogEvent {
            seq: Seq(1),
            kind: "list.item_added".to_owned(),
            record_key: None,
            by: None,
            at: Timestamp(1),
            data: serde_json::json!({}),
        };
        block_on(sync.on_events(Events {
            log: LogId::Household,
            events: vec![event],
        }))
        .unwrap();
        drop(sync);
        drop(store);
        drop(_core);

        let (_core, store) = relay_core(dir.path()).unwrap();
        let sync = SyncClient::new(store.sync_stores());
        let waiting = block_on(sync.waiting()).unwrap();
        let ids: Vec<_> = waiting.iter().map(|c| c.change.0.as_str()).collect();
        assert_eq!(ids, ["c1", "c2"]);
        let saved = block_on(sync.events(&LogId::Household, Seq(0))).unwrap();
        assert_eq!(saved.len(), 1);
        let (follow, push) = block_on(sync.on_connected()).unwrap();
        assert_eq!(follow.from.len(), 1);
        assert_eq!(follow.from[0].log, LogId::Household);
        assert_eq!(follow.from[0].after, Seq(1));
        assert_eq!(push.unwrap().changes.len(), 2);
    }
}
