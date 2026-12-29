//! The models Heem downloads, read from `models.toml`.
//!
//! One entry per model, with the files to download, the checksum of each, and
//! the publisher and licence to show. The server downloads from it and the
//! licence list is built from it.

use serde::Deserialize;

/// The catalogue file, compiled in.
const CATALOGUE_TOML: &str = include_str!("../models.toml");

/// What a model is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelKind {
    SpeechToText,
    SpeechGate,
    Voice,
    Speaker,
}

/// How a downloaded file is put in place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unpack {
    /// Extract the archive into the models folder.
    TarBz2,
    /// Save the file as it is, at `saved_as`.
    None,
}

/// One file to download for a model.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DownloadFile {
    pub source_address: String,
    /// 64 lowercase hex characters, of the downloaded bytes.
    pub download_sha256: String,
    pub byte_count: u64,
    pub unpack: Unpack,
    /// Path under the models folder, for `Unpack::None`.
    pub saved_as: Option<String>,
}

/// One model of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CatalogueModel {
    pub model_key: String,
    pub model_kind: ModelKind,
    pub display_name: String,
    pub publisher_name: String,
    pub publisher_link: String,
    /// An SPDX id, or `public-domain`.
    pub licence_name: String,
    /// The full text, when no standard text fits.
    pub licence_statement: Option<String>,
    pub copyright_lines: Vec<String>,
    /// Path under the models folder that exists when the model is installed.
    pub installed_path: String,
    /// For a voice: the `speech_voice` value (the Piper file stem).
    pub voice_id: Option<String>,
    /// For a voice: the name people see.
    pub voice_name: Option<String>,
    /// For a model that not every server needs: the value of the setting
    /// `speech_to_text_provider` that uses it. It is downloaded only then.
    pub used_by_provider: Option<String>,
    /// For an archive: the files the engine loads from its folder. Without
    /// all of them the model cannot be used.
    #[serde(default)]
    pub engine_files: Vec<String>,
    pub download_files: Vec<DownloadFile>,
}

impl CatalogueModel {
    /// The bytes to download for the whole model.
    pub fn byte_count(&self) -> u64 {
        self.download_files.iter().map(|file| file.byte_count).sum()
    }
}

#[derive(Deserialize)]
struct CatalogueFile {
    catalogue_models: Vec<CatalogueModel>,
}

/// Every model of the catalogue, in file order.
///
/// Panics when the compiled-in file is malformed; a test guards against it.
pub fn catalogue_models() -> Vec<CatalogueModel> {
    toml::from_str::<CatalogueFile>(CATALOGUE_TOML)
        .expect("models.toml is valid")
        .catalogue_models
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_catalogue_parses_with_unique_keys() {
        let models = catalogue_models();
        assert_eq!(models.len(), 5);
        let keys: HashSet<_> = models.iter().map(|model| &model.model_key).collect();
        assert_eq!(keys.len(), models.len());
        for model in &models {
            assert!(!model.download_files.is_empty(), "{}", model.model_key);
        }
    }

    #[test]
    fn every_file_is_pinned_and_every_voice_has_an_id() {
        for model in catalogue_models() {
            for file in &model.download_files {
                assert_eq!(file.download_sha256.len(), 64, "{}", model.model_key);
                assert!(
                    file.download_sha256
                        .chars()
                        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)),
                    "{}",
                    model.model_key
                );
                assert!(file.byte_count > 0, "{}", model.model_key);
                assert!(file.source_address.starts_with("https://"));
                assert_eq!(
                    file.unpack == Unpack::None,
                    file.saved_as.is_some(),
                    "{}",
                    model.model_key
                );
            }
            let is_archive = |file: &DownloadFile| file.unpack == Unpack::TarBz2;
            assert_eq!(
                model.download_files.iter().any(is_archive),
                !model.engine_files.is_empty(),
                "{}",
                model.model_key
            );
            assert_eq!(
                model.model_kind == ModelKind::Voice,
                model.voice_id.is_some(),
                "{}",
                model.model_key
            );
            assert_eq!(
                model.voice_id.is_some(),
                model.voice_name.is_some(),
                "{}",
                model.model_key
            );
        }
    }
}
