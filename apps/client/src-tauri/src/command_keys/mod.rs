//! The global keys that run a command of the app from anywhere: open the
//! launcher, and mute the microphone. The person changes them in the settings
//! ("Shortcuts"); they are kept per device ([`store`]).
//!
//! How the keys are taken depends on the desktop, as for push-to-talk
//! (`listening::shortcut`): with the Tauri plugin on X11, Windows and macOS,
//! and through the GlobalShortcuts portal on Wayland
//! (`linux::command_shortcuts`). Any desktop can also bind the command line
//! flags [`OPEN_LAUNCHER_FLAG`] and [`TOGGLE_MUTE_FLAG`] in its own settings.
//!
//! A command key does nothing while a push-to-talk key is down
//! (`listening::talk_keys`). When the keys of push-to-talk go down one by one,
//! a command may come first: Ctrl, Space, then Shift. The press of the talk key
//! then takes the command back.
//!
//! On X11 the launcher key is let go while another application is full screen,
//! such as a game or a film ([`make_way`]).

mod store;

use std::collections::{BTreeSet, HashSet};
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{Shortcut, ShortcutState};

use crate::launcher::{
    bring_app_forward, bring_launcher_forward_with, launcher_hide, show_launcher,
};
use crate::listening::shortcut::{
    KEY_CHANGE_TURN, KeyGrabs, PushToTalkKeys, checked_key_combination, share_a_chord,
};
use crate::listening::{KeyChoice, ListeningControl};
use crate::storage::DeviceStore;
use store::KeyOfCommand;

/// The flag of the command that opens the launcher.
pub const OPEN_LAUNCHER_FLAG: &str = "--open-launcher";
/// The flag of the command that mutes or unmutes the microphone.
pub const TOGGLE_MUTE_FLAG: &str = "--toggle-mute";
/// The app's own argument, with the token the desktop gave to the program that
/// opens the launcher (see [`pass_activation_token_on`]).
const ACTIVATION_TOKEN_ARGUMENT: &str = "--activation-token=";

/// The event the pages hear when the keys or their registration change.
const STATUS_EVENT: &str = "heem-command-keys:status";

/// How many times taking the launcher key again is tried after an application was
/// full screen, and the wait between two tries.
#[cfg(target_os = "linux")]
const TAKE_BACK_ATTEMPTS: u32 = 5;
#[cfg(target_os = "linux")]
const TAKE_BACK_DELAY: std::time::Duration = std::time::Duration::from_secs(1);

/// A command that can have a global key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyCommand {
    OpenLauncher,
    ToggleMute,
}

impl KeyCommand {
    pub const ALL: [Self; 2] = [Self::OpenLauncher, Self::ToggleMute];

    /// The name it is kept under.
    pub fn name(self) -> &'static str {
        match self {
            Self::OpenLauncher => "open_launcher",
            Self::ToggleMute => "toggle_mute",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.name() == name)
    }

    /// The key it has until the person changes it (decision 1572).
    fn first_key(self) -> Option<&'static str> {
        match self {
            Self::OpenLauncher => Some("Control+Space"),
            Self::ToggleMute => None,
        }
    }

    /// What the desktop's own dialog shows next to the key.
    #[cfg(target_os = "linux")]
    pub fn description(self) -> &'static str {
        match self {
            Self::OpenLauncher => "Open the launcher",
            Self::ToggleMute => "Mute or unmute the microphone",
        }
    }
}

/// Whether the desktop took a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyRegistration {
    /// Asked for, and not answered yet. Also after the desktop ended it, until
    /// it is asked again. The key does not work.
    Waiting,
    Registered,
    Refused,
}

/// A command with its key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandShortcut {
    pub command_name: KeyCommand,
    /// Text of the global shortcut parser, such as `Control+Space`.
    pub key: Option<String>,
    pub registration: KeyRegistration,
    /// The key the system reports for it (Wayland), when it says one.
    pub system_key: Option<String>,
}

