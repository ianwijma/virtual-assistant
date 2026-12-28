//! The tray icon (decisions 313, 366, 451): the solid small logo, and a menu
//! with the launcher, the assistant, the mute, the switch that hides the text of
//! the cards, the settings, whether it listens, the state of the connection,
//! quit and the version. The launcher and the mute name the key that does the same. While the
//! microphone is muted the icon is a red slashed microphone.
//! On Linux it needs `libayatana-appindicator3` at run time.

use std::sync::{Arc, Mutex, OnceLock};

use heem_bridge::relay::SessionEvent;
use heem_protocol::session::Welcome;
use heem_protocol::{Envelope, Message};
use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::assistant_window;
use crate::card_text::{self, CardDetail, CardTextChoices};
use crate::command_keys::{CommandKeys, KeyCommand};
use crate::launcher::{LauncherCommand, bring_launcher_forward, launcher_hand_over};
use crate::listening::{ListeningControl, ListeningStatus};
use crate::storage::DeviceStore;

const TRAY_ID: &str = "heem";
const MENU_LAUNCHER: &str = "tray-launcher";
const MENU_ASSISTANT: &str = "tray-assistant";
const MENU_MUTE: &str = "tray-mute";
const MENU_UNMUTE: &str = "tray-unmute";
const MENU_HIDE_CARD_TEXT: &str = "tray-hide-card-text";
const MENU_SHOW_CARD_TEXT: &str = "tray-show-card-text";
const MENU_SETTINGS: &str = "tray-settings";
const MENU_QUIT: &str = "tray-quit";

/// The logo in one mid grey, 64x64 (decision 451). Tauri has no template icon on
/// Linux, so the grey is chosen to read on a light and a dark panel.
const ICON_PNG: &[u8] = include_bytes!("../../icons/tray.png");

/// A white slashed microphone on red, 64x64 (`tray-muted.svg`).
const MUTED_ICON_PNG: &[u8] = include_bytes!("../../icons/tray-muted.png");

/// The state of the connection to the server, as the menu shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Connected,
    Disconnected,
}

impl ConnectionState {
    fn label(self) -> &'static str {
        match self {
            Self::Connected => "Connected",
            Self::Disconnected => "Not connected",
        }
    }
}

/// The app whose tray follows the connection, set once the tray exists.
static APP: OnceLock<AppHandle> = OnceLock::new();

/// The last state of the connection seen, kept even before the tray exists:
/// the relay may sign in before the app's setup builds the tray.
static LAST_STATE: Mutex<ConnectionState> = Mutex::new(ConnectionState::Disconnected);

/// The menu line that shows the connection state, kept to change its text.
struct ConnectionLine(Mutex<MenuItem<Wry>>);

/// The menu lines of the commands, kept to change their text.
#[derive(Clone)]
struct CommandLines {
    menu: Menu<Wry>,
    launcher: MenuItem<Wry>,
    /// None without a voice: there is nothing to mute.
    mutes: Option<MuteLines>,
    cards: CardLines,
    /// Whether it listens. None without a voice.
    listening: Option<MenuItem<Wry>>,
    version: MenuItem<Wry>,
}

/// Two lines for the switch that hides the text of the cards, of which the menu
/// shows one, as with the mute. None when the person chose that a card shows
/// everything while the screen is shared: there is nothing to hide then.
#[derive(Clone)]
struct CardLines {
    hide: MenuItem<Wry>,
    show: MenuItem<Wry>,
}

impl CardLines {
    fn of(&self, line: CardLine) -> &MenuItem<Wry> {
        match line {
            CardLine::Hide => &self.hide,
            CardLine::Show => &self.show,
        }
    }
}

/// Which of the two shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CardLine {
    Hide,
    Show,
}

fn card_line(choices: CardTextChoices) -> Option<CardLine> {
    match choices {
        CardTextChoices {
            detail_while_shared: CardDetail::Everything,
            ..
        } => None,
        CardTextChoices {
            treated_as_shared: true,
            ..
        } => Some(CardLine::Show),
        _ => Some(CardLine::Hide),
    }
}

/// What a click on a line of the cards asks for, whatever holds by then.
fn hiding_asked_for(line: &str) -> Option<bool> {
    match line {
        MENU_HIDE_CARD_TEXT => Some(true),
        MENU_SHOW_CARD_TEXT => Some(false),
        _ => None,
    }
}

