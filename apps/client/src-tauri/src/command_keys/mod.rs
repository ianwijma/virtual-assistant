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

mod store;

use std::collections::{BTreeSet, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use crate::launcher::{bring_launcher_forward_with, launcher_hide};
use crate::listening::shortcut::{PushToTalkKeys, checked_key_combination};
use crate::listening::{KeyChoice, ListeningControl};
use crate::storage::DeviceStore;
use store::KeyOfCommand;

/// The flag of the command that opens the launcher.
pub const OPEN_LAUNCHER_FLAG: &str = "--open-launcher";
/// The flag of the command that mutes or unmutes the microphone.
pub const TOGGLE_MUTE_FLAG: &str = "--toggle-mute";

/// The event the pages hear when the keys or their registration change.
const STATUS_EVENT: &str = "heem-command-keys:status";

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

/// A command with its key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandShortcut {
    pub command_name: KeyCommand,
    /// Text of the global shortcut parser, such as `Control+Space`.
    pub key: Option<String>,
    /// Whether the desktop took the key. True as long as nothing else is known.
    pub registered: bool,
    /// The key the system reports for it (Wayland), when it says one.
    pub system_key: Option<String>,
}

impl CommandShortcut {
    /// The key in words, such as `Ctrl Space`. None when no key works.
    pub fn key_words(&self) -> Option<String> {
        let key = self.key.as_ref().filter(|_| self.registered)?;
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
    /// One change runs from its check to its registration before the next.
    turn: futures::lock::Mutex<()>,
    #[cfg(target_os = "linux")]
    portal: Option<crate::linux::command_shortcuts::PortalCommands>,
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

/// Take the kept keys at start-up. Not on a household computer.
pub fn start(app: &AppHandle) {
    app.manage(CommandKeys {
        shortcuts: Mutex::new(shortcuts_of(kept_keys(app))),
        down: Mutex::default(),
        turn: futures::lock::Mutex::default(),
        #[cfg(target_os = "linux")]
        portal: crate::linux::command_shortcuts::PortalCommands::if_wayland(),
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
            let keys = app.state::<CommandKeys>();
            let _turn = keys.turn.lock().await;
            keys.register(&app).await;
        });
        return;
    }
    register_with_plugin(app);
}

fn shortcuts_of(keys: KeyOfCommand) -> Vec<CommandShortcut> {
    keys.into_iter()
        .map(|(command_name, key)| CommandShortcut {
            command_name,
            key,
            registered: true,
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

/// Register the keys with the plugin. One that fails is logged and shows in
/// the status.
fn register_with_plugin(app: &AppHandle) {
    let keys = keys_to_take(app, &app.state::<CommandKeys>());
    let mut taken = BTreeSet::new();
    for (command, key) in &keys {
        let registered = checked_key_combination(key).and_then(|shortcut| {
            let command = *command;
            app.global_shortcut()
                .on_shortcut(shortcut, move |app, _shortcut, event| match event.state {
                    ShortcutState::Pressed => pressed(app, command, None),
                    ShortcutState::Released => released(app, command),
                })
                .map_err(|error| error.to_string())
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
    set_registration(app, &keys, |command| {
        taken.contains(&command).then_some(None)
    });
}

/// What became of the keys asked for: `outcome` gives the key the system
/// reports for a command it registered, if it says one, and None for a command
/// it did not register.
pub(crate) fn set_registration(
    app: &AppHandle,
    asked: &[(KeyCommand, String)],
    outcome: impl Fn(KeyCommand) -> Option<Option<String>>,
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
            let outcome = outcome(*command);
            shortcut.registered = outcome.is_some();
            shortcut.system_key = outcome.flatten().filter(|text| !text.is_empty());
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

/// A talk key went down while a command key was down: the command was only the
/// first part of it.
fn take_back(app: &AppHandle) {
    let Some(keys) = app.try_state::<CommandKeys>() else {
        return;
    };
    let commands = std::mem::take(&mut *lock(&keys.down));
    for command in commands {
        match command {
            KeyCommand::OpenLauncher => launcher_hide(app.clone()),
            KeyCommand::ToggleMute => toggle_mute(app),
        }
    }
}

/// Mute the microphone, or unmute it. Nothing without a voice.
pub fn toggle_mute(app: &AppHandle) {
    if let Some(control) = app.try_state::<ListeningControl>() {
        control.toggle_mute();
    }
}

/// The flags on the command line of a start of the app, this one or a second
/// one that hands its line over.
pub fn run_flags(app: &AppHandle, arguments: &[String]) {
    let has = |flag: &str| arguments.iter().any(|argument| argument == flag);
    if has(TOGGLE_MUTE_FLAG) {
        toggle_mute(app);
    }
    if has(OPEN_LAUNCHER_FLAG) {
        bring_launcher_forward_with(app, None);
    }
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
        if talk_keys
            .iter()
            .any(|key| checked_key_combination(key).is_ok_and(|key| key == shortcut))
        {
            return Err("Push-to-talk has this key already.".to_owned());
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
    let turn = keys.turn.lock().await;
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
    unregister_from_plugin(&app, &keys);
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

/// Let go of the keys the plugin holds for the commands.
fn unregister_from_plugin(app: &AppHandle, keys: &CommandKeys) {
    #[cfg(target_os = "linux")]
    if keys.portal.is_some() {
        return;
    }
    for shortcut in lock(&keys.shortcuts)
        .iter()
        .filter(|shortcut| shortcut.registered)
    {
        if let Some(Ok(key)) = shortcut.key.as_deref().map(checked_key_combination) {
            // A key that is already gone is no error.
            let _ = app.global_shortcut().unregister(key);
        }
    }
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
        let status = control.status();
        if status.unregistered_keys.is_empty() {
            return;
        }
        if let Err(error) = talk_keys
            .set(&app, &control, status.push_to_talk_keys)
            .await
        {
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

        // The launcher gives its key up in the same change.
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
            registered: true,
            system_key: None,
        };
        assert_eq!(shortcut.key_words(), key("Ctrl Shift M"));
        shortcut.system_key = key("Super+M");
        assert_eq!(shortcut.key_words(), key("Super M"));
        shortcut.registered = false;
        assert_eq!(shortcut.key_words(), None);
    }
}