impl CommandShortcut {
    /// The key in words, such as `Ctrl Space`. None when no key works.
    pub fn key_words(&self) -> Option<String> {
        let key = self
            .key
            .as_ref()
            .filter(|_| self.registration == KeyRegistration::Registered)?;
        Some(match &self.system_key {
            Some(system_key) => system_key.replace('+', " "),
            None => key_words(key),
        })
    }
}

/// `Control+Shift+KeyM` as `Ctrl Shift M`, as the settings show it.
fn key_words(key: &str) -> String {
    let word = |part: &str| match part {
        "Control" => "Ctrl".to_owned(),
        _ => part
            .strip_prefix("Key")
            .or_else(|| part.strip_prefix("Digit"))
            .filter(|rest| rest.len() == 1)
            .unwrap_or(part)
            .to_owned(),
    };
    key.split('+').map(word).collect::<Vec<_>>().join(" ")
}

/// What the "Shortcuts" page shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandKeysStatus {
    pub shortcuts: Vec<CommandShortcut>,
    pub key_choice: KeyChoice,
    /// Whether there is a microphone control to mute. Without a speaker the app
    /// has no voice.
    pub can_mute: bool,
}

/// The command keys of the app, in its state.
pub struct CommandKeys {
    shortcuts: Mutex<Vec<CommandShortcut>>,
    /// The commands whose key is down and that ran.
    down: Mutex<HashSet<KeyCommand>>,
    /// The keys the plugin holds for the commands.
    grabs: KeyGrabs,
    #[cfg(target_os = "linux")]
    portal: Option<crate::linux::command_shortcuts::PortalCommands>,
    /// The launcher key is not held now, since another application is full
    /// screen ([`make_way`]). Changed only in turn ([`KEY_CHANGE_TURN`]).
    #[cfg(target_os = "linux")]
    launcher_key_makes_way: AtomicBool,
    /// The launcher key could not be taken again yet after an application was
    /// full screen. The next time one stops being it, it is tried once more.
    #[cfg(target_os = "linux")]
    launcher_key_is_missed: AtomicBool,
}

fn lock<T>(state: &Mutex<T>) -> MutexGuard<'_, T> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// The keys as they are kept. The first ones without a device store (the fake
/// core), or when it cannot be read.
fn kept_keys(app: &AppHandle) -> KeyOfCommand {
    let Some(store) = app.try_state::<Arc<DeviceStore>>() else {
        return store::first_keys();
    };
    store::read_keys(&store).unwrap_or_else(|error| {
        eprintln!("heem: could not read the command keys: {error}");
        store::first_keys()
    })
}

/// Whether the shortcut is the key of a command.
pub fn has_command(app: &AppHandle, shortcut: &Shortcut) -> bool {
    kept_keys(app)
        .into_values()
        .flatten()
        .any(|key| checked_key_combination(&key).is_ok_and(|key| key == *shortcut))
}

/// Why a mute key and a push-to-talk key cannot share a chord. With Ctrl+M to
/// mute and Ctrl+Shift+M to talk, one held chord could unmute and then talk.
pub(crate) const SHARED_CHORD: &str =
    "The mute key and a push-to-talk key are part of each other. Choose another key.";

/// The key that mutes, as it is kept.
pub(crate) fn mute_key(app: &AppHandle) -> Option<Shortcut> {
    let key = kept_keys(app).remove(&KeyCommand::ToggleMute)??;
    checked_key_combination(&key).ok()
}