/// Two lines, each with one meaning, of which the menu shows one. A click does
/// what the line said, also when the mute has changed since it was drawn.
#[derive(Clone)]
struct MuteLines {
    mute: MenuItem<Wry>,
    unmute: MenuItem<Wry>,
}

/// Where the shown one stands, below the launcher and the assistant.
const MUTE_PLACE: usize = 2;

/// What a click on a line of the mute asks for, whatever holds by then.
fn mute_asked_for(line: &str) -> Option<bool> {
    match line {
        MENU_MUTE => Some(true),
        MENU_UNMUTE => Some(false),
        _ => None,
    }
}

/// What the tray shows of the commands.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CommandLabels {
    launcher: String,
    mute: String,
    unmute: String,
    muted: bool,
    card_line: Option<CardLine>,
    listening: String,
    version: String,
}

/// The version the server last said it runs.
static SERVER_VERSION: Mutex<Option<String>> = Mutex::new(None);

/// The version, as at the foot of the other menus: the server's too when it is
/// another one, as both are updated together.
fn version_label(app_version: &str, server_version: Option<&str>) -> String {
    match server_version {
        Some(server) if server != app_version => format!("App {app_version}, server {server}"),
        _ => format!("Heem {app_version}"),
    }
}

/// A message from the server. Only a welcome is used.
pub fn on_server_text(app: &AppHandle, message: &str) {
    if !message.contains(Welcome::TYPE) {
        return;
    }
    let welcome = Envelope::from_json(message)
        .ok()
        .and_then(|envelope| envelope.decode::<Welcome>());
    if let Some(Ok(welcome)) = welcome {
        *SERVER_VERSION.lock().unwrap_or_else(|e| e.into_inner()) = Some(welcome.server_version);
        refresh_soon(app);
    }
}

/// Whether this computer has a home that hears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Home {
    NobodySignedIn,
    OutOfReach,
    Connected,
}

/// Why nothing at all is heard, whatever the person does. The first reason that
/// holds is told.
fn nothing_heard_because(status: &ListeningStatus, home: Home) -> Option<&'static str> {
    [
        (status.muted, "the microphone is muted"),
        (
            !status.lock_state_known,
            "cannot see if the computer is locked",
        ),
        (status.locked, "the computer is locked"),
        (status.microphone_missing, "the microphone is not available"),
        (home == Home::NobodySignedIn, "nobody is signed in"),
        (home == Home::OutOfReach, "cannot reach home"),
    ]
    .into_iter()
    .find_map(|(holds, reason)| holds.then_some(reason))
}

/// Whether the computer listens, and why not. A person who says the wake word
/// and gets no answer finds the reason here.
fn listening_label(status: &ListeningStatus, home: Home) -> String {
    let off = |reason: &str| format!("Listening is off: {reason}");
    if let Some(reason) = nothing_heard_because(status, home) {
        off(reason)
    } else if status.talk_key_on || status.call_on {
        "Listening".to_owned()
    } else if !status.always_listening_on {
        // It may listen on after an answer.
        if status.microphone_open {
            "Listening".to_owned()
        } else {
            "Listening is off".to_owned()
        }
    } else if let Some(name) = &status.paused_by {
        let name = if name.is_empty() { "another app" } else { name };
        format!("Listening is paused by {name}")
    } else if !status.recorders_known {
        off("cannot see if another app records")
    } else {
        "Listening".to_owned()
    }
}

fn home_of(app: &AppHandle) -> Home {
    let signed_in = app
        .try_state::<Arc<DeviceStore>>()
        .is_some_and(|store| store.signed_in_person().ok().flatten().is_some());
    let connection = *LAST_STATE.lock().unwrap_or_else(|e| e.into_inner());
    match connection {
        _ if !signed_in => Home::NobodySignedIn,
        ConnectionState::Connected => Home::Connected,
        ConnectionState::Disconnected => Home::OutOfReach,
    }
}

/// What it shows now. Held while it changes, so the last change wins.
static SHOWN: Mutex<Option<CommandLabels>> = Mutex::new(None);

/// A menu line with the key that does the same behind it.
fn with_key(text: &str, key: Option<String>) -> String {
    match key {
        Some(key) => format!("{text} ({key})"),
        None => text.to_owned(),
    }
}

