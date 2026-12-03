# heem-voice

Voice input and output: audio helpers, voice activity, speech to text.

## Models for the tests

Tests marked `#[ignore]` need models. They are not in git. Put them in the
directory named by `HEEM_VOICE_MODELS` (default
`/workspace/build-cache/ian/heem-voice-models`):

- `sherpa-onnx-moonshine-tiny-en-int8/`, from
  <https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-moonshine-tiny-en-int8.tar.bz2>
- `silero_vad.onnx`, from
  <https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx>
- `piper/en_US-ljspeech-medium.onnx` and `.onnx.json`, from
  <https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/ljspeech/medium/>

Run them with `cargo nextest run -p heem-voice --run-ignored all`.

## Build

`sherpa-onnx` downloads its prebuilt static libraries on the first build (into
`target/sherpa-onnx-prebuilt/`). Set `SHERPA_ONNX_LIB_DIR` to use a directory
you already have.

The `device-sound` feature adds the microphone and speaker (cpal). It needs the
ALSA headers on Linux and is off by default.
