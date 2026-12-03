//! Helpers shared by the tests that need models.

use std::path::PathBuf;

/// The directory with the test models, named by `HEEM_VOICE_MODELS`.
pub fn models_dir() -> PathBuf {
    std::env::var_os("HEEM_VOICE_MODELS").map(PathBuf::from).expect(
        "set HEEM_VOICE_MODELS to the directory with the test models (see crates/voice/README.md)",
    )
}
