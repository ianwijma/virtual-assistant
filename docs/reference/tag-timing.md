# Tag timing

Research into how a reply tag is lined up with the moment in the speech
where it stands. It was done on 2 December 2026 on the development
machine, with the local voices and with ElevenLabs and Cartesia through
their real connections. The audio and the scripts are not kept in the
repository.

This page records findings and the choice the owner made. The choice is
written into [reply tags](../design/technical/voice/reply-tags.md),
[text to speech](../design/technical/voice/text-to-speech.md) and
[character control](../design/technical/voice/character-control.md).

## What was tested

- 6 English clauses with 8 tags in all, spoken by each voice.
- Piper "ljspeech" (5 runs each), Kokoro-82M, ElevenLabs flash v2.5 and
  v4 turbo, Cartesia sonic-3.
- The miss is how far the estimated moment of a tag is from where the
  word is actually spoken.

## The estimate misses

The estimate is the tag's place in the text as a share of the clause's
characters, taken over the clause's audio length.

| Voice | Worst miss | Median miss |
|---|---|---|
| Piper ljspeech | 301 ms | 77 ms |
| Kokoro-82M | 465 ms | 249 ms |
| ElevenLabs flash v2.5 | 200 ms | 126 ms |
| ElevenLabs v4 turbo | 546 ms | 246 ms |
| Cartesia sonic-3 | 558 ms | 132 ms |

- Voices pause where the text shows nothing, and start with silence.
  Kokoro starts with about 320 ms.
- Leaving out the silence at the start and end of the clause's audio
  helps: Kokoro worst 339 ms, mean 165 ms (from 271 ms); Piper worst
  198 ms on the 8 tags.
- A share of phonemes (espeak-ng) was no better. Counting punctuation as
  a pause was worse.

## The four ways compared

| Way | Lines up | Sound | Delay | Work |
|---|---|---|---|---|
| Estimate from the text | Misses of 0.1 to 0.5 s | Untouched | None | Least |
| The voice's own timings | Within about 0.05 to 0.13 s for the cloud voices; exact to one frame (11.6 ms) for Piper | Untouched | None | Cloud: reading a field. Local: a changed voice file and a changed engine |
| Split the text at the tags | Right by construction | Changes, see below | One call to the voice for each part | Medium |
| Line the text up with the audio afterwards | wav2vec2 worst 107 ms, median 24 ms on Piper; Whisper tiny.en and base.en worst 325 ms | Untouched | 0.20 s a clause on 4 threads, 0.53 s on 1 thread (x86, about 3.9 s of audio) | A 360 MB model and PyTorch or an ONNX export |

- The lining-up times are for wav2vec2 base-960h. They were not measured
  on ARM. Whisper writes numbers as digits, which does not match the text.

## What each voice gives

| Voice | Timings | How exact | Extra cost seen |
|---|---|---|---|
| ElevenLabs | The time of each character, on the streaming endpoint and on the websocket, in the same message as the audio they cover | Flash: -57 to +32 ms of the audio. v4 turbo: -20 to +130 ms | None |
| Cartesia sonic-3 | The time of each word, and of each phoneme if asked, with `add_timestamps` on the websocket, slightly before the audio they cover | About 47 to 74 ms early against the spoken words | None |
| Piper | The model already works out a duration for each phoneme. A one-off edit of the voice file makes it an output | Exact to one 11.6 ms frame | None |
| Kokoro | The same, through another node of the model | Not measured | None |

- ElevenLabs websocket times count from the start of the whole clause.
  The documentation says per chunk.
- Piper: piper1-gpl's `patch_voice_with_alignment.py` marks the duration
  node `/Ceil_output_0` as an extra output. For Kokoro the node is
  `/encoder/Clip_output_0`. No retraining is needed.
- sherpa-onnx 1.13.8 loads the patched Piper voice and gives the same
  audio, but its interface returns only samples. It asks for every model
  output and keeps the first. This was read from
  `offline-tts-vits-model.cc`, not built.
- Two ways to get a local voice's timings: a small change to sherpa-onnx
  (a fork or upstream, Apache-2.0) with its C interface and Rust binding,
  or running the voice file directly with the Rust `ort` crate and
  espeak-ng (GPLv3), as piper1-gpl does. Neither is built.
- sherpa-onnx 2.0 removed espeak-ng and piper-phonemize (release notes,
  #4055). The 2.0.3 wheel fails on Piper voices with "phoneme_codepoints
  is empty ... no frontend". On version 2 our own code must make the
  phonemes.

## What splitting does to the sound

| Voice | Effect of cutting the clause at a tag |
|---|---|
| Piper | The clause gets 125 ms longer on average (-151 to +411 ms). The last word before a cut is stretched ("you" 93 to 255 ms, "alarm" 348 to 522 ms). 80 to 120 ms of extra silence at a join without a comma. A comma pause about 100 ms shorter |
| Kokoro | 980 ms longer for each clause. 568 ms of silence at a join against 111 ms natural |
| ElevenLabs | Pause at the join 0.21 s against 0.12 to 0.13 s natural. With `previous_text` and `next_text` 0.07 s, but the first part can end cut off. `previous_request_ids` did not help |
| Cartesia | 0.27 s at the join. One shared context with `continue` is smooth but gives no length for each part, so word timings are needed anyway |

## Not checked

- Languages other than English.
- Timings on ARM.
- The cloud providers' terms on a paid plan for hardware that is sold.
- Neither way of getting a local voice's timings was built.

## The choice

Decided by the owner on 2 December 2026.

- **The way:** a tag is lined up by the voice's own timings. Not by
  splitting the text, not by lining up afterwards.
- **When:** in the first release, for every voice: ElevenLabs, Cartesia,
  Piper and Kokoro.
- **Fallback:** for a voice that gives no timings, or when timings fail,
  the tag's time is estimated from its place in the text as a share of
  the clause's audio, with the silence at the start and end left out
  first.
- **One question remains:** which sherpa-onnx version, what makes the
  phonemes, and how a local voice's timings are taken. It is
  in [the open questions](../open-questions.md) under Speech, for the
  Speech parts thread.
