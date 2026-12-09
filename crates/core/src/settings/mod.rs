//! Settings: the scopes a value is kept at, the key of its record, and which value wins.
//!
//! Pure logic: no input or output. The server stores the values and carries
//! each change as a `setting.changed` event.

use heem_protocol::ids::{DeviceId, PersonId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The kind of event that carries a changed setting.
pub const SETTING_CHANGED: &str = "setting.changed";

/// Guests are refused where the household or the device does not allow them.
pub const GUESTS_ALLOWED: &str = "guests_allowed";

/// The main action of a notification: a device's value wins over the person's.
pub const NOTIFICATION_MAIN_ACTION: &str = "notification_main_action";

/// Comfort setting of a household device: the volume.
pub const VOLUME: &str = "volume";

/// Comfort setting of a household device: the brightness.
pub const BRIGHTNESS: &str = "brightness";

/// Comfort setting of a household device: the size of the chat's text.
pub const CHAT_TEXT_SIZE: &str = "chat_text_size";

/// Comfort setting of a household device: how dark the screen gets at night.
pub const NIGHT_SCREEN: &str = "night_screen";

/// The comfort settings of a household device. Open to anyone at the device itself.
pub const COMFORT_KEYS: [&str; 4] = [VOLUME, BRIGHTNESS, CHAT_TEXT_SIZE, NIGHT_SCREEN];

/// The lists on a household device's glance bars. Open to any recognised household member.
pub const GLANCE_BAR_LISTS: &str = "glance_bar_lists";

/// Speech, household: the speech provider. A JSON string.
pub const SPEECH_PROVIDER: &str = "speech_provider";

/// Speech, household: the default language. A JSON string, for example `en`.
pub const SPEECH_LANGUAGE: &str = "speech_language";

/// Speech, household: the default voice. A JSON string.
pub const SPEECH_VOICE: &str = "speech_voice";

/// Speech, household and device: how easily the wake word triggers. A JSON number from 0 to 1.
/// A device's value wins over the household's.
pub const WAKE_SENSITIVITY: &str = "wake_sensitivity";

/// Speech, household: the interruption numbers. A JSON object
/// `{pause_after_ms, reset_after_ms, resume_after_ms}`, 2000, 500 and 4000 by default.
pub const INTERRUPTION_TIMING: &str = "interruption_timing";

/// The speech settings, with the scopes each is kept at.
pub const SPEECH_KEYS: [(&str, &[SettingScope]); 5] = [
    (SPEECH_PROVIDER, &[SettingScope::Household]),
    (SPEECH_LANGUAGE, &[SettingScope::Household]),
    (SPEECH_VOICE, &[SettingScope::Household]),
    (
        WAKE_SENSITIVITY,
        &[SettingScope::Household, SettingScope::Device],
    ),
    (INTERRUPTION_TIMING, &[SettingScope::Household]),
];

/// The default interruption numbers, as the JSON value of [`INTERRUPTION_TIMING`].
pub fn default_interruption_timing() -> Value {
    serde_json::json!({
        "pause_after_ms": 2000,
        "reset_after_ms": 500,
        "resume_after_ms": 4000,
    })
}

/// The three scopes a setting can be kept at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingScope {
    /// A value for every device of the household.
    Household,
    /// A value that follows one person.
    Person,
    /// A value for one device.
    Device,
}

/// Whose value it is: the scope and, below the household, who.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingOwner {
    /// The household.
    Household,
    /// One person.
    Person(PersonId),
    /// One device.
    Device(DeviceId),
}

impl SettingOwner {
    /// The scope of this owner.
    pub fn scope(&self) -> SettingScope {
        match self {
            SettingOwner::Household => SettingScope::Household,
            SettingOwner::Person(_) => SettingScope::Person,
            SettingOwner::Device(_) => SettingScope::Device,
        }
    }
}

/// The key of the event-log record of one setting value.
pub fn record_key(owner: &SettingOwner, setting_key: &str) -> String {
    match owner {
        SettingOwner::Household => format!("setting/household/{setting_key}"),
        SettingOwner::Person(person) => format!("setting/person/{}/{setting_key}", person.0),
        SettingOwner::Device(device) => format!("setting/device/{}/{setting_key}", device.0),
    }
}

/// The data of a `setting.changed` event. An undo writes the same.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SettingChanged {
    /// Whose value changed.
    pub owner: SettingOwner,
    /// Which setting.
    pub setting_key: String,
    /// The new value.
    pub value: Value,
}

/// The value that applies, from what is kept at each scope.
///
/// The most specific wins: person, then device, then household. Two keys
/// differ, see [`GUESTS_ALLOWED`] and [`NOTIFICATION_MAIN_ACTION`].
pub fn resolve(
    setting_key: &str,
    household: Option<&Value>,
    device: Option<&Value>,
    person: Option<&Value>,
) -> Option<Value> {
    match setting_key {
        GUESTS_ALLOWED => {
            let set = [household, device];
            if set.iter().flatten().any(|v| **v == Value::Bool(false)) {
                Some(Value::Bool(false))
            } else if set.iter().flatten().next().is_some() {
                Some(Value::Bool(true))
            } else {
                None
            }
        }
        NOTIFICATION_MAIN_ACTION => device.or(person).or(household).cloned(),
        _ => person.or(device).or(household).cloned(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_most_specific_value_wins() {
        let (h, d, p) = (json!("h"), json!("d"), json!("p"));
        assert_eq!(resolve("accent", Some(&h), Some(&d), Some(&p)), Some(p));
        assert_eq!(resolve("accent", Some(&h), Some(&d), None), Some(d));
        assert_eq!(resolve("accent", Some(&h), None, None), Some(h));
        assert_eq!(resolve("accent", None, None, None), None);
    }

    #[test]
    fn guests_are_refused_where_household_or_device_says_no() {
        let (yes, no) = (json!(true), json!(false));
        assert_eq!(
            resolve(GUESTS_ALLOWED, Some(&no), Some(&yes), None),
            Some(no.clone())
        );
        assert_eq!(
            resolve(GUESTS_ALLOWED, Some(&yes), Some(&no), None),
            Some(no)
        );
        assert_eq!(
            resolve(GUESTS_ALLOWED, Some(&yes), None, None),
            Some(yes.clone())
        );
        assert_eq!(resolve(GUESTS_ALLOWED, None, None, None), None);
    }

    #[test]
    fn a_device_value_wins_over_the_person_for_the_main_action() {
        let (open, ack) = (json!("open"), json!("acknowledge"));
        assert_eq!(
            resolve(NOTIFICATION_MAIN_ACTION, None, Some(&ack), Some(&open)),
            Some(ack)
        );
        assert_eq!(
            resolve(NOTIFICATION_MAIN_ACTION, None, None, Some(&open)),
            Some(open)
        );
    }
}
