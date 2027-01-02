# Text to speech

Speaking an assistant's answer. Part of [the voice design](README.md).

Status: draft. The starting point is taken from the earlier voice
assistant, where this part works. It is to be confirmed in Rust.

## Design

- Providers are modular and configurable: local voices and cloud ones
  behind one interface, chosen on the Talking page of the
  [admin panel](../clients/web-admin.md), where a voice can be tested.
  The page sets the household's default voice. An assistant's own voice
  wins. A household can also make voices of its own, see
  [voice cloning](voice-cloning.md). See
  [speech to text](speech-to-text.md).
- A local voice must be enough for the system to work.
- **The default voice is downloaded when the server is first set up,**
  not bundled in the package.
- **The default is the Piper voice "ljspeech",** released as
  public domain by its publisher, run directly with the `ort` crate. See
  [Local voices](#local-voices).
- **Set-up suggests better ones:** the voices Kokoro-82M (Apache-2.0) and
  Kyutai Pocket TTS (CC-BY-4.0; each voice has its own licence), then the
  cloud options. Of the Pocket TTS voices, only those whose own licence
  allows commercial use are offered. See
  [licensing and hardware](../licensing-and-hardware.md#speech-models-and-voices).
- **The Piper voice "lessac" is not used.** It is trained on restricted
  data.
- The first cloud providers are ElevenLabs and Cartesia.
- **ElevenLabs speaks with v4 Turbo** (`eleven_v4_turbo`) by default. On
  28 December 2026 it gave its first sound after 232 ms, against 242 ms
  for Flash v2.5 and 1064 ms for v4 (the middle of three short sentences
  on the development machine). It costs the same as Flash, and it can
  laugh and whisper. Cartesia uses `sonic-3`.
- **Each assistant has its own ElevenLabs settings:** the model, how
  steady the voice is (stability) and how close it stays to the original
  (similarity). Only what an admin moved is stored and sent. With neither
  moved the voice speaks with its own values at ElevenLabs. With one moved
  ElevenLabs uses its usual value for the other: 50% stability, 75%
  similarity.
- **Speech is 24 kHz from the voice to the speaker,** and the microphone
  stays at 16 kHz. At 16 kHz a voice loses everything above 8 kHz and
  sounds dull next to the company's own website. A device brings the
  speech to the rate of its speaker with a filter, never by drawing
  straight lines between the samples, which adds false tones.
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
  - Piper and Kokoro already work out a duration for each phoneme. The
    server changes the voice file so that it gives them, with no
    retraining, and the program runs it directly. See
    [Local voices](#local-voices).
  - For a voice that gives no timings, or when timings fail, a tag's time
    is estimated from its place in the text, as a share of the clause's
    audio, with the silence at the start and end of the clause's audio
    left out first.
  - The character's mouth follows loudness. See
    [character control](character-control.md) and
    [the research](../../../reference/tag-timing.md).
- **The playback position is what the person has heard.** A device
  reports `samples_played` as the samples heard, with its output delay
  already counted, and reports `output_delay_ms` as 0. A consumer does not
  take the delay off again.
- **The device reports it in `voice.played`,** with `samples_played` and
  `output_delay_ms` and `playback_stopped`, counted from the start of
  each answer, about every 100 ms while it plays (`playback_stopped`
  false) and once when it has stopped (`playback_stopped` true). The
  server cuts an interrupted answer only at the report with
  `playback_stopped` true, or when the connection closes. A periodic
  report never triggers the cut, and a position from an earlier answer
  never counts toward the next answer. The server stops speech by
  sending `voice.state` with a state other than `speaking`, and the device
  then drops the speech it holds. See
  [the protocol](../server/protocol.md#playback-position-and-stopping-speech).

## Cloud voices

- **The key is given on the Talking page,** in the group "Cloud voices":
  one row for each company, with whether it is set up. An opened row takes
  the key, which is kept in the vault (`elevenlabs_api_key`,
  `cartesia_api_key`). A new or removed key counts at once. ElevenLabs
  also writes down speech with the same key, which can be given on the
  Listening page too.
- **A company with a key has its voices in the list,** on the Talking page
  and on an assistant's page. ElevenLabs lists the voices of the account,
  Cartesia its English voices, at most 500 of each. The server asks a
  company only when somebody looks at the list, and answers with what it
  knows, so a company that is slow or gone never holds up the page or the
  local voices. The lists are kept in memory, forgotten on restart.
- **A cloud voice's id names its company,** such as `elevenlabs:abc`. An
  assistant's record and the household's setting hold that id, and it
  decides who gets the text.
- **The page says that the text leaves the house.** While a cloud voice is
  chosen, a line of small text under it says "Everything the assistant says
  with this voice is sent to ElevenLabs." A second line says why the voice
  does not speak, when the key is missing or refused, the company cannot be
  reached, or it no longer has the voice.
  An assistant without a voice of its own shows the line when the
  household's voice is a cloud voice. A member sees it on the page of their
  own assistant too.
- **Only an admin chooses a cloud voice,** also for a member's own
  assistant, as it spends the household's key. The server keeps the stored
  voice when a member sends another cloud voice. A
  [cloned voice](voice-cloning.md) of the household is the exception: a
  member may choose it for their own assistant.
- **When a cloud voice fails, the server's own voice goes on.** It says the
  clause that broke off again from its start, and then the rest. A voice
  counts as failed on an error, or when no sound comes for 5 seconds. It is
  then left alone for a minute, unless its key changes. The own voice is
  the household's when that is a local one, else ljspeech, else the first
  installed voice.
- **A local voice never falls back to the cloud.** Its text was not meant
  to leave the house.
- **A voice test never falls back.** It says why the voice cannot speak.

## Local voices

How Piper and Kokoro are run.

- **sherpa-onnx 2 is used unchanged,** through its official Rust crate
  (Apache-2.0), for speech to text, finding speech, the speaker match and
  the wake word. It does not run the local voices: version 2 no longer
  makes phonemes for Piper, and it returns no timings.
- **The Piper and Kokoro voice files are run directly** with the Rust
  `ort` crate, linked to the ONNX Runtime that sherpa-onnx brings, so
  that the program holds one copy of it. `ort`'s API feature follows the
  ONNX Runtime version sherpa-onnx brings, and the two change together.
- **espeak-ng (GPLv3) makes the phonemes** for both Piper and Kokoro.
  misaki is not used.
- **espeak-ng is built from source in our own build,** for x86-64 and
  ARM64. The prebuilt `piper-phonemize` crate is not used.
- **The server changes a voice file itself** so that it gives its
  durations, when it downloads or loads the voice. We publish no changed
  copies, so a voice a person adds works too.
- **A tag's time comes from the durations.** Each word's own phonemes are
  lined up with the sentence's phonemes, which gives the word a start
  time, and so a tag's place in the text becomes a time. Counting words
  is not enough: espeak-ng joins some short words into one phoneme group.
- **A clause longer than a local voice takes at a time is cut.** Kokoro
  is reported to take at most 510 tokens. The clause is cut at the last
  word boundary before the limit, at a punctuation mark where there is
  one. The parts are spoken one after the other as the same clause, and
  the word times of a later part count on from the audio before it.
- **The word times travel on the last chunk of a clause.** The core's
  `SpeechChunk` carries them there: each word's place in the clause text,
  counted in bytes, its start in milliseconds from the start of the
  clause's audio, and where they came from (the voice, or the estimate).
  Other chunks carry none. The core has the field; the local voices fill
  it.
- **The installed server finds espeak-ng's data folder** because the
  release puts the built `espeak-ng-data` next to the server, which
  points espeak-ng at it on start with `ESPEAK_DATA_PATH`. The espeak-ng
  1.52.0 source archive ships with each release, as GPLv3 asks. See
  [licensing and hardware](../licensing-and-hardware.md#speech-models-and-voices).
- **Set-up offers sherpa-onnx's Kokoro export** (Apache-2.0), since its
  voices file and token list are plain to read. The name of the node
  that holds the durations differs between exports, so it is kept with
  each offered voice.

## Starting point from the earlier voice assistant

**One interface for every provider.** A provider takes a stream of
clauses and returns a stream of audio, each piece marked with the clause
it belongs to.

**Speaking early.** The answer is cut into clauses while the AI model is
still writing, and each clause is sent to the voice at once. Speech starts
before the answer is complete.

**Interruption.** When the person talks over the assistant, speech stops.
The conversation history keeps the clauses that were played to the end,
and the cut clause up to the last word that was played. The words are
found with word timings: a voice's own, or the estimate described above
when a voice gives none. A clause the voice is still making when the
person interrupts has no word timings yet, since a voice gives them with
the clause's last piece. The history keeps nothing of that clause for
now. Keeping its already-played words can follow later.

**Providers.**

| Provider | Kind | Notes |
|---|---|---|
| Piper, through sherpa-onnx | Local | Many voices, with differing licences |
| Kokoro, through sherpa-onnx | Local | Apache-2.0 |
| Cartesia | Cloud | Optional |
| ElevenLabs | Cloud | Optional |

In this project Piper and Kokoro run with `ort`, not through
sherpa-onnx. See [Local voices](#local-voices).

**Sharing.** Assistants with the same voice share one voice engine.

**The voice catalogue and the download.** The catalogue starts with the
Piper voice ljspeech and the Kokoro voices. The catalogue and the download
of a voice, with progress, are built by the package "Speech engines in the
server". The voice and model selector of the admin panel shows what the
server reports. Until that package is merged, the server's list message
`speech.list_voices` answers with an empty list, a preview is refused
because no speech engine is loaded, and the selector's download control
stays hidden. Nothing is added to the server's voice list in the
meantime: on a real server the selector shows no voices, and an
assistant's voice cannot be changed there until that package is merged. See
[the admin panel](../clients/web-admin.md).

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
  wheel fails on Piper voices. Upstream has no plans to return timings
  from text to speech.
- Measured on 2 December 2026 on the x86 development machine: the route
  of espeak-ng phonemes, then ONNX Runtime on the changed ljspeech voice,
  gives audio, a duration for each phoneme, a start time for each word and
  tag times, for all 6 test clauses. With the voice's random noise off,
  the audio matches sherpa-onnx 1.13.8's (largest sample
  difference 2e-5).
- A separate, small check in Rust, not the whole path: `ort` 2.0.0-rc.15 (MIT or Apache-2.0) loads the
  changed voice and returns audio and durations that add up to exactly
  the audio's length, in 236 ms for 3.4 s of audio on one thread.
- sherpa-onnx 2.0.3 together with `ort` on its defaults links but fails at
  run time ("requested API version [31] is not available"). `ort` without
  default features, with its `api-28` feature and `ORT_LIB_PATH` pointing
  at sherpa-onnx's static `libonnxruntime.a`, works.
- Kokoro gives one duration for each token, 600 samples (25 ms at 24 kHz)
  a frame, at the node `/encoder/Clip_output_0`. Piper's node is
  `/Ceil_output_0`, 256 samples a frame.
- Licences: `ort` MIT or Apache-2.0, ONNX Runtime MIT, espeak-ng and its
  data GPL-3.0-or-later (fits; the sources must ship), sherpa-onnx
  Apache-2.0.

Assumed, needing a build to confirm:

- The default voice is fast enough on a small ARM box. It can change when
  measured.
- Local voices are fast enough on a low-power ARM box.
- espeak-ng builds, and `ort` links to sherpa-onnx's ONNX Runtime, on
  ARM64. Nothing was run on ARM64.
- Kokoro takes at most 510 tokens at a time. This is reported, not
  checked. See [Local voices](#local-voices).
- Kokoro sounds the same with espeak-ng's phonemes as with misaki. It was
  not compared by ear.

## Later

- **Designing a voice:** an admin describes a voice in words, and an
  assistant gets it. ElevenLabs offers this.
- **Sound effects** made by ElevenLabs, for timers and stories.

Each is a piece of work of its own.

## Open questions

None at the moment. A reading is under "To confirm" in
[the open questions](../../../open-questions.md#cloud-voices-and-live-transcription).
