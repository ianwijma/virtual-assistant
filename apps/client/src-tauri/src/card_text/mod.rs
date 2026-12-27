//! How much of its text a notification card shows. While the screen is shared
//! or recorded a card shows what the person chose for that; otherwise all of it.
//!
//! Whether the screen is shared comes from the desktop (`linux::shared_screen`)
//! where it can be noticed, and from a switch in the settings and the tray menu
//! where it cannot. A computer that can notice it always, but cannot say it at
//! the moment, counts as shared.

mod store;

use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::storage::DeviceStore;

/// Every page hears it when something of [`CardTextStatus`] changed.
const STATUS_EVENT: &str = "heem-card-text:status";

/// How much a card shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardDetail {
    Everything,
    /// Who it is from and which application, without the text.
    #[default]
    Who,
    /// Only that there is a new notification.
    NewNotification,
    /// No card: they wait until the sharing stops.
    Nothing,
}

impl CardDetail {
    #[cfg(test)]
    pub const ALL: [Self; 4] = [
        Self::Everything,
        Self::Who,
        Self::NewNotification,
        Self::Nothing,
    ];

    /// The name it is kept under.
    fn name(self) -> &'static str {
        match self {
            Self::Everything => "everything",
            Self::Who => "who",
            Self::NewNotification => "new_notification",
            Self::Nothing => "nothing",
        }
    }

    fn named(name: &str) -> Option<Self> {
        match name {
            "everything" => Some(Self::Everything),
            "who" => Some(Self::Who),
            "new_notification" => Some(Self::NewNotification),
            "nothing" => Some(Self::Nothing),
            _ => None,
        }
    }
}

/// How well this computer notices by itself that its screen is shared.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Noticing {
    /// Every way to share or record the screen.
    Always,
    /// What goes through the desktop's portal, as most sharing on Wayland does.
    Mostly,
    /// The same on X11, where hardly anything goes through it.
    Rarely,
    #[default]
    Never,
}

/// What the person chose on this computer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardTextChoices {
    pub detail_while_shared: CardDetail,
    /// The switch: act as if the screen is shared.
    pub treated_as_shared: bool,
}

/// All that decides how much a card shows.
#[derive(Clone, Copy, Debug, Default)]
struct Known {
    choices: CardTextChoices,
    noticing: Noticing,
    /// Whether the screen is shared, as the desktop says. None while it
    /// cannot say.
    shared: Option<bool>,
}

impl Known {
    fn detail_now(&self) -> CardDetail {
        let shared = self.shared.unwrap_or(self.noticing == Noticing::Always);
        if shared || self.choices.treated_as_shared {
            self.choices.detail_while_shared
        } else {
            CardDetail::Everything
        }
    }
}

/// The app's state. In memory; the choices are also in the device store.
#[derive(Default)]
pub struct CardText(Mutex<Known>);