fn command_labels(app: &AppHandle) -> CommandLabels {
    let key = |command| {
        app.try_state::<CommandKeys>()
            .and_then(|keys| keys.shortcut(command))
            .and_then(|shortcut| shortcut.key_words())
    };
    let status = app
        .try_state::<ListeningControl>()
        .map(|control| control.status());
    CommandLabels {
        launcher: with_key("Open the launcher", key(KeyCommand::OpenLauncher)),
        mute: with_key("Mute the microphone", key(KeyCommand::ToggleMute)),
        unmute: with_key("Unmute the microphone", key(KeyCommand::ToggleMute)),
        muted: status.as_ref().is_some_and(|status| status.muted),
        card_line: card_line(card_text::choices(app)),
        listening: status
            .as_ref()
            .map(|status| listening_label(status, home_of(app)))
            .unwrap_or_default(),
        version: version_label(
            heem_bridge::APP_VERSION,
            SERVER_VERSION
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_deref(),
        ),
    }
}

fn picture(png: &[u8]) -> Result<Image<'static>, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .map_err(|error| error.to_string())?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("icon too large")?];
    let frame = reader
        .next_frame(&mut pixels)
        .map_err(|error| error.to_string())?;
    pixels.truncate(frame.buffer_size());
    Ok(Image::new_owned(pixels, frame.width, frame.height))
}

/// Put the icon in the system tray. A failure is logged and does not stop the app.
pub fn build_tray(app: &AppHandle) {
    if let Err(error) = try_build_tray(app) {
        eprintln!("heem: could not make the tray icon: {error}");
    }
}

fn try_build_tray(app: &AppHandle) -> Result<(), String> {
    let item = |id: &str, text: &str, enabled: bool| {
        MenuItem::with_id(app, id, text, enabled, None::<&str>).map_err(|e| e.to_string())
    };
    let labels = command_labels(app);
    let launcher = item(MENU_LAUNCHER, &labels.launcher, true)?;
    let mutes = match app.try_state::<ListeningControl>() {
        Some(_) => Some(MuteLines {
            mute: item(MENU_MUTE, &labels.mute, true)?,
            unmute: item(MENU_UNMUTE, &labels.unmute, true)?,
        }),
        None => None,
    };
    let cards = CardLines {
        hide: item(MENU_HIDE_CARD_TEXT, "Hide the text of cards", true)?,
        show: item(MENU_SHOW_CARD_TEXT, "Show the text of cards", true)?,
    };
    let listening = match &mutes {
        Some(_) => Some(item("tray-listening", &labels.listening, false)?),
        None => None,
    };
    let settings = item(MENU_SETTINGS, "Settings", true)?;
    let connection = item(
        "tray-connection",
        ConnectionState::Disconnected.label(),
        false,
    )?;
    let line = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let quit = item(MENU_QUIT, "Quit", true)?;
    let version = item("tray-version", &labels.version, false)?;
    let assistant = item(MENU_ASSISTANT, "Open the assistant", true)?;
    let menu = Menu::with_items(app, &[&launcher, &assistant]).map_err(|e| e.to_string())?;
    // The refresh below puts the other one there when it is muted already.
    if let Some(mutes) = &mutes {
        menu.append(&mutes.mute).map_err(|e| e.to_string())?;
    }
    menu.append(&settings).map_err(|e| e.to_string())?;
    if let Some(listening) = &listening {
        menu.append(listening).map_err(|e| e.to_string())?;
    }
    menu.append_items(&[&connection, &line, &quit, &version])
        .map_err(|e| e.to_string())?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(picture(ICON_PNG)?)
        .tooltip("Heem")
        .menu(&menu)
        .on_menu_event(on_menu_event)
        .build(app)
        .map_err(|e| e.to_string())?;
    app.manage(ConnectionLine(Mutex::new(connection)));
    app.manage(CommandLines {
        menu,
        launcher,
        mutes,
        cards,
        listening,
        version,
    });
    let _ = APP.set(app.clone());
    // Apply what the relay already told, before the tray existed.
    let last = *LAST_STATE.lock().unwrap_or_else(|e| e.into_inner());
    set_connection_state(app, last);
    refresh_soon(app);
    Ok(())
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        MENU_LAUNCHER => bring_launcher_forward(app),
        MENU_ASSISTANT => assistant_window::open(app, false),
        line @ (MENU_MUTE | MENU_UNMUTE) => {
            if let (Some(muted), Some(control)) =
                (mute_asked_for(line), app.try_state::<ListeningControl>())
            {
                control.set_muted(muted);
            }
        }
        line @ (MENU_HIDE_CARD_TEXT | MENU_SHOW_CARD_TEXT) => {
            if let Some(hide) = hiding_asked_for(line)
                && let Err(error) = card_text::treat_as_shared(app, hide)
            {
                eprintln!("heem: could not keep the switch of the cards: {error}");
            }
        }
        MENU_SETTINGS => {
            if let Err(error) = launcher_hand_over(app.clone(), LauncherCommand::OpenSettings) {
                eprintln!("heem: could not open the settings from the tray: {error}");
            }
        }
        MENU_QUIT => app.exit(0),
        _ => {}
    }
}

