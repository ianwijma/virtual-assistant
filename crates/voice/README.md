# heem-voice

Voice input and output: audio helpers, voice activity, speech to text, text to
speech.

## Model catalogue

`models.toml` lists the models Heem downloads (speech to text, voice activity,
the Piper voice, the speaker model): address, SHA-256, size, publisher and
licence of each. `catalogue::catalogue_models()` reads it. To add or change a
model, download the file once and pin its SHA-256 and byte count, and take the
publisher and licence from the upstream page.

## Models for the tests

Tests marked `#[ignore]` need models. They are not in git. Put them in a
directory and set `HEEM_VOICE_MODELS` to it. The tests stop with a message when
it is not set.

`cargo run -p heem-xtask -- fetch-models --to <directory>` downloads the models
of `models.toml` into it and checks each against its pinned SHA-256. The model
job in CI (`.github/workflows/models.yml`) does that and runs the tests, on
pull requests that touch this crate and every week. Kokoro and LibriSpeech
(below) are not in the catalogue, so that job skips the tests that need them.

- `sherpa-onnx-moonshine-tiny-en-int8/`, from
  <https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-moonshine-tiny-en-int8.tar.bz2>
- `sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8/`, from
  <https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8.tar.bz2>
- `silero_vad.onnx`, from
  <https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/silero_vad.onnx>
- `piper/en_US-ljspeech-medium.onnx` and `.onnx.json`, from
  <https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/ljspeech/medium/>
- `kokoro-en-v0_19/` (`model.onnx`, `tokens.txt`, `voices.bin`), from
  <https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-en-v0_19.tar.bz2>
  (Apache-2.0)

Run them with
`HEEM_VOICE_MODELS=<directory> cargo nextest run -p heem-voice --run-ignored all`.

## Cloud tests

The tests of `cloud/` call real providers and are ignored by default. Each
needs its key in the environment and skips itself when it is missing:
`DEEPGRAM_API_KEY`, `ELEVENLABS_API_KEY` and `CARTESIA_API_KEY`. The Deepgram
test also needs `HEEM_VOICE_MODELS` (the Moonshine test recording).

```sh
HEEM_VOICE_MODELS=<directory> cargo nextest run -p heem-voice --run-ignored all \
  --no-capture -E 'test(/cloud/)'
```

The server has one that lists the voices of both companies and speaks two
words with the first of each:
`cargo nextest run -p heem-server --lib --run-ignored only --no-capture -E 'test(live_a_listed_voice)'`.

## Build

`sherpa-onnx` downloads its prebuilt static libraries on the first build (into
`target/sherpa-onnx-prebuilt/`). Set `SHERPA_ONNX_LIB_DIR` to use a directory
you already have.

`build.rs` builds espeak-ng 1.52.0 (GPL-3.0-or-later) from source, with its
language data. It needs `cmake`, a C and C++ compiler, `curl` and `tar`. It
downloads the source archive once and checks its SHA-256; set
`HEEM_ESPEAK_NG_ARCHIVE` to a copy of the archive to build offline. The build
runs in a short directory under the temporary directory, because espeak-ng's
data compiler cuts long paths. At run time the data is found at the path
compiled in, or at `ESPEAK_DATA_PATH` (the directory that holds
`espeak-ng-data`).

Piper voices run with `ort`, which uses the ONNX Runtime that sherpa-onnx
already links (one copy, nothing to download). No environment variable is
needed: `ort-sys` is built with `disable-linking`, and its symbols are found
in sherpa-onnx's static library.

The `device-sound` feature adds the microphone and speaker (cpal). It needs the
ALSA headers on Linux and is off by default.
