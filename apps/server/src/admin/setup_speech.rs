//! The speech step of the first-run set-up (`setup.speech`). After the first
//! admin exists, only an admin sends it. It stores the household's speech
//! settings.

use heem_core::ports::PortError;
use heem_core::ports::permission::Actor;
use heem_core::settings::{
    LOCAL_SPEECH_PROVIDER, SPEECH_LANGUAGE, SPEECH_TO_TEXT_PROVIDER, SPEECH_VOICE, SettingOwner,
    TEXT_TO_SPEECH_PROVIDER,
};
use heem_protocol::Envelope;
use heem_protocol::admin::SetupSpeech;
use heem_protocol::setup::{SetupRefused, SetupRefusedReason, SetupSaved};

use super::Admin;
use super::permit::admin_only;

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
        // A provider the server cannot run refuses the step before anything is stored.
        let unsupported = [
            &message.speech_to_text_provider,
            &message.text_to_speech_provider,
        ]
        .into_iter()
        .find(|provider| provider.as_str() != LOCAL_SPEECH_PROVIDER);
        if let Some(provider) = unsupported {
            let not_supported = SetupRefused {
                reason: SetupRefusedReason::ProviderNotSupported,
                detail: Some(format!("the speech provider {provider} is not supported")),
            };
            self.reply(actor, re, &not_supported);
            return Ok(true);
        }
        let owner = SettingOwner::Household;
        let values = [
            (SPEECH_TO_TEXT_PROVIDER, message.speech_to_text_provider),
            (TEXT_TO_SPEECH_PROVIDER, message.text_to_speech_provider),
            (SPEECH_LANGUAGE, message.language),
            (SPEECH_VOICE, message.voice),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_string(), serde_json::Value::String(value)))
        .collect();
        let saved = self.save_over(actor, &owner, values).await?;
        if saved.not_saved.is_empty() {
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
            speech_to_text_provider: "local".into(),
            text_to_speech_provider: "local".into(),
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
                        "speech_to_text_provider".into(),
                        "text_to_speech_provider".into(),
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
        assert_eq!(stored, ["local", "local", "en", "amy"]);
    }

    #[tokio::test]
    async fn a_provider_other_than_local_is_refused_and_nothing_is_stored() {
        let harness = Harness::new();
        let mut cloud = setup();
        cloud.text_to_speech_provider = "elevenlabs".into();
        harness.send(&harness.as_admin, cloud).await;
        let refused = harness.next();
        assert_eq!(refused.kind, "setup.refused");
        assert_eq!(refused.body["reason"], "provider_not_supported");
        harness
            .send(
                &harness.as_admin,
                ReadSettings {
                    owner: SettingOwner::Household,
                    setting_keys: Some(vec!["speech_language".into(), "speech_voice".into()]),
                },
            )
            .await;
        let values = harness.next();
        assert!(
            values.body["values"]
                .as_array()
                .unwrap()
                .iter()
                .all(|pair| pair["value"].is_null()),
            "nothing is stored: {}",
            values.body
        );
    }
}
