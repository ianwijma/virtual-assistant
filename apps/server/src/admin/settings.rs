//! The settings messages of the admin panel.
//!
//! Reading: the household's settings are read by an admin; a person's by that
//! person or an admin; a device's by an admin or the person the device belongs
//! to. Writing is judged per key by the settings service, and the keys it
//! refuses come back in `settings.written`.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_core::settings::{SETTINGS, SettingOwner as CoreOwner};
use heem_protocol::Envelope;
use heem_protocol::admin::{
    ReadSettings, SettingOwner, SettingValue, SettingsValues, SettingsWritten, WriteSettings,
};
use heem_protocol::admin_logs::AdminAccessKind;
use heem_protocol::ids::ChangeId;

use super::Admin;
use super::permit::{admin_only, admin_or_active_own_device, admin_or_self};
use crate::identity::secrets::new_id;
use crate::settings::SettingWrite;

fn core_owner(owner: &SettingOwner) -> CoreOwner {
    match owner {
        SettingOwner::Household => CoreOwner::Household,
        SettingOwner::Person { person } => CoreOwner::Person(person.clone()),
        SettingOwner::Device { device } => CoreOwner::Device(device.clone()),
    }
}

/// What `save_over` did.
pub(super) struct SavedOver {
    /// The keys that were not saved: denied, invalid or still stale.
    pub(super) not_saved: Vec<String>,
    /// How many writes were stored.
    pub(super) applied: usize,
}

impl Admin {
    /// Save settings from the panel, which writes over what is there: a write that was
    /// stale is sent again once, on the version the log gave back.
    pub(super) async fn save_over(
        &self,
        actor: &Actor,
        owner: &CoreOwner,
        values: Vec<(String, serde_json::Value)>,
    ) -> Result<SavedOver, PortError> {
        let writes: Vec<SettingWrite> = values
            .into_iter()
            .map(|(setting_key, value)| SettingWrite {
                change: ChangeId(new_id()),
                owner: owner.clone(),
                setting_key,
                value,
                based_on: None,
            })
            .collect();
        let key_of = |change: &ChangeId, writes: &[SettingWrite]| {
            writes
                .iter()
                .find(|write| &write.change == change)
                .map(|write| write.setting_key.clone())
        };
        let outcome = self.settings.save(actor, writes.clone()).await?;
        let mut applied = outcome.applied.len();
        let mut not_saved: Vec<String> = outcome
            .denied
            .iter()
            .chain(outcome.invalid.iter().map(|invalid| &invalid.change))
            .filter_map(|change| key_of(change, &writes))
            .collect();
        let again: Vec<SettingWrite> = outcome
            .refused
            .iter()
            .filter_map(|refused| {
                let write = writes.iter().find(|write| write.change == refused.change)?;
                Some(SettingWrite {
                    change: ChangeId(new_id()),
                    based_on: Some(refused.version),
                    ..write.clone()
                })
            })
            .collect();
        if !again.is_empty() {
            let second = self.settings.save(actor, again.clone()).await?;
            applied += second.applied.len();
            not_saved.extend(
                second
                    .denied
                    .iter()
                    .chain(second.invalid.iter().map(|invalid| &invalid.change))
                    .chain(second.refused.iter().map(|refused| &refused.change))
                    .filter_map(|change| key_of(change, &again)),
            );
        }
        Ok(SavedOver { not_saved, applied })
    }

    /// Note an admin's read or change of the settings of a person or of a
    /// person's device. Household settings belong to no person.
    fn note_settings_access(
        &self,
        actor: &Actor,
        owner: &SettingOwner,
        kind: AdminAccessKind,
        request_type: &str,
    ) {
        match owner {
            SettingOwner::Household => {}
            SettingOwner::Person { person } => {
                self.access_log.note(actor, person, kind, request_type)
            }
            SettingOwner::Device { device } => {
                self.note_device_access(actor, device, kind, request_type)
            }
        }
    }

