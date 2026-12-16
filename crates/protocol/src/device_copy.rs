//! What a page asks of the device it runs on: the copy of the household's data
//! the device keeps (settings, timers, people and their photos).
//!
//! These messages go between the page and the core of the same device. They are
//! never sent to the server. The core answers them from the device's own store.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::admin::SettingOwner;
use crate::envelope::Message;
use crate::ids::{AssistantId, DeviceId, PersonId, Version};
use crate::lists::HouseholdList;
use crate::notifications::Notification;
use crate::timers::HouseholdTimer;

// ---------------------------------------------------------------------------
// Identity.
// ---------------------------------------------------------------------------

/// Page to core: read the identity the device kept from its last sign-in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceIdentityRead {}

impl Message for DeviceIdentityRead {
    const TYPE: &'static str = "device_copy.identity_read";
}

/// Core to page: the identity the device kept from its last sign-in or session:
/// the device, the person and the assistant assigned to it. It is answered
/// offline. Each field is absent when the device is not signed in or has none.
/// Answers `device_copy.identity_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceIdentity {
    /// The device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub device_id: Option<DeviceId>,
    /// The person the device is signed in as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub person_id: Option<PersonId>,
    /// The assistant assigned to the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assistant_id: Option<AssistantId>,
}

impl Message for DeviceIdentity {
    const TYPE: &'static str = "device_copy.identity";
}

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
    /// Changes kept on the device that the server has not settled yet.
    pub waiting_changes: Vec<DeviceSettingChange>,
}

impl Message for DeviceSettings {
    const TYPE: &'static str = "device_copy.settings";
}

/// One change to a setting: the old value is replaced by a new one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingChange {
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

/// Page to core: save changes to settings, all in one batch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingsSave {
    /// The changes.
    pub changes: Vec<DeviceSettingChange>,
}

impl Message for DeviceSettingsSave {
    const TYPE: &'static str = "device_copy.settings_save";
}

/// How the save of one setting ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum DeviceSettingSaveOutcome {
    /// The value was saved.
    Applied {
        /// The version of the setting now.
        version: Version,
    },
    /// The change is kept on the device and is sent when the server can be reached.
    Waiting,
    /// The value was not saved: someone changed the setting first.
    Stale {
        /// The value the setting has now.
        #[ts(type = "unknown")]
        current_value: serde_json::Value,
        /// The version of the setting now.
        current_version: Version,
    },
    /// The value was not saved: the setting is unknown or the value is wrong.
    Invalid {
        /// Why the change is not valid.
        reason: String,
    },
    /// The person may not change this setting.
    Denied {
        /// Why not.
        reason: String,
    },
}

/// How the save of one setting ended, with whose setting and which key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingResult {
    /// Whose setting it was.
    pub owner: SettingOwner,
    /// The key of the setting.
    pub setting_key: String,
    /// How the save ended.
    pub outcome: DeviceSettingSaveOutcome,
}

/// Core to page: how each change ended. Answers `device_copy.settings_save`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingsSaved {
    /// The result of each change.
    pub results: Vec<DeviceSettingResult>,
}

impl Message for DeviceSettingsSaved {
    const TYPE: &'static str = "device_copy.settings_saved";
}

/// Core to page: changes that were waiting have been settled. Read the settings
/// again. The results may be empty when they are not known.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceSettingsChanged {
    /// How each settled change ended.
    pub results: Vec<DeviceSettingResult>,
}

impl Message for DeviceSettingsChanged {
    const TYPE: &'static str = "device_copy.settings_changed";
}

/// Core to page: a figure package for this assistant was stored. Read it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceFigurePackageChanged {
    /// The assistant.
    pub assistant_id: AssistantId,
}

impl Message for DeviceFigurePackageChanged {
    const TYPE: &'static str = "device_copy.figure_package_changed";
}

/// Core to page: the answer to a `device_copy.*` read the device store could not
/// answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceCopyReadFailed {
    /// Why the read failed.
    pub reason: String,
}

