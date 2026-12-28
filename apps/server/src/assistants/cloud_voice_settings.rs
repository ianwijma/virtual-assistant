//! How an assistant speaks with a voice of ElevenLabs: its model and two settings.

use heem_core::ports::PortError;
use heem_core::ports::text_to_speech::ElevenLabsSettings;
use heem_protocol::ids::AssistantId;
use heem_voice::cloud::ELEVENLABS_MODELS;
use rusqlite::{OptionalExtension, Transaction, params};

use super::AssistantStore;

/// Whether these can be stored: a model that is offered, and percentages.
pub fn are_valid(settings: &ElevenLabsSettings) -> bool {
    let is_percentage = |value: Option<u8>| value.is_none_or(|percent| percent <= 100);
    ELEVENLABS_MODELS.contains(&settings.model_name.as_str())
        && is_percentage(settings.stability_percent)
        && is_percentage(settings.similarity_percent)
}

/// Store them, inside the transaction that writes the assistant.
pub fn store_elevenlabs_settings(
    transaction: &Transaction<'_>,
    assistant: &AssistantId,
    settings: &ElevenLabsSettings,
) -> rusqlite::Result<()> {
    transaction
        .execute(
            "INSERT INTO assistant_cloud_voice_settings
                (assistant_id, model_name, stability_percent, similarity_percent)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (assistant_id) DO UPDATE SET
                model_name = excluded.model_name,
                stability_percent = excluded.stability_percent,
                similarity_percent = excluded.similarity_percent",
            params![
                assistant.0,
                settings.model_name,
                settings.stability_percent,
                settings.similarity_percent
            ],
        )
        .map(|_| ())
}

impl AssistantStore {
    /// How the assistant speaks with a voice of ElevenLabs. `None` when it uses the defaults.
    pub fn elevenlabs_settings(
        &self,
        assistant: &AssistantId,
    ) -> Result<Option<ElevenLabsSettings>, PortError> {
        self.db.with(|connection| {
            connection
                .query_row(
                    "SELECT model_name, stability_percent, similarity_percent
                     FROM assistant_cloud_voice_settings WHERE assistant_id = ?1",
                    [&assistant.0],
                    |row| {
                        Ok(ElevenLabsSettings {
                            model_name: row.get(0)?,
                            stability_percent: row.get(1)?,
                            similarity_percent: row.get(2)?,
                        })
                    },
                )
                .optional()
        })
    }
}