/// Take the kept keys at start-up. Not on a household computer.
pub fn start(app: &AppHandle) {
    app.manage(CommandKeys {
        shortcuts: Mutex::new(shortcuts_of(kept_keys(app))),
        down: Mutex::default(),
        grabs: KeyGrabs::default(),
        #[cfg(target_os = "linux")]
        portal: crate::linux::command_shortcuts::PortalCommands::if_wayland(),
        #[cfg(target_os = "linux")]
        launcher_key_makes_way: AtomicBool::new(false),
        #[cfg(target_os = "linux")]
        launcher_key_is_missed: AtomicBool::new(false),
    });
    if let Some(control) = app.try_state::<ListeningControl>() {
        let app = app.clone();
        control
            .talk_keys()
            .set_press_watcher(Arc::new(move || take_back(&app)));
    }
    #[cfg(target_os = "linux")]
    if app.state::<CommandKeys>().portal.is_some() {
        let app = app.clone();
        // The portal may wait for the person.
        tauri::async_runtime::spawn(async move {
            let _turn = KEY_CHANGE_TURN.lock().await;
            app.state::<CommandKeys>().register(&app).await;
        });
        return;
    }
    register_with_plugin(app);
    #[cfg(target_os = "linux")]
    {
        let app = app.clone();
        crate::linux::full_screen::follow_full_screen_applications(move |full_screen| {
            make_way(&app, full_screen);
        });
    }
}

/// Let go of the launcher key while another application is full screen, so that
/// the application gets it, and take it again afterwards. The registration
/// stays as it is meanwhile. A key that was refused before is left alone.
/// Blocks: not for the main thread, which the plugin waits for.
#[cfg(target_os = "linux")]
fn make_way(app: &AppHandle, full_screen: bool) {
    let _turn = futures::executor::block_on(KEY_CHANGE_TURN.lock());
    let keys = app.state::<CommandKeys>();
    keys.launcher_key_makes_way
        .store(full_screen, Ordering::SeqCst);
    let Some(launcher) = keys.shortcut(KeyCommand::OpenLauncher) else {
        return;
    };
    let Some(key) = launcher.key else {
        return;
    };
    let Ok(shortcut) = checked_key_combination(&key) else {
        return;
    };
    if full_screen {
        keys.grabs.release(app, &shortcut);
        // No release comes any more when it is down.
        released(app, KeyCommand::OpenLauncher);
        return;
    }
    let was_registered = launcher.registration == KeyRegistration::Registered;
    let is_missed = keys.launcher_key_is_missed.load(Ordering::SeqCst);
    if (was_registered || is_missed) && !keys.grabs.holds(&shortcut) {
        keys.launcher_key_is_missed.store(true, Ordering::SeqCst);
        // Another program may hold the key for a moment, such as a game that closes.
        for attempt in 1..=TAKE_BACK_ATTEMPTS {
            // Full screen again during the wait: this is called once more after it.
            if crate::linux::full_screen::application_is_full_screen() {
                break;
            }
            take_with_plugin(app, &[(KeyCommand::OpenLauncher, key.clone())]);
            if keys.grabs.holds(&shortcut) {
                keys.launcher_key_is_missed.store(false, Ordering::SeqCst);
                break;
            }
            if attempt < TAKE_BACK_ATTEMPTS {
                std::thread::sleep(TAKE_BACK_DELAY);
            }
        }
    }
}

fn shortcuts_of(keys: KeyOfCommand) -> Vec<CommandShortcut> {
    keys.into_iter()
        .map(|(command_name, key)| CommandShortcut {
            command_name,
            key,
            registration: KeyRegistration::Waiting,
            system_key: None,
        })
        .collect()
}

impl CommandKeys {
    /// The command with its key as it is now.
    pub fn shortcut(&self, command: KeyCommand) -> Option<CommandShortcut> {
        lock(&self.shortcuts)
            .iter()
            .find(|shortcut| shortcut.command_name == command)
            .cloned()
    }

    async fn register(&self, app: &AppHandle) {
        #[cfg(target_os = "linux")]
        if let Some(portal) = &self.portal {
            portal.take(app, keys_to_take(app, self)).await;
            return;
        }
        register_with_plugin(app);
    }
}

