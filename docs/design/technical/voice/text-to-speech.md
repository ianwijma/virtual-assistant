# Text to speech

Speaking an assistant's answer. Part of [the voice design](README.md).

Status: draft. The starting point is taken from the earlier voice
assistant, where this part works. It is to be confirmed in Rust.

## Design

- Providers are modular and configurable: local voices and cloud ones
  behind one interface, chosen on the Speech page of the
  [admin panel](../clients/web-admin.md), where a voice can be tested.
  The page sets the household's default voice. An assistant's own voice
  wins. See [speech to text](speech-to-text.md).
- A local voice must be enough for the system to work.
- **The default voice is downloaded when the server is first set up,**
  not bundled in the package.
- **The default is the Piper voice "ljspeech",** released as
  public domain by its publisher, run through the sherpa-onnx library (Apache-2.0), which has a
  Rust crate.
- **Set-up suggests better ones:** the voices Kokoro-82M (Apache-2.0) and
  Kyutai Pocket TTS (CC-BY-4.0; each voice has its own licence), then the
  cloud options. Of the Pocket TTS voices, only those whose own licence
  allows commercial use are offered. See
  [licensing and hardware](../licensing-and-hardware.md#speech-models-and-voices).
- **The Piper voice "lessac" is not used.** It is trained on restricted
  data.
- The first cloud providers are ElevenLabs and Cartesia.
- Each [assistant](assistants.md) has its own voice.
- English first, built so that other languages can be added.
- **Speech is produced on the server only, for now.** Devices play the
  audio the server sends. Producing it on capable devices can be added
  later, and the design must not rule that out.
- **Fixed sentences are kept.** When a system feature speaks a sentence
  whose text does not change, the audio can be made once and reused.
- An answer is always speakable. A device without a screen gets the answer
  by voice. See [A2UI](../a2ui.md).
- **A reply tag never cuts the speech.** Clauses are cut where the
  speech would be cut anyway, never at a tag, so a tag cannot make the
  voice sound broken. A tag's moment within its clause is placed by the
  voice's own timings. See [reply tags](reply-tags.md).
- **Timings are required of every voice in the first release,** and the
  provider interface returns them with the audio:
  - ElevenLabs gives the time of each character, and Cartesia the time
    of each word.
  - Piper and Kokoro already work out a duration for each phoneme. A
    one-off edit of the voice file makes it an output, with no
    retraining. Reading it out through the voice engine is still to be
    built; see the open question.
  - For a voice that gives no timings, or when timings fail, a tag's time
    is estimated from its place in the text, as a share of the clause's
    audio, with the silence at the start and end of the clause's audio
    left out first.
  - The character's mouth follows loudness. See
    [character control](character-control.md) and
    [the research](../../../reference/tag-timing.md).

## Starting point from the earlier voice assistant

**One interface for every provider.** A provider takes a stream of
clauses and returns a stream of audio, each piece marked with the clause
it belongs to.

**Speaking early.** The answer is cut into clauses while the AI model is
still writing, and each clause is sent to the voice at once. Speech starts
before the answer is complete.

**Interruption.** When the person talks over the assistant, speech stops.
The conversation history keeps only the clauses the person actually heard.

**Providers.**

| Provider | Kind | Notes |
|---|---|---|
| Piper, through sherpa-onnx | Local | Many voices, with differing licences |
| Kokoro, through sherpa-onnx | Local | Apache-2.0 |
| Cartesia | Cloud | Optional |
| ElevenLabs | Cloud | Optional |

**Sharing.** Assistants with the same voice share one voice engine.

## Verified and assumed

Verified in the earlier project's code:

- The interface, speaking by clause, and keeping only heard clauses.

Known licence traps, from the earlier project's own notes, which say they
have had no legal review:

- Its default English Piper voice is for non-commercial use only, and so
  is at least one other.
- Several Piper voices are free for commercial use.
- The pronunciation data used by local voices is GPLv3, which fits this
  project but must ship with its sources.

Verified on 29 November 2026, from sherpa-onnx's c-api.h and piper1-gpl's
ALIGNMENTS.md: sherpa-onnx returns only samples and a sample rate; Piper
returns phoneme alignments in Python and C++ after a voice is patched.
The sources are listed in [character control](character-control.md).

Measured on 2 December 2026, on the development machine, in English; the
numbers are in [the research](../../../reference/tag-timing.md):

- ElevenLabs gives the time of each character, within -57 to +32 ms of
  the audio (flash) and -20 to +130 ms (v4 turbo). Its websocket times
  count from the start of the whole clause.
- Cartesia sonic-3 gives each word's time with `add_timestamps` on the
  websocket, within about 47 to 74 ms.
- A patched Piper voice gives the duration of each phoneme, exact to one
  11.6 ms frame. sherpa-onnx 1.13.8 loads it and gives the same audio but
  keeps only the samples; this was read from its source, not built.
- sherpa-onnx 2.0 removed espeak-ng and piper-phonemize, and its 2.0.3
  wheel fails on Piper voices. On version 2 our own code must make the
  phonemes.

Assumed, needing a build to confirm:

- The default voice is fast enough on a small ARM box. It can change when
  measured.
- Local voices are fast enough on a low-power ARM box.

## Open questions

- sherpa-onnx 2 no longer turns text into phonemes for Piper. Which
  version is used, and what makes the phonemes? And is a local voice's
  timing taken from a changed sherpa-onnx, or by running the voice file
  directly with `ort` and espeak-ng? The Speech parts thread needs this.
  Suggested answer: sherpa-onnx 2, unchanged, for speech to text,
  finding speech, the speaker match and the wake word. The Piper and
  Kokoro voice files are run directly with `ort`, linked to the ONNX
  Runtime that sherpa-onnx brings, so there is one copy. espeak-ng makes
  the phonemes. Tested on 2 December 2026. It raised these parts:
  - Does espeak-ng make Kokoro's phonemes too, or misaki?
  - Is espeak-ng built from source in our own build, or taken prebuilt
    through the `piper-phonemize` crate?
  - Where is a voice file changed so that it gives its durations: by the
    server when it downloads a voice, or do we publish changed copies?
