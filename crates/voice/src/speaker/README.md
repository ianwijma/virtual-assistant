# Speaker match: what the model test needs

The test `members_are_told_apart_and_a_guest_is_not_recognised` in
`local.rs` is marked `#[ignore]`. It needs two things in the directory that
`HEEM_VOICE_MODELS` names, next to the other test models (see
`crates/voice/README.md`):

- `3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx` (28 MB,
  Apache-2.0), from
  <https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-recongition-models/3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx>.
  SHA-256 `53cab20ba8f2eb2f6e2d89ecc18e88ef3222169b61b4419cbc13666744a4574b`.
- `LibriSpeech/dev-clean-2/`, recorded read English (CC BY 4.0), from
  <https://www.openslr.org/resources/31/dev-clean-2.tar.gz> (126 MB).
  Unpack it in the directory: `tar -xzf dev-clean-2.tar.gz` makes
  `LibriSpeech/dev-clean-2/`.

Neither goes into git. Run the test with
`HEEM_VOICE_MODELS=<directory> cargo nextest run -p heem-voice --run-ignored all speaker`.