/// The commands that have a key, with it. A mute without a microphone control
/// would do nothing, so it takes no key from other programs.
fn keys_to_take(app: &AppHandle, keys: &CommandKeys) -> Vec<(KeyCommand, String)> {
    let can_mute = app.try_state::<ListeningControl>().is_some();
    lock(&keys.shortcuts)
        .iter()
        .filter(|shortcut| can_mute || shortcut.command_name != KeyCommand::ToggleMute)
        .filter_map(|shortcut| Some((shortcut.command_name, shortcut.key.clone()?)))
        .collect()
}

/// Register the keys of all commands with the plugin.
fn register_with_plugin(app: &AppHandle) {
    take_with_plugin(app, &keys_to_take(app, &app.state::<CommandKeys>()));
}

/// Register these keys with the plugin. One that fails is logged and shows in
/// the status.
fn take_with_plugin(app: &AppHandle, keys: &[(KeyCommand, String)]) {
    let command_keys = app.state::<CommandKeys>();
    let mut taken = BTreeSet::new();
    for (command, key) in keys {
        // It is taken when the other application is no longer full screen, and
        // counts as registered until then.
        #[cfg(target_os = "linux")]
        if *command == KeyCommand::OpenLauncher
            && command_keys.launcher_key_makes_way.load(Ordering::SeqCst)
        {
            taken.insert(*command);
            continue;
        }
        let registered = checked_key_combination(key).and_then(|shortcut| {
            let command = *command;
            command_keys
                .grabs
                .take(app, shortcut, move |app, state| match state {
                    ShortcutState::Pressed => pressed(app, command, None),
                    ShortcutState::Released => released(app, command),
                })
        });
        match registered {
            Ok(()) => {
                taken.insert(*command);
            }
            Err(error) => {
                eprintln!(
                    "heem: could not register {key} for {}: {error}",
                    command.name()
                );
            }
        }
    }
    set_registration(app, keys, |command| {
        if taken.contains(&command) {
            (KeyRegistration::Registered, None)
        } else {
            (KeyRegistration::Refused, None)
        }
    });
}

/// What became of the keys asked for: `outcome` gives it for a command, with
/// the key the system reports for it, if it says one.
pub(crate) fn set_registration(
    app: &AppHandle,
    asked: &[(KeyCommand, String)],
    outcome: impl Fn(KeyCommand) -> (KeyRegistration, Option<String>),
) {
    {
        let keys = app.state::<CommandKeys>();
        let mut shortcuts = lock(&keys.shortcuts);
        for (command, key) in asked {
            let Some(shortcut) = shortcuts.iter_mut().find(|shortcut| {
                shortcut.command_name == *command && shortcut.key.as_ref() == Some(key)
            }) else {
                continue;
            };
            let (registration, system_key) = outcome(*command);
            shortcut.registration = registration;
            shortcut.system_key = system_key.filter(|text| !text.is_empty());
        }
    }
    tell(app);
}

/// Tell the pages and the tray menu of the keys as they are now.
fn tell(app: &AppHandle) {
    if let Err(error) = app.emit(STATUS_EVENT, status(app)) {
        eprintln!("heem: could not send the command keys: {error}");
    }
    #[cfg(target_os = "linux")]
    crate::linux::tray::refresh_soon(app);
}

fn status(app: &AppHandle) -> CommandKeysStatus {
    // A household computer has none.
    let keys = app.try_state::<CommandKeys>();
    #[cfg(target_os = "linux")]
    let key_choice = match &keys {
        Some(keys) if keys.portal.is_some() => KeyChoice::SystemDialog,
        _ => KeyChoice::InApp,
    };
    #[cfg(not(target_os = "linux"))]
    let key_choice = KeyChoice::InApp;
    CommandKeysStatus {
        shortcuts: keys
            .map(|keys| lock(&keys.shortcuts).clone())
            .unwrap_or_default(),
        key_choice,
        can_mute: app.try_state::<ListeningControl>().is_some(),
    }
}

