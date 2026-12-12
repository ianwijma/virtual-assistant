//! What a page asks of the device it runs on: the copy of the household's data
//! the device keeps (settings, timers, people and their photos).
//!
//! These messages go between the page and the core of the same device. They are
//! never sent to the server. The core answers them from the device's own store.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::admin::SettingOwner;
use crate::envelope::Message;
use crate::ids::{AssistantId, PersonId, Version};
use crate::timers::HouseholdTimer;

// ---------------------------------------------------------------------------
// Settings.
// ---------------------------------------------------------------------------

/// One setting the device holds: whose it is, its key, its value and its version.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingValue {
    /// Whose setting it is.
    pub owner: SettingOwner,
    /// The key of the setting.
    pub setting_key: String,
    /// The value, as JSON.
    #[ts(type = "unknown")]
    pub value: serde_json::Value,
    /// The version of the setting on this device.
    pub version: Version,
}

/// Page to core: read every setting the device holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceSettingsRead {}

impl Message for DeviceSettingsRead {
    const TYPE: &'static str = "device_copy.settings_read";
}

/// Core to page: the settings the device holds. Answers `device_copy.settings_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettings {
    /// The settings.
    pub settings: Vec<DeviceSettingValue>,
}

impl Message for DeviceSettings {
    const TYPE: &'static str = "device_copy.settings";
}

/// Page to core: save one setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingSave {
    /// Whose setting it is.
    pub owner: SettingOwner,
    /// The key of the setting.
    pub setting_key: String,
    /// The new value, as JSON.
    #[ts(type = "unknown")]
    pub value: serde_json::Value,
    /// The version the new value is based on. Absent when the page has no value yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub based_on_version: Option<Version>,
}

impl Message for DeviceSettingSave {
    const TYPE: &'static str = "device_copy.setting_save";
}

/// How a save of a setting ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum DeviceSettingSaveOutcome {
    /// The value was saved.
    Applied {
        /// The version of the setting now.
        version: Version,
    },
    /// The value was not saved: the setting is newer, or the change is not valid.
    Refused {
        /// The value the setting has now.
        #[ts(type = "unknown")]
        current_value: serde_json::Value,
        /// The version of the setting now.
        current_version: Version,
        /// Why it was refused, when it was not only stale.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        reason: Option<String>,
    },
    /// The person may not change this setting.
    Denied {
        /// Why not.
        reason: String,
    },
}

/// Core to page: how the save ended. Answers `device_copy.setting_save`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingSaved {
    /// Whose setting it was.
    pub owner: SettingOwner,
    /// The key of the setting.
    pub setting_key: String,
    /// How the save ended.
    pub outcome: DeviceSettingSaveOutcome,
}

impl Message for DeviceSettingSaved {
    const TYPE: &'static str = "device_copy.setting_saved";
}

// ---------------------------------------------------------------------------
// Timers, alarms and reminders.
// ---------------------------------------------------------------------------

/// Page to core: read the timers, alarms and reminders the device holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceTimersRead {}

impl Message for DeviceTimersRead {
    const TYPE: &'static str = "device_copy.timers_read";
}

/// Core to page: the timers, alarms and reminders the device holds. Answers
/// `device_copy.timers_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceTimers {
    /// The timers, alarms and reminders, with where each is in its life.
    pub timers: Vec<HouseholdTimer>,
}

impl Message for DeviceTimers {
    const TYPE: &'static str = "device_copy.timers";
}

/// Core to page: a sync changed the timers. Read them again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceTimersChanged {}

impl Message for DeviceTimersChanged {
    const TYPE: &'static str = "device_copy.timers_changed";
}

// ---------------------------------------------------------------------------
// People and their photos.
// ---------------------------------------------------------------------------

/// One person of the household, as the device holds them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicePerson {
    /// The id of the person.
    pub person_id: PersonId,
    /// The name of the person.
    pub name: String,
    /// The accent of the person: the value of their `accent` setting. Absent when
    /// they have not chosen one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "unknown")]
    pub accent: Option<serde_json::Value>,
    /// Whether the person has a photo.
    pub has_photo: bool,
}

/// Page to core: read the people of the household.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DevicePeopleRead {}

impl Message for DevicePeopleRead {
    const TYPE: &'static str = "device_copy.people_read";
}

/// Core to page: the people of the household. Answers `device_copy.people_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicePeople {
    /// The people.
    pub people: Vec<DevicePerson>,
}

impl Message for DevicePeople {
    const TYPE: &'static str = "device_copy.people";
}

/// Page to core: read the photo of one person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicePersonPhotoRead {
    /// The person.
    pub person_id: PersonId,
}

impl Message for DevicePersonPhotoRead {
    const TYPE: &'static str = "device_copy.person_photo_read";
}

/// Core to page: the photo of one person. Answers `device_copy.person_photo_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicePersonPhoto {
    /// The person.
    pub person_id: PersonId,
    /// The media type of the photo. Absent when the person has no photo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub content_type: Option<String>,
    /// The bytes of the photo, in base64. Absent when the person has no photo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub photo_base64: Option<String>,
}