impl Message for DeviceCopyReadFailed {
    const TYPE: &'static str = "device_copy.read_failed";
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
// Lists.
// ---------------------------------------------------------------------------

/// Page to core: read the lists the device holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceListsRead {}

impl Message for DeviceListsRead {
    const TYPE: &'static str = "device_copy.lists_read";
}

/// Core to page: the lists the device holds, with their lines, in the order the
/// lines are kept. Answers `device_copy.lists_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceLists {
    /// The lists, those of the household and the private ones of the people.
    pub lists: Vec<HouseholdList>,
}

impl Message for DeviceLists {
    const TYPE: &'static str = "device_copy.lists";
}

/// Core to page: a sync changed the lists. Read them again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceListsChanged {}

impl Message for DeviceListsChanged {
    const TYPE: &'static str = "device_copy.lists_changed";
}

// ---------------------------------------------------------------------------
// Screen layouts.
// ---------------------------------------------------------------------------

/// Page to core: read the layout the device holds of one of our screens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceLayoutRead {
    /// Our screen's name, for example `timers` or `lists`.
    pub screen: String,
}

impl Message for DeviceLayoutRead {
    const TYPE: &'static str = "device_copy.layout_read";
}

/// Core to page: the layout the device holds of one screen: the newer of the
/// bundled one and the one the server sent. Answers `device_copy.layout_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceLayout {
    /// Our screen's name.
    pub screen: String,
    /// The version of the layout.
    pub layout_version: u32,
    /// The layout, as A2UI 1.0 messages.
    #[ts(type = "unknown")]
    pub a2ui_layout: serde_json::Value,
}

impl Message for DeviceLayout {
    const TYPE: &'static str = "device_copy.layout";
}

/// Core to page: a newer layout of one screen was kept. Read it again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceLayoutsChanged {
    /// Our screen's name.
    pub screen: String,
}

impl Message for DeviceLayoutsChanged {
    const TYPE: &'static str = "device_copy.layouts_changed";
}

// ---------------------------------------------------------------------------
// Notifications.
// ---------------------------------------------------------------------------

/// Page to core: read the notifications delivered to the device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct DeviceNotificationsRead {}

impl Message for DeviceNotificationsRead {
    const TYPE: &'static str = "device_copy.notifications_read";
}

/// Core to page: the notifications delivered to the device, the oldest arrival
/// first, as the server last told them. Answers `device_copy.notifications_read`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DeviceNotifications {
    /// The notifications.
    pub notifications: Vec<Notification>,
}

impl Message for DeviceNotifications {
    const TYPE: &'static str = "device_copy.notifications";
}

// ---------------------------------------------------------------------------
// People and their photos.
// ---------------------------------------------------------------------------

