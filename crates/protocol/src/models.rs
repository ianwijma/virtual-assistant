//! The speech models the server downloads at set-up: which ones there are,
//! and how far each one is.
//!
//! Admin only; a member is refused. The server answers `models.list` and
//! `models.download` with the state of every model, and pushes
//! `models.states` again to the admin's connection that asked as a download
//! moves on.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// What a model is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum ModelKind {
    SpeechToText,
    SpeechGate,
    Voice,
    Speaker,
}

/// How far the download of a model is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(tag = "type", rename_all = "snake_case")]
pub enum ModelDownloadStage {
    /// The model is not on the server.
    NotInstalled,
    /// The files are being downloaded and checked.
    Downloading {
        /// How much of the download is done, 0 to 100.
        percent: u8,
    },
    /// The model is on the server.
    Installed,
    /// The download did not finish.
    Failed {
        /// Why, in words for the admin.
        reason: String,
    },
}

/// One model as the admin panel shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelState {
    /// The key of the model in the catalogue.
    pub model_key: String,
    pub model_kind: ModelKind,
    pub display_name: String,
    pub publisher_name: String,
    /// The page the "by" link opens.
    pub publisher_link: String,
    pub licence_name: String,
    /// The size of all its files together, in bytes.
    #[ts(type = "number")]
    pub byte_count: u64,
    pub stage: ModelDownloadStage,
}

/// Admin to server: list the state of every model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ModelsList {}

impl Message for ModelsList {
    const TYPE: &'static str = "models.list";
}

/// Admin to server: download every model that this server needs and that is not
/// installed. Sending it again retries a failed download.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ModelsDownload {}

impl Message for ModelsDownload {
    const TYPE: &'static str = "models.download";
}

/// Server to admin: the state of every model that this server needs. The answer
/// to both requests, and pushed again as a download moves on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ModelsStates {
    pub models: Vec<ModelState>,
}

impl Message for ModelsStates {
    const TYPE: &'static str = "models.states";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Envelope, MessageId};

    fn model(model_key: &str, stage: ModelDownloadStage) -> ModelState {
        ModelState {
            model_key: model_key.to_string(),
            model_kind: ModelKind::SpeechToText,
            display_name: "Moonshine tiny, English".to_string(),
            publisher_name: "Useful Sensors".to_string(),
            publisher_link: "https://github.com/usefulsensors/moonshine".to_string(),
            licence_name: "MIT".to_string(),
            byte_count: 123_456_789,
            stage,
        }
    }

    #[test]
    fn states_round_trip_with_each_stage() {
        let states = ModelsStates {
            models: vec![
                model("a", ModelDownloadStage::NotInstalled),
                model("b", ModelDownloadStage::Downloading { percent: 42 }),
                model("c", ModelDownloadStage::Installed),
                model(
                    "d",
                    ModelDownloadStage::Failed {
                        reason: "The checksum did not match".to_string(),
                    },
                ),
            ],
        };
        let envelope = Envelope::new(MessageId(1), &states).unwrap();
        assert_eq!(envelope.kind, "models.states");
        assert_eq!(envelope.body["models"][0]["stage"]["type"], "not_installed");
        assert_eq!(envelope.body["models"][1]["stage"]["percent"], 42);
        assert_eq!(envelope.body["models"][0]["model_kind"], "speech_to_text");
        assert_eq!(envelope.decode::<ModelsStates>().unwrap().unwrap(), states);
    }

    #[test]
    fn requests_have_their_own_types() {
        assert_eq!(ModelsList::TYPE, "models.list");
        assert_eq!(ModelsDownload::TYPE, "models.download");
    }
}
