//! Settings: the scopes a value is kept at, the key of its record, and which value wins.
//!
//! Pure logic: no input or output. The server stores the values and carries
//! each change as a `setting.changed` event.

use heem_protocol::ids::{DeviceId, PersonId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod catalogue;

pub use catalogue::{
    Cell, ColumnType, INTERFACE_LANGUAGES, SETTINGS, SettingCells, SettingColumn,
    SettingDefinition, SettingShape, definition, household_default,
};

/// The kind of event that carries a changed setting.
pub const SETTING_CHANGED: &str = "setting.changed";

/// Guests are refused where the household or the device does not allow them.
pub const GUESTS_ALLOWED: &str = "guests_allowed";

/// The accent: a device's own wins over the signed-in person's.
pub const ACCENT: &str = "accent";

/// The main action of a notification: a device's value wins over the person's.
pub const NOTIFICATION_MAIN_ACTION: &str = "notification_main_action";

/// How a conversation started by the wake word goes on after an answer. A device's value
/// wins over the household's.
pub const CONVERSATION_MODE: &str = "conversation_mode";

/// The value of [`CONVERSATION_MODE`] with which the device listens on. The other one,
/// `assistant_decides`, is the default.
pub const CONTINUOUS_CONVERSATION: &str = "continuous";

/// The long silence that ends a conversation, in whole seconds. A device's value wins over
/// the household's.
pub const CONVERSATION_SILENCE_SECONDS: &str = "conversation_silence_seconds";

/// When speech over the answer interrupts it: an object of three numbers in milliseconds. A
/// device's value wins over the household's, as a whole.
pub const INTERRUPTION_NUMBERS: &str = "interruption_numbers";

/// The silence that ends a person's turn, in milliseconds. A device's value wins over the
/// household's.
pub const TURN_END_SILENCE_MS: &str = "turn_end_silence_ms";

/// Whether the sound of a reported wrong voice match is kept with its report.
pub const KEEP_WRONG_MATCH_SNIPPETS: &str = "keep_wrong_match_snippets";

/// The household devices a person allows to show and say what their notifications hold.
/// Only the person themselves may change it.
pub const HOUSEHOLD_DEVICES_THAT_SAY_MORE: &str = "household_devices_that_say_more";

/// The household's rules for where notifications go. The server does the routing, so
/// only an admin's devices get them.
pub const NOTIFICATION_ROUTING_RULES: &str = "notification_routing_rules";

/// Whether a person's chat says which tools an answer used, and that a card was composed.
pub const CHAT_HISTORY_ADVANCED_MODE: &str = "chat_history_advanced_mode";

/// How often a person gets the digest email: `off`, `hourly` or `daily`. Not set is off.
pub const DIGEST_FREQUENCY: &str = "digest_frequency";

/// When a person's daily digest comes, as a minute of the day at home.
pub const DIGEST_DAILY_MINUTE: &str = "digest_daily_minute";

/// From which minute of the day at home nobody gets an hourly digest.
pub const DIGEST_NIGHT_STARTS_MINUTE: &str = "digest_night_starts_minute";

/// From which minute of the day at home the hourly digest comes again.
pub const DIGEST_NIGHT_ENDS_MINUTE: &str = "digest_night_ends_minute";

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

/// The assistant last picked on a device. Open to anyone at a household device itself.
pub const LAST_PICKED_ASSISTANT_ID: &str = "last_picked_assistant_id";

/// The assistant the push-to-talk key of a device talks to. Not set: the last picked one.
pub const PUSH_TO_TALK_ASSISTANT_ID: &str = "push_to_talk_assistant_id";

/// The lists on a household device's glance bars. Open to any recognised household member.
pub const GLANCE_BAR_LISTS: &str = "glance_bar_lists";

/// The household's feedback repository, as `owner/name`.
pub const FEEDBACK_REPOSITORY: &str = "feedback_repository";

/// The household's speech to text provider, kept as a name.
pub const SPEECH_TO_TEXT_PROVIDER: &str = "speech_to_text_provider";

/// The household's text to speech provider, kept as a name.
pub const TEXT_TO_SPEECH_PROVIDER: &str = "text_to_speech_provider";

/// The speech provider that runs on the server itself: Moonshine for speech
/// to text, Piper or Kokoro for text to speech.
pub const LOCAL_SPEECH_PROVIDER: &str = "local";

/// The speech to text provider that has requests written down by Parakeet, a
/// larger model on the server itself.
pub const PARAKEET_PROVIDER: &str = "parakeet";

/// The household's one address, a number address or a domain name. Only the
/// set-up writes it.
pub const HOUSEHOLD_ADDRESS: &str = "household_address";

/// The language of the interface, a BCP 47 tag. The household's is the start for
/// every device; a device's own wins on it.
pub const INTERFACE_LANGUAGE: &str = "interface_language";

/// The language tag of English, the interface's first language.
pub const ENGLISH: &str = "en";

/// The household's speech language, a BCP 47 tag.
pub const SPEECH_LANGUAGE: &str = "speech_language";

/// The household's speech voice, a voice id.
pub const SPEECH_VOICE: &str = "speech_voice";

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
/// The most specific wins: person, then device, then household. Three keys
/// differ: [`GUESTS_ALLOWED`] (a refusal at the household or the device
/// wins), [`ACCENT`] (device, person, household) and
/// [`NOTIFICATION_MAIN_ACTION`] (device, then person; it has no
/// household value, so that scope is never looked at).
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
        ACCENT => device.or(person).or(household).cloned(),
        NOTIFICATION_MAIN_ACTION => device.or(person).cloned(),
        _ => person.or(device).or(household).cloned(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_devices_accent_wins_then_the_persons_then_the_households() {
        let (h, d, p) = (json!("h"), json!("d"), json!("p"));
        assert_eq!(resolve(ACCENT, Some(&h), Some(&d), Some(&p)), Some(d));
        assert_eq!(resolve(ACCENT, Some(&h), None, Some(&p)), Some(p));
        assert_eq!(resolve(ACCENT, Some(&h), None, None), Some(h));
        assert_eq!(resolve(ACCENT, None, None, None), None);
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