    pub(super) async fn handle_settings(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        match envelope.kind.as_str() {
            "settings.read" => {
                let Some(message) = self.decode::<ReadSettings>(envelope) else {
                    return Ok(true);
                };
                let may_read = match &message.owner {
                    SettingOwner::Household => admin_only(actor),
                    SettingOwner::Person { person } => admin_or_self(actor, person),
                    SettingOwner::Device { device } => {
                        admin_or_active_own_device(&self.identity, actor, device)?
                    }
                };
                if !may_read {
                    self.deny(actor, re, "you may not read these settings");
                    return Ok(true);
                }
                let owner = core_owner(&message.owner);
                let store = self.settings.values();
                // Every setting the catalogue keeps at this scope, or the keys asked for.
                let keys: Vec<String> = match &message.setting_keys {
                    None => SETTINGS
                        .iter()
                        .filter(|setting| setting.scopes.contains(&owner.scope()))
                        .map(|setting| setting.key.to_string())
                        .collect(),
                    // A key kept at another scope has no column here: skip it.
                    Some(keys) => keys
                        .iter()
                        .filter(|key| {
                            SETTINGS.iter().any(|setting| {
                                setting.key == key.as_str()
                                    && setting.scopes.contains(&owner.scope())
                            })
                        })
                        .cloned()
                        .collect(),
                };
                let mut pairs = Vec::new();
                for key in keys {
                    if let Some(value) = store.value_or_default(&owner, &key)? {
                        pairs.push((key, value));
                    }
                }
                let values = pairs
                    .into_iter()
                    .map(|(setting_key, value)| SettingValue { setting_key, value })
                    .collect();
                self.note_settings_access(
                    actor,
                    &message.owner,
                    AdminAccessKind::Read,
                    "settings.read",
                );
                self.reply(
                    actor,
                    re,
                    &SettingsValues {
                        owner: message.owner,
                        values,
                    },
                );
            }
            "settings.write" => {
                let Some(message) = self.decode::<WriteSettings>(envelope) else {
                    return Ok(true);
                };
                let owner = core_owner(&message.owner);
                let values: Vec<(String, serde_json::Value)> = message
                    .values
                    .into_iter()
                    .map(|value| (value.setting_key, value.value))
                    .collect();
                let saved = self.save_over(actor, &owner, values).await?;
                let denied = saved.not_saved;
                // One entry for the owner, when a write was really applied.
                if saved.applied > 0 {
                    self.note_settings_access(
                        actor,
                        &message.owner,
                        AdminAccessKind::Change,
                        "settings.write",
                    );
                }
                self.registry.wake_all();
                self.reply(actor, re, &SettingsWritten { denied });
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::admin::{ReadSettings, SettingOwner, SettingValue, WriteSettings};
    use heem_protocol::ids::PersonId;
    use serde_json::json;

    use super::super::testing::Harness;

    fn write(key: &str, value: serde_json::Value) -> WriteSettings {
        WriteSettings {
            owner: SettingOwner::Household,
            values: vec![SettingValue {
                setting_key: key.into(),
                value,
            }],
        }
    }

    #[tokio::test]
    async fn a_read_skips_keys_kept_at_another_scope() {
        let harness = Harness::new();
        harness
            .send(
                &harness.as_member,
                ReadSettings {
                    owner: SettingOwner::Person {
                        person: PersonId("bob".into()),
                    },
                    setting_keys: Some(vec!["speech_voice".into()]),
                },
            )
            .await;
        assert_eq!(harness.next().body["values"], json!([]));
    }

    #[tokio::test]
    async fn the_panel_reads_the_default_of_the_sound_clips_until_it_is_switched_off() {
        let harness = Harness::new();
        let key = "keep_wrong_match_snippets";
        let read = || ReadSettings {
            owner: SettingOwner::Household,
            setting_keys: Some(vec![key.into()]),
        };
        harness.send(&harness.as_admin, read()).await;
        assert_eq!(harness.next().body["values"][0]["value"], json!(true));

        harness
            .send(&harness.as_admin, write(key, json!(false)))
            .await;
        assert_eq!(harness.next().body["denied"], json!([]));
        harness.send(&harness.as_admin, read()).await;
        assert_eq!(harness.next().body["values"][0]["value"], json!(false));
    }

    #[tokio::test]
    async fn only_an_admin_writes_or_reads_household_settings() {
        let harness = Harness::new();
        harness
            .send(&harness.as_member, write("speech_voice", json!("amy")))
            .await;
        assert_eq!(harness.next().body["denied"], json!(["speech_voice"]));
        let read = || ReadSettings {
            owner: SettingOwner::Household,
            setting_keys: Some(vec!["speech_voice".into()]),
        };
        harness.send(&harness.as_member, read()).await;
        assert_eq!(harness.next().kind, "permission.denied");

        harness
            .send(&harness.as_admin, write("speech_voice", json!("amy")))
            .await;
        assert_eq!(harness.next().body["denied"], json!([]));
        // A second write over the first is not stale.
        harness
            .send(&harness.as_admin, write("speech_voice", json!("ryan")))
            .await;
        assert_eq!(harness.next().body["denied"], json!([]));
        harness.send(&harness.as_admin, read()).await;
        let values = harness.next();
        assert_eq!(values.body["values"][0]["value"], "ryan");
    }
}