impl CardText {
    fn lock(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// What the settings show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardTextStatus {
    detail_while_shared: CardDetail,
    treated_as_shared: bool,
    noticing: Noticing,
}

/// Read the choices and follow whether the screen is shared, for as long as the
/// app runs. Before the window of the cards is made. Not on a household
/// computer.
pub fn start(app: &AppHandle) {
    let choices = app
        .try_state::<Arc<DeviceStore>>()
        .and_then(|store| {
            store::read_choices(&store)
                .inspect_err(|error| eprintln!("heem: could not read the cards' choices: {error}"))
                .ok()
        })
        .unwrap_or_default();
    #[cfg(target_os = "linux")]
    let noticing = crate::linux::shared_screen::noticing();
    #[cfg(not(target_os = "linux"))]
    let noticing = Noticing::Never;
    change(app, |known| {
        known.choices = choices;
        known.noticing = noticing;
    });
    #[cfg(target_os = "linux")]
    if noticing != Noticing::Never {
        let app = app.clone();
        crate::linux::shared_screen::watch(move |shared| {
            change(&app, |known| known.shared = shared);
        });
    }
}

/// Change what is known, and tell the cards, the settings and the tray.
fn change(app: &AppHandle, change: impl FnOnce(&mut Known)) {
    let Some(state) = app.try_state::<CardText>() else {
        return;
    };
    // The cards are told under the lock, so they hear the changes in order.
    let mut known = state.lock();
    change(&mut known);
    crate::card_window::set_detail(app, known.detail_now());
    let status = status_of(&known);
    drop(known);
    if let Err(error) = app.emit(STATUS_EVENT, status) {
        eprintln!("heem: could not tell the settings of the cards: {error}");
    }
    #[cfg(target_os = "linux")]
    crate::linux::tray::refresh_soon(app);
}

fn status_of(known: &Known) -> CardTextStatus {
    CardTextStatus {
        detail_while_shared: known.choices.detail_while_shared,
        treated_as_shared: known.choices.treated_as_shared,
        noticing: known.noticing,
    }
}

/// What the person chose now.
pub fn choices(app: &AppHandle) -> CardTextChoices {
    app.try_state::<CardText>()
        .map(|state| state.lock().choices)
        .unwrap_or_default()
}

/// Keep a change of the choices. It holds at once, also when it could not be
/// kept for the next start.
fn choose(app: &AppHandle, choose: impl FnOnce(&mut CardTextChoices)) -> Result<(), String> {
    change(app, |known| choose(&mut known.choices));
    #[cfg(target_os = "linux")]
    crate::card_window::by_gnome::choices_changed(app);
    let store = app
        .try_state::<Arc<DeviceStore>>()
        .ok_or("this app keeps no settings")?;
    store::write_choices(&store, &choices(app), chrono::Utc::now().timestamp_millis())
        .map_err(|error| error.to_string())
}

/// Turn the switch on or off, from the settings or the tray.
pub fn treat_as_shared(app: &AppHandle, on: bool) -> Result<(), String> {
    choose(app, |choices| choices.treated_as_shared = on)
}

#[tauri::command]
pub fn card_text_status(app: AppHandle) -> CardTextStatus {
    app.try_state::<CardText>()
        .map(|state| status_of(&state.lock()))
        .unwrap_or_else(|| status_of(&Known::default()))
}

#[tauri::command]
pub fn card_text_choose_detail(app: AppHandle, detail: CardDetail) -> Result<(), String> {
    choose(&app, |choices| choices.detail_while_shared = detail)
}

#[tauri::command]
pub fn card_text_treat_as_shared(app: AppHandle, on: bool) -> Result<(), String> {
    treat_as_shared(&app, on)
}

/// Whether the cards show at the top right only after the person signed out of
/// the computer and in again (GNOME on Wayland).
#[tauri::command]
pub async fn cards_need_new_sign_in() -> bool {
    #[cfg(target_os = "linux")]
    {
        tauri::async_runtime::spawn_blocking(crate::linux::gnome_extension::sign_in_needed)
            .await
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_hides_when_shared_when_unsure_and_with_the_switch() {
        let detail = |noticing, shared, treated_as_shared| {
            Known {
                choices: CardTextChoices {
                    treated_as_shared,
                    ..CardTextChoices::default()
                },
                noticing,
                shared,
            }
            .detail_now()
        };
        use CardDetail::{Everything, Who};
        assert_eq!(detail(Noticing::Always, Some(false), false), Everything);
        assert_eq!(detail(Noticing::Always, Some(true), false), Who);
        // It always knows, but not now: to be sure it hides.
        assert_eq!(detail(Noticing::Always, None, false), Who);
        // It would never show again where it cannot know.
        assert_eq!(detail(Noticing::Mostly, None, false), Everything);
        assert_eq!(detail(Noticing::Rarely, Some(true), false), Who);
        assert_eq!(detail(Noticing::Never, None, false), Everything);
        assert_eq!(detail(Noticing::Never, None, true), Who);
        assert_eq!(detail(Noticing::Always, Some(false), true), Who);
    }
}