/// The key of `command` was pressed.
pub(crate) fn pressed(app: &AppHandle, command: KeyCommand, activation_token: Option<&str>) {
    if let Some(control) = app.try_state::<ListeningControl>()
        && !control.talk_keys().allow_command(Instant::now())
    {
        eprintln!(
            "heem: {} ignored: a push-to-talk key is held",
            command.name()
        );
        return;
    }
    // The press may come just before the key is let go.
    #[cfg(target_os = "linux")]
    if command == KeyCommand::OpenLauncher
        && app
            .try_state::<CommandKeys>()
            .is_some_and(|keys| keys.portal.is_none())
        && crate::linux::full_screen::application_is_full_screen()
    {
        eprintln!(
            "heem: {} ignored: another application is full screen",
            command.name()
        );
        return;
    }
    if let Some(keys) = app.try_state::<CommandKeys>() {
        lock(&keys.down).insert(command);
    }
    eprintln!("heem: command key pressed: {}", command.name());
    match command {
        KeyCommand::OpenLauncher => bring_launcher_forward_with(app, activation_token),
        KeyCommand::ToggleMute => toggle_mute(app),
    }
}

/// The key of `command` is up.
pub(crate) fn released(app: &AppHandle, command: KeyCommand) {
    if let Some(keys) = app.try_state::<CommandKeys>() {
        lock(&keys.down).remove(&command);
    }
}

/// The way the keys are heard is over, such as an ended portal session: no
/// release comes for a key that is down.
pub(crate) fn forget_down(app: &AppHandle) {
    if let Some(keys) = app.try_state::<CommandKeys>() {
        lock(&keys.down).clear();
    }
}

/// A talk key went down while a command key was down: the command was only the
/// first part of it.
fn take_back(app: &AppHandle) {
    let Some(keys) = app.try_state::<CommandKeys>() else {
        return;
    };
    if closes_launcher(std::mem::take(&mut *lock(&keys.down))) {
        launcher_hide(app.clone());
    }
}

/// Whether taking back these commands closes the launcher. It is all that is
/// ever taken back: the mute changes only when a person asks for it.
fn closes_launcher(down: HashSet<KeyCommand>) -> bool {
    down.contains(&KeyCommand::OpenLauncher)
}

/// Mute the microphone, or unmute it. Nothing without a voice.
fn toggle_mute(app: &AppHandle) {
    if let Some(control) = app.try_state::<ListeningControl>() {
        control.toggle_mute();
    }
}

/// What the flags on a command line ask for.
#[derive(Debug, Default, PartialEq, Eq)]
struct FlagRequest {
    toggle_mute: bool,
    /// Open the launcher, with the desktop's activation token when it gave one.
    open_launcher: Option<Option<String>>,
    /// The person started the app itself, such as with its icon: no flag asks
    /// for one thing. With the desktop's activation token when it gave one.
    open_app: Option<Option<String>>,
}

/// Whether no flag asks for one thing. `flags`: without the program.
fn starts_the_app(flags: &[String]) -> bool {
    !flags
        .iter()
        .any(|flag| flag.starts_with("--") && !flag.starts_with(ACTIVATION_TOKEN_ARGUMENT))
}

impl FlagRequest {
    /// `arguments`: the whole command line, with the program first.
    fn of(arguments: &[String]) -> Self {
        let has = |flag: &str| arguments.iter().any(|argument| argument == flag);
        let token = arguments
            .iter()
            .find_map(|argument| argument.strip_prefix(ACTIVATION_TOKEN_ARGUMENT))
            .filter(|token| !token.is_empty())
            .map(str::to_owned);
        Self {
            toggle_mute: has(TOGGLE_MUTE_FLAG),
            open_launcher: has(OPEN_LAUNCHER_FLAG).then(|| token.clone()),
            open_app: starts_the_app(arguments.get(1..).unwrap_or_default()).then_some(token),
        }
    }
}