/// Show the keys and the mute as they are now. On a thread of its own, since a
/// change of the menu waits for the main thread: the caller may be that thread,
/// or hold a lock that it waits for. Before the tray exists it does nothing.
pub fn refresh_soon(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(error) = refresh(&app) {
            eprintln!("heem: could not update the tray: {error}");
        }
    });
}

fn refresh(app: &AppHandle) -> Result<(), String> {
    let Some(lines) = app
        .try_state::<CommandLines>()
        .map(|lines| lines.inner().clone())
    else {
        return Ok(());
    };
    let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let labels = command_labels(app);
    if shown.as_ref() == Some(&labels) {
        return Ok(());
    }
    let text = |error: tauri::Error| error.to_string();
    lines.launcher.set_text(&labels.launcher).map_err(text)?;
    lines.version.set_text(&labels.version).map_err(text)?;
    if let Some(listening) = &lines.listening {
        listening.set_text(&labels.listening).map_err(text)?;
    }
    let changed = shown.as_ref().is_some_and(|before| before.muted) != labels.muted;
    if let Some(MuteLines { mute, unmute }) = &lines.mutes {
        mute.set_text(&labels.mute).map_err(text)?;
        unmute.set_text(&labels.unmute).map_err(text)?;
        if changed {
            let (old, new) = if labels.muted {
                (mute, unmute)
            } else {
                (unmute, mute)
            };
            lines.menu.remove(old).map_err(text)?;
            lines.menu.insert(new, MUTE_PLACE).map_err(text)?;
        }
    }
    // Below the mute. The tray is made without it, so the first time it comes.
    let card_line_before = shown.as_ref().and_then(|before| before.card_line);
    if card_line_before != labels.card_line {
        if let Some(line) = card_line_before {
            lines.menu.remove(lines.cards.of(line)).map_err(text)?;
        }
        if let Some(line) = labels.card_line {
            let place = MUTE_PLACE + usize::from(lines.mutes.is_some());
            lines
                .menu
                .insert(lines.cards.of(line), place)
                .map_err(text)?;
        }
    }
    if changed && let Some(tray) = app.tray_by_id(TRAY_ID) {
        let icon = if labels.muted {
            MUTED_ICON_PNG
        } else {
            ICON_PNG
        };
        tray.set_icon(Some(picture(icon)?)).map_err(text)?;
    }
    *shown = Some(labels);
    Ok(())
}

/// Follow the connection to the server: signed in shows "Connected", an
/// ended connection "Not connected".
pub fn on_session_event(event: &SessionEvent) {
    let state = match event {
        SessionEvent::SignedIn(_) => ConnectionState::Connected,
        SessionEvent::Ended(_) => ConnectionState::Disconnected,
        SessionEvent::Started(_) => return,
    };
    *LAST_STATE.lock().unwrap_or_else(|e| e.into_inner()) = state;
    if let Some(app) = APP.get() {
        set_connection_state(app, state);
        refresh_soon(app);
    }
}

