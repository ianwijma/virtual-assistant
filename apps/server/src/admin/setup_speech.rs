//! The speech step of the first-run set-up (`setup.speech`). After the first
//! admin exists, only an admin sends it. It stores the household's speech
//! settings.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_core::settings::{SPEECH_LANGUAGE, SPEECH_PROVIDER, SPEECH_VOICE, SettingOwner};
use heem_protocol::Envelope;
use heem_protocol::admin::SetupSpeech;
use heem_protocol::ids::ChangeId;
use heem_protocol::setup::{SetupRefused, SetupRefusedReason, SetupSaved};

use super::Admin;
use super::permit::admin_only;
use crate::identity::secrets::new_id;
use crate::settings::SettingWrite;

impl Admin {
    pub(super) async fn handle_setup_speech(
        &self,
        actor: &Actor,
        envelope: &Envelope,
    ) -> Result<bool, PortError> {
        let re = envelope.id;
        let Some(message) = self.decode::<SetupSpeech>(envelope) else {
            return Ok(true);
        };
        let refused = SetupRefused {
            reason: SetupRefusedReason::AlreadySetUp,
            detail: None,
        };
        if !admin_only(actor) {
            self.reply(actor, re, &refused);
            return Ok(true);
        }
        let owner = SettingOwner::Household;
        let mut writes = Vec::new();
        for (setting_key, value) in [
            (SPEECH_PROVIDER, message.provider),
            (SPEECH_LANGUAGE, message.language),
            (SPEECH_VOICE, message.voice),
        ] {
            let based_on = self
                .settings
                .values()
                .value(&owner, setting_key)?
                .map(|(_, version)| version);
            writes.push(SettingWrite {
                change: ChangeId(new_id()),
                owner: owner.clone(),
                setting_key: setting_key.to_string(),
                value: serde_json::Value::String(value),
                based_on,
            });
        }
        let outcome = self.settings.save(actor, writes).await?;
        if outcome.denied.is_empty() && outcome.refused.is_empty() {
            self.registry.wake_all();
            self.reply(actor, re, &SetupSaved {});
        } else {
            self.reply(actor, re, &refused);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use heem_protocol::admin::{ReadSettings, SettingOwner, SetupSpeech};

    use super::super::testing::Harness;

    fn setup() -> SetupSpeech {
        SetupSpeech {
            provider: "local".into(),
            language: "en".into(),
            voice: "amy".into(),
        }
    }

    #[tokio::test]
    async fn an_admin_stores_the_speech_settings_and_a_member_is_refused() {
        let harness = Harness::new();
        harness.send(&harness.as_member, setup()).await;
        assert_eq!(harness.next().kind, "setup.refused");

        harness.send(&harness.as_admin, setup()).await;
        assert_eq!(harness.next().kind, "setup.saved");
        harness
            .send(
                &harness.as_admin,
                ReadSettings {
                    owner: SettingOwner::Household,
                    setting_keys: Some(vec![
                        "speech_provider".into(),
                        "speech_language".into(),
                        "speech_voice".into(),
                    ]),
                },
            )
            .await;
        let values = harness.next();
        let stored: Vec<_> = values.body["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pair| pair["value"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(stored, ["local", "en", "amy"]);
    }
}
