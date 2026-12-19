-- The speech models the server has put in place (see `crates/voice/models.toml`
-- for the catalogue). One row per installed model; a model that failed to
-- download has no row. The model's licence and attribution stay in the
-- catalogue. Where a model has several download files, the address and
-- checksum are those of its first file, and the byte count is the sum of all.
CREATE TABLE model_files (
    -- The catalogue key, such as `silero-vad`.
    model_key TEXT PRIMARY KEY,
    -- `speech_to_text`, `speech_gate`, `voice` or `speaker`.
    model_kind TEXT NOT NULL,
    -- The model's file or folder, relative to the models folder in the data
    -- folder.
    installed_path TEXT NOT NULL,
    -- Where the first file of the model was downloaded from.
    source_address TEXT NOT NULL,
    -- The SHA-256 of the first downloaded file, in lower-case hex.
    download_sha256 TEXT NOT NULL,
    -- The size of the downloaded files together, in bytes.
    byte_count INTEGER NOT NULL,
    -- When the model was put in place, as an RFC 3339 time.
    installed_at TEXT NOT NULL
);
