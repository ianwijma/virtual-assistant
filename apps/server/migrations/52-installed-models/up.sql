-- The speech models the server has put in place (see `crates/voice/models.toml`
-- for the catalogue). One row per installed model; a model that failed to
-- download has no row. The model's licence and attribution stay in the
-- catalogue.
CREATE TABLE installed_models (
    -- The catalogue key, such as `silero-vad`.
    model_key TEXT NOT NULL PRIMARY KEY,
    -- `speech_to_text`, `speech_gate`, `voice` or `speaker`.
    model_kind TEXT NOT NULL,
    -- The model's file or folder, relative to the models folder in the data
    -- folder.
    installed_path TEXT NOT NULL,
    -- When the model was put in place, as an RFC 3339 time.
    installed_at TEXT NOT NULL
);

-- The files that were downloaded for an installed model: one row per file. A
-- model with several files, such as a Piper voice (`.onnx` and `.onnx.json`),
-- has a row for each. The rows go with the model's row.
CREATE TABLE model_file_downloads (
    -- The installed model this file belongs to.
    model_key TEXT NOT NULL REFERENCES installed_models (model_key) ON DELETE CASCADE,
    -- Where the file was saved, relative to the models folder in the data
    -- folder: the file itself, or the folder an archive was unpacked into.
    saved_path TEXT NOT NULL,
    -- Where the file was downloaded from.
    source_address TEXT NOT NULL,
    -- The SHA-256 of the downloaded file, in lower-case hex.
    download_sha256 TEXT NOT NULL,
    -- The size of the downloaded file, in bytes.
    byte_count INTEGER NOT NULL,
    PRIMARY KEY (model_key, saved_path)
);