/// What the flags of this start, and of second starts that hand their command
/// line over, ask for. It is kept until the app can do it. In the app's state
/// before the plugin that hears of second starts.
pub struct EarlyRequests(Mutex<Requests>);

struct Requests {
    /// The mute was asked for an odd number of times: two are none.
    mute: bool,
    control: Option<ListeningControl>,
    open_launcher: Option<Option<String>>,
    /// A second start asked for the app while this one still starts, or this one
    /// opens the launcher.
    open_app: Option<Option<String>>,
    /// The activation token of this start.
    own_token: Option<String>,
    launcher_ready: bool,
}

impl EarlyRequests {
    /// `arguments`: the command line of this start.
    pub fn new(arguments: &[String]) -> Self {
        let request = FlagRequest::of(arguments);
        Self(Mutex::new(Requests {
            mute: request.toggle_mute,
            control: None,
            open_launcher: request.open_launcher,
            open_app: None,
            own_token: request.open_app.flatten(),
            launcher_ready: false,
        }))
    }

    /// This start opens the app, and it has no main window to do so.
    pub fn app_started(&self) {
        let mut requests = lock(&self.0);
        let token = requests.own_token.take();
        requests.open_app.get_or_insert(token);
    }

    /// A second start handed this command line over.
    pub fn hand_over(&self, app: &AppHandle, arguments: &[String]) {
        let request = FlagRequest::of(arguments);
        if request.toggle_mute {
            self.toggle_mute();
        }
        if let Some(token) = request.open_launcher {
            {
                let mut requests = lock(&self.0);
                if !requests.launcher_ready {
                    requests.open_launcher = Some(token);
                    return;
                }
            }
            bring_launcher_forward_with(app, token.as_deref());
        }
        if let Some(token) = request.open_app {
            {
                let mut requests = lock(&self.0);
                if !requests.launcher_ready {
                    requests.open_app = Some(token);
                    return;
                }
            }
            bring_app_forward(app, token.as_deref());
        }
    }

    /// The lock is held throughout, so none is lost between the count and the
    /// hand-over.
    fn toggle_mute(&self) {
        let mut requests = lock(&self.0);
        match &requests.control {
            Some(control) => control.toggle_mute(),
            None => requests.mute = !requests.mute,
        }
    }

    /// The control exists, and nothing has opened the microphone yet: apply the
    /// mute that was asked for, and send every later one on.
    pub fn attach_control(&self, control: ListeningControl) {
        let mut requests = lock(&self.0);
        if std::mem::take(&mut requests.mute) {
            control.toggle_mute();
        }
        requests.control = Some(control);
    }

    /// The windows exist, the launcher's too: open what was asked for.
    pub fn launcher_ready(&self, app: &AppHandle) {
        let (asked, open_app) = {
            let mut requests = lock(&self.0);
            requests.launcher_ready = true;
            (requests.open_launcher.take(), requests.open_app.take())
        };
        if let Some(token) = open_app {
            bring_app_forward(app, token.as_deref());
        }
        // Not a second press, which would hide it again.
        if let Some(token) = asked {
            show_launcher(app, token.as_deref());
        }
    }
}

/// Start the program again with the desktop's activation token as an argument,
/// when it may open the launcher and the desktop gave one. A second start hands
/// over only its arguments, and a Wayland desktop gives the launcher the
/// keyboard only with that token. Returns when there is nothing to pass on, or
/// when that failed.
#[cfg(target_os = "linux")]
pub fn pass_activation_token_on() {
    use std::os::unix::process::CommandExt;

    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let token = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
    let passed_on = arguments
        .iter()
        .any(|argument| argument.starts_with(ACTIVATION_TOKEN_ARGUMENT));
    let may_open_it =
        starts_the_app(&arguments) || arguments.iter().any(|a| a == OPEN_LAUNCHER_FLAG);
    if token.is_empty() || passed_on || !may_open_it {
        return;
    }
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let error = std::process::Command::new(program)
        .args(arguments)
        .arg(format!("{ACTIVATION_TOKEN_ARGUMENT}{token}"))
        .exec();
    eprintln!("heem: could not pass the activation token on: {error}");
}