/// Show the state of the connection in the tray menu.
pub fn set_connection_state(app: &AppHandle, state: ConnectionState) {
    // `set_text` waits for the main thread: no lock is held across it.
    let item = app
        .try_state::<ConnectionLine>()
        .and_then(|line| line.0.lock().ok().map(|item| item.clone()));
    if let Some(item) = item
        && let Err(error) = item.set_text(state.label())
    {
        eprintln!("heem: could not update the tray's connection line: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_servers_version_is_named_when_it_is_another() {
        assert_eq!(version_label("1.0.0", None), "Heem 1.0.0");
        assert_eq!(version_label("1.0.0", Some("1.0.0")), "Heem 1.0.0");
        assert_eq!(
            version_label("1.0.0", Some("1.1.0")),
            "App 1.0.0, server 1.1.0"
        );
    }

    #[test]
    fn both_icons_are_pictures_of_64_by_64() {
        for png in [ICON_PNG, MUTED_ICON_PNG] {
            let picture = picture(png).unwrap();
            assert_eq!((picture.width(), picture.height()), (64, 64));
            // Tauri takes four bytes a pixel.
            assert_eq!(picture.rgba().len(), 64 * 64 * 4);
        }
    }

    #[test]
    fn a_line_of_the_mute_does_what_it_says() {
        assert_eq!(mute_asked_for(MENU_MUTE), Some(true));
        assert_eq!(mute_asked_for(MENU_UNMUTE), Some(false));
        assert_eq!(mute_asked_for(MENU_QUIT), None);
    }

    #[test]
    fn the_line_of_the_cards_says_what_a_click_does() {
        let line = |detail_while_shared, treated_as_shared| {
            card_line(CardTextChoices {
                detail_while_shared,
                treated_as_shared,
            })
        };
        assert_eq!(line(CardDetail::Who, false), Some(CardLine::Hide));
        assert_eq!(line(CardDetail::Nothing, true), Some(CardLine::Show));
        assert_eq!(line(CardDetail::Everything, true), None);
        assert_eq!(hiding_asked_for(MENU_HIDE_CARD_TEXT), Some(true));
        assert_eq!(hiding_asked_for(MENU_SHOW_CARD_TEXT), Some(false));
    }

    #[test]
    fn the_menu_says_whether_it_listens_and_why_not() {
        let on = ListeningStatus {
            muted: false,
            always_listening_on: true,
            push_to_talk_keys: Vec::new(),
            unregistered_keys: Vec::new(),
            system_keys: Default::default(),
            lock_state_known: true,
            locked: false,
            paused_by: None,
            recorders_known: true,
            key_choice: crate::listening::KeyChoice::InApp,
            talk_key_on: false,
            call_on: false,
            microphone_open: false,
            microphone_missing: false,
            speaker_missing: false,
        };
        let label = |status: &ListeningStatus| listening_label(status, Home::Connected);
        assert_eq!(label(&on), "Listening");
        let zoom = ListeningStatus {
            paused_by: Some("Zoom".to_owned()),
            ..on.clone()
        };
        assert_eq!(label(&zoom), "Listening is paused by Zoom");
        // A held key or a call is heard all the same.
        let talking = ListeningStatus {
            call_on: true,
            ..zoom
        };
        assert_eq!(label(&talking), "Listening");
        // Unless there is nobody to hear it.
        for (home, line) in [
            (
                Home::NobodySignedIn,
                "Listening is off: nobody is signed in",
            ),
            (Home::OutOfReach, "Listening is off: cannot reach home"),
        ] {
            assert_eq!(listening_label(&talking, home), line);
        }
        let locked = ListeningStatus {
            locked: true,
            ..on.clone()
        };
        assert_eq!(label(&locked), "Listening is off: the computer is locked");
        let unplugged = ListeningStatus {
            microphone_missing: true,
            talk_key_on: true,
            ..on.clone()
        };
        assert_eq!(
            label(&unplugged),
            "Listening is off: the microphone is not available"
        );
        let unknown = ListeningStatus {
            lock_state_known: false,
            ..on.clone()
        };
        assert_eq!(
            label(&unknown),
            "Listening is off: cannot see if the computer is locked"
        );
        let off = ListeningStatus {
            always_listening_on: false,
            ..on
        };
        assert_eq!(label(&off), "Listening is off");
        // It listens on after an answer.
        let listens_on = ListeningStatus {
            microphone_open: true,
            ..off
        };
        assert_eq!(label(&listens_on), "Listening");
    }

    #[test]
    fn a_line_names_its_key_when_it_has_one() {
        let line = |key: Option<&str>| with_key("Open the launcher", key.map(str::to_owned));
        assert_eq!(line(Some("Ctrl Space")), "Open the launcher (Ctrl Space)");
        assert_eq!(line(None), "Open the launcher");
    }
}