/// One person of the household, as the device holds them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct DevicePerson {
    /// The id of the person.
    pub person_id: PersonId,
    /// The name of the person. Absent when no name is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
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
    use crate::ids::{TimerId, Timestamp};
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
            waiting_changes: vec![],
        });
    }

    #[test]
    fn settings_save_and_outcomes_round_trip() {
        round_trip(DeviceSettingsSave {
            changes: vec![DeviceSettingChange {
                owner: owner(),
                setting_key: "accent".into(),
                value: serde_json::json!("ember"),
                based_on_version: Some(Version(4)),
            }],
        });
        let results: Vec<DeviceSettingResult> = [
            DeviceSettingSaveOutcome::Applied {
                version: Version(5),
            },
            DeviceSettingSaveOutcome::Waiting,
            DeviceSettingSaveOutcome::Stale {
                current_value: serde_json::json!("tide"),
                current_version: Version(6),
            },
            DeviceSettingSaveOutcome::Invalid {
                reason: "unknown setting".into(),
            },
            DeviceSettingSaveOutcome::Denied {
                reason: "not yours".into(),
            },
        ]
        .into_iter()
        .map(|outcome| DeviceSettingResult {
            owner: owner(),
            setting_key: "accent".into(),
            outcome,
        })
        .collect();
        round_trip(DeviceSettingsSaved {
            results: results.clone(),
        });
        round_trip(DeviceSettingsChanged { results });
        round_trip(DeviceSettingsChanged { results: vec![] });
        round_trip(DeviceFigurePackageChanged {
            assistant_id: AssistantId("a1".into()),
        });
        round_trip(DeviceCopyReadFailed {
            reason: "store closed".into(),
        });
        round_trip(DeviceSettings {
            settings: vec![],
            waiting_changes: vec![DeviceSettingChange {
                owner: owner(),
                setting_key: "accent".into(),
                value: serde_json::json!("ember"),
                based_on_version: None,
            }],
        });
        let json = serde_json::to_string(&DeviceSettingSaveOutcome::Applied {
            version: Version(5),
        })
        .unwrap();
        assert_eq!(json, r#"{"type":"applied","version":5}"#);
    }

    #[test]
    fn layout_messages_round_trip() {
        round_trip(DeviceLayoutRead {
            screen: "timers".into(),
        });
        round_trip(DeviceLayoutsChanged {
            screen: "timers".into(),
        });
        round_trip(DeviceLayout {
            screen: "timers".into(),
            layout_version: 1,
            a2ui_layout: serde_json::json!([]),
        });
    }

    #[test]
    fn lists_messages_round_trip() {
        use crate::ids::ListId;
        use crate::lists::HouseholdListLine;
        round_trip(DeviceListsRead {});
        round_trip(DeviceListsChanged {});
        round_trip(DeviceLists {
            lists: vec![HouseholdList {
                list_id: ListId("l1".into()),
                list_name: "Shopping".into(),
                list_kind: "checklist".into(),
                owner: None,
                lines: vec![HouseholdListLine {
                    item_id: "i1".into(),
                    item_text: "milk".into(),
                    ticked: true,
                    added_by: Some(PersonId("p1".into())),
                    added_at: Timestamp(5),
                }],
            }],
        });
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
    fn notifications_messages_round_trip() {
        use crate::notifications::{NotificationId, NotificationKind, NotificationOwner, Section};

        round_trip(DeviceNotificationsRead {});
        round_trip(DeviceNotifications {
            notifications: vec![Notification {
                notification_id: NotificationId("n1".into()),
                owner: NotificationOwner::Household,
                kind: NotificationKind::Notification,
                source_name: "assistant".into(),
                title: "Hello".into(),
                body: "World".into(),
                arrived_at: Timestamp(5),
                section: Section::NeedsAttention,
                needs_answer: false,
                seen_by: vec![],
                snoozed_until: None,
                answer_text: None,
                forwarded_from: None,
                waiting_for_source: false,
                timer_ring: None,
                has_login_code: false,
                approval_view: None,
            }],
        });
        round_trip(DeviceNotifications {
            notifications: vec![],
        });
    }

    #[test]
    fn people_and_photo_messages_round_trip() {
        round_trip(DevicePeopleRead {});
        round_trip(DevicePeople {
            people: vec![DevicePerson {
                person_id: PersonId("p1".into()),
                name: Some("Sam".into()),
                accent: Some(serde_json::json!("tide")),
                has_photo: true,
            }],
        });
        let nameless: DevicePerson =
            serde_json::from_str(r#"{"person_id":"p1","has_photo":false}"#).unwrap();
        assert_eq!(nameless.name, None);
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
    fn identity_messages_round_trip() {
        round_trip(DeviceIdentityRead {});
        round_trip(DeviceIdentity {
            device_id: Some(DeviceId("d1".into())),
            person_id: Some(PersonId("p1".into())),
            assistant_id: Some(AssistantId("a1".into())),
        });
        let none: DeviceIdentity = serde_json::from_str(r#"{"extra":1}"#).unwrap();
        assert_eq!(none.device_id, None);
        assert_eq!(none.assistant_id, None);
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
