//! When a phone or tablet has its microphone open for the wake word
//! (decisions 2351 and 2352).
//!
//! Kotlin knows whether the app is on the screen and whether the device is
//! locked, and asks here whether it may listen then. The person's switches and
//! what the server said about their voice are in the device store.

use heem_core::ports::PortError;

use crate::storage::DeviceStore;
use crate::storage::phone_settings::PhoneListeningSetting;

/// Where the phone is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhoneSurroundings {
    /// The app is on the screen.
    pub app_open: bool,
    /// The device is locked, or its screen is off.
    pub locked: bool,
}

/// What decides whether the phone listens, as the store keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListeningRule {
    pub setting: PhoneListeningSetting,
    /// Whether the owner's voice is recorded.
    pub voice_recorded: bool,
    /// A household device has no switches: it always listens.
    pub household: bool,
}

impl ListeningRule {
    pub fn of(store: &DeviceStore) -> Result<Self, PortError> {
        Ok(Self {
            setting: store.phone_listening()?,
            voice_recorded: store.own_voice_recorded()?,
            household: crate::signed_in_as_household(store),
        })
    }

    /// Whether it hears the wake word there. The lock goes first: on a locked
    /// device it does not matter whether the app is open.
    pub fn hears_wake_word(&self, surroundings: PhoneSurroundings) -> bool {
        if self.household {
            return true;
        }
        if surroundings.locked {
            self.setting.while_locked && self.voice_recorded
        } else if surroundings.app_open {
            self.setting.while_app_open
        } else {
            self.setting.while_app_closed && self.voice_recorded
        }
    }

    /// Whether it may have to listen without the app on the screen. Android
    /// gives a microphone back to a service in the background only when the
    /// service never let go of the right to it.
    pub fn listens_in_background(&self) -> bool {
        self.household
            || (self.voice_recorded && (self.setting.while_app_closed || self.setting.while_locked))
    }
}

/// Keep what the person chose. Closed and locked need the owner's voice.
pub fn choose(
    store: &DeviceStore,
    setting: &PhoneListeningSetting,
) -> Result<(), ChooseListeningError> {
    let before = store
        .phone_listening()
        .map_err(ChooseListeningError::Store)?;
    let switched_on = (setting.while_app_closed && !before.while_app_closed)
        || (setting.while_locked && !before.while_locked);
    if switched_on
        && !store
            .own_voice_recorded()
            .map_err(ChooseListeningError::Store)?
    {
        return Err(ChooseListeningError::NoVoice);
    }
    store
        .keep_phone_listening(setting, crate::timers::now())
        .map_err(ChooseListeningError::Store)
}

#[derive(Debug)]
pub enum ChooseListeningError {
    /// The owner's voice is not recorded.
    NoVoice,
    Store(PortError),
}

impl std::fmt::Display for ChooseListeningError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoVoice => write!(f, "Record your voice first."),
            Self::Store(error) => write!(f, "{error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::ids::Timestamp;

    use super::*;

    const OPEN: PhoneSurroundings = PhoneSurroundings {
        app_open: true,
        locked: false,
    };
    const CLOSED: PhoneSurroundings = PhoneSurroundings {
        app_open: false,
        locked: false,
    };
    const LOCKED: PhoneSurroundings = PhoneSurroundings {
        app_open: true,
        locked: true,
    };

    fn rule(open: bool, closed: bool, locked: bool, voice_recorded: bool) -> ListeningRule {
        ListeningRule {
            setting: PhoneListeningSetting {
                while_app_open: open,
                while_app_closed: closed,
                while_locked: locked,
            },
            voice_recorded,
            household: false,
        }
    }

    fn hears(rule: ListeningRule) -> [bool; 3] {
        [OPEN, CLOSED, LOCKED].map(|surroundings| rule.hears_wake_word(surroundings))
    }

    #[test]
    fn each_switch_counts_for_its_own_moment_and_background_needs_a_voice() {
        assert_eq!(hears(rule(true, false, false, true)), [true, false, false]);
        assert_eq!(hears(rule(false, true, false, true)), [false, true, false]);
        assert_eq!(hears(rule(false, false, true, true)), [false, false, true]);
        // The voice was removed later: the switches stay, and count as off.
        assert_eq!(hears(rule(true, true, true, false)), [true, false, false]);
        assert!(!rule(true, true, true, false).listens_in_background());
        assert!(rule(false, true, false, true).listens_in_background());
        let household = ListeningRule {
            household: true,
            ..rule(false, false, false, false)
        };
        assert_eq!(hears(household), [true, true, true]);
    }

    #[test]
    fn a_new_phone_listens_only_while_open_and_background_waits_for_the_voice() {
        let dir = tempfile::tempdir().unwrap();
        let store = DeviceStore::open(dir.path().join("device.sqlite")).unwrap();
        assert_eq!(
            hears(ListeningRule::of(&store).unwrap()),
            [true, false, false]
        );

        let all = PhoneListeningSetting {
            while_app_open: true,
            while_app_closed: true,
            while_locked: true,
        };
        assert!(matches!(
            choose(&store, &all),
            Err(ChooseListeningError::NoVoice)
        ));
        store.keep_own_voice_recorded(true, Timestamp(1)).unwrap();
        choose(&store, &all).unwrap();
        assert_eq!(hears(ListeningRule::of(&store).unwrap()), [true; 3]);
        // Without the voice a switch can still go off.
        store.keep_own_voice_recorded(false, Timestamp(2)).unwrap();
        let locked_off = PhoneListeningSetting {
            while_locked: false,
            ..all
        };
        choose(&store, &locked_off).unwrap();
        assert_eq!(store.phone_listening().unwrap(), locked_off);
    }
}