impl Message for DevicePersonPhoto {
    const TYPE: &'static str = "device_copy.person_photo";
}

/// Page to core: read the figure package the device keeps for one assistant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceFigurePackageRead {
    /// The assistant.
    pub assistant_id: AssistantId,
}

impl Message for DeviceFigurePackageRead {
    const TYPE: &'static str = "device_copy.figure_package_read";
}

/// Core to page: the kept figure package of one assistant. Answers
/// `device_copy.figure_package_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceFigurePackage {
    /// The assistant.
    pub assistant_id: AssistantId,
    /// The hash of the package. Absent when no package is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub package_hash: Option<String>,
    /// The bytes of the package (a zip), in base64. Absent when no package is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub package_base64: Option<String>,
}

impl Message for DeviceFigurePackage {
    const TYPE: &'static str = "device_copy.figure_package";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MessageIds;
    use crate::envelope::Envelope;
    use crate::ids::{DeviceId, TimerId, Timestamp};
    use crate::timers::{TimerKind, TimerSet, TimerState, Weekday};

    fn round_trip<M>(message: M)
    where
        M: Message + PartialEq + std::fmt::Debug,
    {
        let envelope = Envelope::new(MessageIds::new().next(), &message).unwrap();
        let json = envelope.to_json().unwrap();
        assert!(json.contains(&format!(r#""type":"{}""#, M::TYPE)));
        let back = Envelope::from_json(&json).unwrap();
        assert_eq!(back.decode::<M>().unwrap().unwrap(), message);
    }

    fn owner() -> SettingOwner {
        SettingOwner::Person {
            person: PersonId("p1".into()),
        }
    }

    #[test]
    fn settings_messages_round_trip() {
        round_trip(DeviceSettingsRead {});
        round_trip(DeviceSettings {
            settings: vec![DeviceSettingValue {
                owner: owner(),
                setting_key: "accent".into(),
                value: serde_json::json!({"accent_name": "tide"}),
                version: Version(4),
            }],
        });
    }

    #[test]
    fn setting_save_and_outcomes_round_trip() {
        round_trip(DeviceSettingSave {
            owner: owner(),
            setting_key: "accent".into(),
            value: serde_json::json!("ember"),
            based_on_version: Some(Version(4)),
        });
        for outcome in [
            DeviceSettingSaveOutcome::Applied {
                version: Version(5),
            },
            DeviceSettingSaveOutcome::Refused {
                current_value: serde_json::json!("tide"),
                current_version: Version(6),
                reason: None,
            },
            DeviceSettingSaveOutcome::Denied {
                reason: "not yours".into(),
            },
        ] {
            round_trip(DeviceSettingSaved {
                owner: owner(),
                setting_key: "accent".into(),
                outcome,
            });
        }
        let json = serde_json::to_string(&DeviceSettingSaveOutcome::Applied {
            version: Version(5),
        })
        .unwrap();
        assert_eq!(json, r#"{"type":"applied","version":5}"#);
    }

    #[test]
    fn timers_messages_round_trip() {
        round_trip(DeviceTimersRead {});
        round_trip(DeviceTimersChanged {});
        let message = DeviceTimers {
            timers: vec![HouseholdTimer {
                timer: TimerSet {
                    timer_id: TimerId("t1".into()),
                    kind: TimerKind::Alarm,
                    label: "wake".into(),
                    set_by: None,
                    set_on: DeviceId("d1".into()),
                    ring_on: Some(DeviceId("d1".into())),
                    duration_ms: None,
                    minute_of_day: Some(420),
                    repeat_days: vec![Weekday::Monday],
                    started_at: None,
                    next_due_at: Some(Timestamp(9)),
                },
                state: TimerState::Running,
                remaining_ms: None,
            }],
        };
        round_trip(message);
    }

    #[test]
    fn people_and_photo_messages_round_trip() {
        round_trip(DevicePeopleRead {});
        round_trip(DevicePeople {
            people: vec![DevicePerson {
                person_id: PersonId("p1".into()),
                name: "Sam".into(),
                accent: Some(serde_json::json!("tide")),
                has_photo: true,
            }],
        });
        round_trip(DevicePersonPhotoRead {
            person_id: PersonId("p1".into()),
        });
        round_trip(DevicePersonPhoto {
            person_id: PersonId("p1".into()),
            content_type: Some("image/jpeg".into()),
            photo_base64: Some("AAEC".into()),
        });
        let none: DevicePersonPhoto =
            serde_json::from_str(r#"{"person_id":"p1","extra":1}"#).unwrap();
        assert_eq!(none.photo_base64, None);
    }

    #[test]
    fn figure_package_messages_round_trip() {
        round_trip(DeviceFigurePackageRead {
            assistant_id: AssistantId("a1".into()),
        });
        round_trip(DeviceFigurePackage {
            assistant_id: AssistantId("a1".into()),
            package_hash: Some("abc".into()),
            package_base64: Some("AAEC".into()),
        });
        let none: DeviceFigurePackage =
            serde_json::from_str(r#"{"assistant_id":"a1","extra":1}"#).unwrap();
        assert_eq!(none.package_hash, None);
        assert_eq!(none.package_base64, None);
    }
}