/// The changed keys as they are kept, or why they cannot be. `kept` are all
/// keys as they are now, and `talk_keys` those of push-to-talk.
fn checked_changes(
    kept: &KeyOfCommand,
    wanted: KeyOfCommand,
    talk_keys: &[String],
) -> Result<KeyOfCommand, String> {
    let parsed = |key: &Option<String>| key.as_deref().map(checked_key_combination).transpose();
    let mut all = kept.clone();
    let mut changed = KeyOfCommand::new();
    for (command, key) in wanted {
        if kept.get(&command) != Some(&key) {
            all.insert(command, key.clone());
            changed.insert(command, key);
        }
    }
    for (command, key) in &changed {
        let Some(shortcut) = parsed(key)? else {
            continue;
        };
        for talk_key in talk_keys {
            let Ok(talk_key) = checked_key_combination(talk_key) else {
                continue;
            };
            if talk_key == shortcut {
                return Err("Push-to-talk has this key already.".to_owned());
            }
            if *command == KeyCommand::ToggleMute && share_a_chord(&talk_key, &shortcut) {
                return Err(SHARED_CHORD.to_owned());
            }
        }
        for (other, other_key) in &all {
            if other != command && parsed(other_key).ok().flatten() == Some(shortcut) {
                return Err("Two shortcuts have the same key.".to_owned());
            }
        }
    }
    Ok(changed)
}

/// The keys as they are now.
#[tauri::command]
pub fn command_keys(app: AppHandle) -> CommandKeysStatus {
    status(&app)
}

/// Change the keys of the commands named (null removes one). A key that does
/// not parse, or that Heem uses already, is an error and nothing changes. A key
/// the desktop does not register is kept and shows in the status. Calling it
/// with no command tries the registration again.
#[tauri::command]
pub async fn command_keys_set(
    app: AppHandle,
    keys: State<'_, CommandKeys>,
    changed_keys: KeyOfCommand,
) -> Result<(), String> {
    let turn = KEY_CHANGE_TURN.lock().await;
    let kept = kept_keys(&app);
    let talk_keys = app
        .try_state::<ListeningControl>()
        .map(|control| control.setting().push_to_talk_keys)
        .unwrap_or_default();
    let changed = checked_changes(&kept, changed_keys, &talk_keys)?;
    #[cfg(target_os = "linux")]
    if keys.portal.is_some() {
        // The portal has to be able to write each key too.
        for key in changed.values().flatten() {
            crate::listening::portal::xdg_trigger(key)?;
        }
    }
    if let Some(store) = app.try_state::<Arc<DeviceStore>>() {
        store::write_changed_keys(&store, &changed, chrono::Utc::now().timestamp_millis())
            .map_err(|error| error.to_string())?;
    }
    keys.grabs.release_all(&app);
    let mut now = kept;
    now.extend(changed);
    *lock(&keys.shortcuts) = shortcuts_of(now);
    lock(&keys.down).clear();
    tell(&app);
    keys.register(&app).await;
    drop(turn);
    retry_talk_keys(&app);
    Ok(())
}

