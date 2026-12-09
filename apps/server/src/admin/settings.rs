//! The settings messages of the admin panel.
//!
//! Reading: the household's settings are read by an admin; a person's by that
//! person or an admin; a device's by an admin or the person the device belongs
//! to. Writing is judged per key by the settings service, and the keys it
//! refuses come back in `settings.written`.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_core::settings::SettingOwner as CoreOwner;
use heem_protocol::Envelope;
use heem_protocol::admin::{
    ReadSettings, SettingOwner, SettingValue, SettingsValues, SettingsWritten, WriteSettings,
};
use heem_protocol::ids::ChangeId;

use super::Admin;
use super::permit::{admin_only, admin_or_own_device, admin_or_self};
use crate::identity::secrets::new_id;
use crate::settings::SettingWrite;

fn core_owner(owner: &SettingOwner) -> CoreOwner {
    match owner {
        SettingOwner::Household => CoreOwner::Household,
        SettingOwner::Person { person } => CoreOwner::Person(person.clone()),
        SettingOwner::Device { device } => CoreOwner::Device(device.clone()),
    }
}

impl Admin {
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
                        admin_or_own_device(&self.identity, actor, device)?
                    }
                };
                if !may_read {
                    self.deny(actor, re, "you may not read these settings");
                    return Ok(true);
                }
                let owner = core_owner(&message.owner);
                let store = self.settings.values();
                let pairs = match &message.setting_keys {
                    None => store.values_of(&owner)?,
                    Some(keys) => {
                        let mut pairs = Vec::new();
                        for key in keys {
                            if let Some((value, _)) = store.value(&owner, key)? {
                                pairs.push((key.clone(), value));
                            }
                        }
                        pairs
                    }
                };
                let values = pairs
                    .into_iter()
                    .map(|(setting_key, value)| SettingValue { setting_key, value })
                    .collect();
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
                let mut writes = Vec::new();
                for value in message.values {
                    // The panel writes over what is there: base the write on the current version.
                    let based_on = self
                        .settings
                        .values()
                        .value(&owner, &value.setting_key)?
                        .map(|(_, version)| version);
                    writes.push(SettingWrite {
                        change: ChangeId(new_id()),
                        owner: owner.clone(),
                        setting_key: value.setting_key,
                        value: value.value,
                        based_on,
                    });
                }
                let keys: Vec<(ChangeId, String)> = writes
                    .iter()
                    .map(|write| (write.change.clone(), write.setting_key.clone()))
                    .collect();
                let outcome = self.settings.save(actor, writes).await?;
                let denied = keys
                    .into_iter()
                    .filter(|(change, _)| {
                        outcome.denied.contains(change)
                            || outcome.refused.iter().any(|r| &r.change == change)
                    })
                    .map(|(_, key)| key)
                    .collect();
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
    async fn only_an_admin_writes_or_reads_household_settings() {
        let harness = Harness::new();
        harness
            .send(&harness.as_member, write("speech_voice", json!("amy")))
            .await;
        assert_eq!(harness.next().body["denied"], json!(["speech_voice"]));
        let read = || ReadSettings {
            owner: SettingOwner::Household,
            setting_keys: None,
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