/// A push-to-talk key that a command held may be free now. In the background:
/// the portal may wait for the person.
fn retry_talk_keys(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let (Some(control), Some(talk_keys)) = (
            app.try_state::<ListeningControl>(),
            app.try_state::<PushToTalkKeys>(),
        ) else {
            return;
        };
        if control.status().unregistered_keys.is_empty() {
            return;
        }
        if let Err(error) = talk_keys.try_again(&app, &control).await {
            eprintln!("heem: could not try the push-to-talk keys again: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Option<String> {
        Some(text.to_owned())
    }

    #[test]
    fn a_key_that_heem_uses_already_is_refused() {
        let kept = store::first_keys();
        let talk_keys = ["Control+Shift+Space".to_owned()];
        let change = |changes: &[(KeyCommand, Option<String>)]| {
            checked_changes(&kept, changes.iter().cloned().collect(), &talk_keys)
        };
        let (launcher, mute) = (KeyCommand::OpenLauncher, KeyCommand::ToggleMute);

        assert!(change(&[(mute, key("Control+Space"))]).is_err(), "launcher");
        assert!(
            change(&[(mute, key("Shift+Control+Space"))]).is_err(),
            "push-to-talk, in another order"
        );
        assert!(change(&[(mute, key("KeyM"))]).is_err(), "no modifier");
        assert!(change(&[(mute, key("Control+Banana"))]).is_err());

        // Part of the talk key: a held chord could unmute and then talk. The
        // launcher may share one, since the talk key closes it again.
        let free = [(launcher, None), (mute, key("Control+Space"))];
        assert_eq!(change(&free), Err(SHARED_CHORD.to_owned()));
        assert!(change(&[(launcher, key("Shift+Space"))]).is_ok());

        // The launcher gives its key up in the same change.
        let talk_keys = ["F9".to_owned()];
        let change = |changes: &[(KeyCommand, Option<String>)]| {
            checked_changes(&kept, changes.iter().cloned().collect(), &talk_keys)
        };
        let swapped = [(launcher, key("Alt+Space")), (mute, key("Control+Space"))];
        assert_eq!(change(&swapped).unwrap().len(), 2);
        // What stays the same is no change.
        assert!(
            change(&[(launcher, key("Control+Space"))])
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            change(&[(launcher, None)]).unwrap(),
            [(launcher, None)].into()
        );
    }

    #[test]
    fn a_key_is_named_only_when_it_works() {
        let mut shortcut = CommandShortcut {
            command_name: KeyCommand::ToggleMute,
            key: key("Control+Shift+KeyM"),
            registration: KeyRegistration::Registered,
            system_key: None,
        };
        assert_eq!(shortcut.key_words(), key("Ctrl Shift M"));
        shortcut.system_key = key("Super+M");
        assert_eq!(shortcut.key_words(), key("Super M"));
        for registration in [KeyRegistration::Waiting, KeyRegistration::Refused] {
            shortcut.registration = registration;
            assert_eq!(shortcut.key_words(), None);
        }
    }

    #[test]
    fn a_talk_key_takes_back_the_launcher_and_never_a_mute() {
        assert!(!closes_launcher([KeyCommand::ToggleMute].into()));
        assert!(closes_launcher(KeyCommand::ALL.into()));
    }

    #[test]
    fn flags_are_read_from_a_command_line() {
        let request = |arguments: &[&str]| {
            let arguments: Vec<_> = arguments.iter().map(|text| (*text).to_owned()).collect();
            FlagRequest::of(&arguments)
        };
        let open_app = FlagRequest {
            open_app: Some(None),
            ..FlagRequest::default()
        };
        assert_eq!(request(&["heem-client"]), open_app);
        let with_token = request(&["heem-client", "--activation-token=t-1"]);
        assert_eq!(with_token.open_app, Some(key("t-1")));
        let open = request(&["heem-client", "--open-launcher", "--activation-token=t-1"]);
        assert_eq!(open.open_launcher, Some(key("t-1")));
        assert!(!open.toggle_mute && open.open_app.is_none());
        let both = request(&["heem-client", "--toggle-mute", "--open-launcher"]);
        assert_eq!(both.open_launcher, Some(None));
        assert!(both.toggle_mute && both.open_app.is_none());
        // A start at login, and the talk key of the desktop, open no window.
        for flag in ["--in-tray", "--toggle-microphone"] {
            assert_eq!(request(&["heem-client", flag]), FlagRequest::default());
        }
    }
}
