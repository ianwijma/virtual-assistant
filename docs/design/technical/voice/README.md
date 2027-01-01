# Voice

The overview of everything spoken: assistants, how they are summoned, and
the speech technology underneath. Part of
[the technical design](../README.md).

Status: draft.

## How a spoken request flows

1. A device hears the **wake word**.
2. The server **identifies the speaker**.
3. The server resolves **permissions**: the assistant acts as that person.
4. **Speech to text** turns the request into words.
5. The assistant's **AI provider** answers and may use module tools.
6. **Text to speech** speaks the answer in the assistant's voice, and a
   screen may be shown.

Steps 1 to 3 are [summoning](summoning.md).

## Documents

| Document | Covers |
|---|---|
| [assistants.md](assistants.md) | The assistant: identity, brain, abilities, scope, and talking to it as a call |
| [character.md](character.md) | The look and behaviour of an assistant: its configuration, and what drives it |
| [summoning.md](summoning.md) | The process that decides whether, for whom and where an assistant answers |
| [wake-word.md](wake-word.md) | Detecting the wake word |
| [speaker-identification.md](speaker-identification.md) | Working out who is speaking |
| [speech-to-text.md](speech-to-text.md) | Turning speech into words |
| [text-to-speech.md](text-to-speech.md) | Speaking an answer |
| [voice-cloning.md](voice-cloning.md) | A proposal: making a voice from recordings at ElevenLabs or Cartesia, and the split of the Speech page into Listening and Talking |
| [reply-tags.md](reply-tags.md) | Metadata in a reply: character expressions, and staying awake for an answer |
| [character-control.md](character-control.md) | How the character is controlled: by the AI model, the voice and the system |

## Rules for voice

- **Providers are modular and configurable.** Each speech job (wake word,
  speech to text, text to speech) has local models and cloud ones behind
  one interface, chosen in settings.
- **Local must be enough.** The system works fully with on-box models.
- **English first,** built so that other languages can be added.
- **Voice devices** are tablets in kiosk mode, the phone app, the
  desktop client and the web app in a browser. See [clients](../clients/README.md).
- **Licences matter.** Every model and voice must allow use in hardware
  that is sold. See
  [licensing and hardware](../licensing-and-hardware.md).
- **A browser needs the household's certificate to talk.** Without it a
  person can type only. See
  [web app](../clients/web-voice.md#the-certificate).
- **A screen is optional.** A device with a screen can also show the
  answer. A device without one gets it by voice. See [A2UI](../a2ui.md).

## Starting point from the earlier voice assistant

Summoning is designed fresh, but the speech pipeline of the earlier
project works and is the starting point here. The detail is in
[speech-to-text.md](speech-to-text.md) and
[text-to-speech.md](text-to-speech.md).

- **Local speech stack:** sherpa-onnx 2, for speech to text, finding
  speech, the speaker match and the wake word. It has a Rust interface and
  runs on Android and iOS. The local voices (Piper, Kokoro) are run
  directly with `ort`, with espeak-ng making the phonemes, so that their
  timings can be read. See [text to speech](text-to-speech.md#local-voices).
- **Audio format:** 16 kHz from the microphone and 24 kHz for the
  assistant's speech, one channel, 16-bit, in 20 ms frames, sent as
  binary messages on the device's connection. A binary message carries
  only the samples, little-endian 16-bit, one 20 ms frame, with no
  header. A device sends one microphone stream, and the server tells
  clauses of speech apart by counting samples against the playback
  position the device reports (see
  [the protocol](../server/protocol.md#playback-position-and-stopping-speech)),
  so speech needs no clause number. A device sends microphone audio only
  once the server has signed the device in on that connection, never
  during set-up before sign-in (decision 1468).
- **Narrow, streaming interfaces:** each provider takes a stream and
  returns a stream, and stops at once when interrupted.
- **Answering early:** the assistant starts preparing an answer at the
  first short silence, and discards it if the person keeps talking.
- **Speaking early:** the answer is spoken clause by clause while it is
  still being written.
- **Interruption:** talking over the assistant stops it, and the history
  keeps only what was heard.
- **A trace of every turn:** timing marks from the end of speech to the
  first sound, so that latency claims rest on numbers.

Not taken over:

- **Echo handling.** The earlier project compares the words it hears with
  the words it just spoke, and a reply that contains the wake word can
  stop itself. Its voice boxes have no echo cancellation. See
  [echo](#echo).
- **Wake by transcription as it was there.** Here the wake word part is
  modular. See [wake-word.md](wake-word.md).

## Verified and assumed

- The earlier project's pipeline was never run with a real microphone,
  speaker or small computer. Its numbers come from recorded audio.

## Echo

- **The shared Rust core cancels the device's own voice** with `sonora`
  (BSD-3-Clause, a Rust port of WebRTC's echo cancellation). It is fed the
  exact audio the device plays, so the same code runs on the desktop, the
  phone and the tablet.
- **Its suppressor opens faster and mutes less above 2 kHz** than
  sonora's default: the gain may rise 30 times per 4 ms block from a
  first step of 0.1, the gain of the 2 kHz band no longer caps the bands
  above it, and the high-band mask is 0.1 and 0.3. With the defaults, a
  word said over the device's voice lost its first 100 to 200 ms, and
  "stop" was not heard. The numbers are in `crates/echo/src/lib.rs`.
- **Android's own echo cancellation is an option per device,** since its
  quality depends on the maker.
- **While the device speaks, "stop" needs a stricter match,** and text
  that matches the reply being spoken is ignored. The match is strict:
  the whole utterance must be exactly a stop word. See
  [the voice loop in the server](#the-voice-loop-in-the-server).

- **The echo test uses synthesised speech in place of recordings:** one
  voice as the answer the device plays and a second voice saying "stop".
  Recordings are not kept in the repository.
- **The joined voice test uses the owner's own recordings.** They stay
  on the development machine, outside the repository, and are found
  through `HEEM_VOICE_RECORDINGS`. See
  [the joined voice test](../../../../apps/server/tests/joined_voice/README.md).

Measured in simulation, with recorded human "stop" clips (Speech
Commands) mixed into the echo of an answer: the stop listener hears the
stop in 58 % of tries (445 of 768; sonora's defaults often miss it, and
hear 211, and 728 with no echo at all, which is 95 %), and in 70 % (270 of
384) from 7 s into the answer, once the canceller has learned the room. It
is 87 % when the person's "stop" is 15 dB louder than the echo at the
microphone. A stop quieter than the echo
is heard least. In a room with a reverberation tail and the Piper voice,
the echo of the first seconds of an answer caused one false pause, before
the canceller had learned the room. Sonora's output before its suppressor
hears more stops but lets the answer through as text and causes false
pauses.

58 % is enough for now. The owner judges it on real hardware at the early
hardware check. Lowering the device's voice, or a trained stop detector,
is considered after that.

## The voice loop in the server

- **The wake word check is inside the voice loop.** Before the loop
  shows any state for heard speech, it asks the summoner whether the
  speech is for the assistant: a wake word was said, or a conversation
  is open. Speech that is only overheard shows no state at all, not even
  "thinking", and is not answered. The server's summoner answers the
  question; the loop reaches it through an interface of its own.
- **"A conversation is open" means a call is on.** Every conversation is
  a call that stays open until the person ends it, and inside it no wake
  word is needed for any request. Outside a call, speech gets through
  without the wake word only right after the wake word (the Listening
  state) and in the follow-up state after a spoken notification.
- **A lone wake word listens for 8 seconds.** After a wake word with
  nothing after it, the device stays Listening for the request. When
  nothing is said within that time, the server's voice start-up ends it
  and the summoner logs a false wake. The time is a setting of the
  assistant, 8 seconds by default. A request begun within that time is
  heard to its end: the wait ends at the listening time or 30 seconds
  after the speech began, whichever is later. See [assistants](assistants.md#settings-of-an-assistant).
- **"Stop" while the device speaks.** While the device speaks, short
  speech is also recognised. It interrupts at once only when the whole
  utterance is exactly a stop word ("stop"); other speech interrupts by
  the interruption numbers as before. Text that matches the reply being
  spoken stays ignored (decision 723). The voice loop does this.
- **Each assistant answers as itself.** On a device with several
  assistants, the assistant whose wake phrase was heard answers with its
  own voice, its own tag offer and its own listening time. The voice
  loop takes the voice and the tag offer for each answer, and the
  server's start-up supplies them for the matched assistant.
- **A spoken turn streams.** The conversations part has a spoken turn
  that answers in text pieces as they come, the way the voice loop
  speaks them. The server's start-up joins the voice loop to it.
- **The real engines come from "Speech engines in the server".** That
  package builds the speech to text, the text to speech, the speaker
  matcher (CAM++) and the speech gate, and hands them to the voice
  start-up. Until then the start-up has an empty slot for them and the
  server answers no speech; tests fill it with fakes.

## A timeline of every request

Every request has a timeline that shows how long each step took: when
the person started and stopped speaking, when each call to a provider or
a tool was made and when its answer came back, how long a cloud voice
took to arrive, and when the first sound was played. It is shown per
request in the [admin panel](../clients/web-admin.md), as in the earlier
voice assistant. It is how latency is understood and improved. It records
timings, and where in the conversation the words are, not the words
themselves. A typed request has a timeline too, with fewer steps.

Each request's timeline is stored in the database, with its steps, so
that the admin panel's timeline view can show it.

A stored timeline records the device and the person the request came
from, so the Admin pages: logs can filter on them. The tables are keyed by
`request_timeline_id`, and the building thread chooses their columns. Two of
them are `request_timeline_conversations`, the entry of the conversation that
holds the words, and `request_timeline_tool_calls`, one row for each use of a
tool with its name, start, end and outcome.

Stored timelines are kept for 1 year, like the other logs. An older one is
deleted with its steps and its screens.

One clean-up removes the old rows of the four logs: the timelines, the
[summoning log](summoning.md), the admin access log and the settings audit
log. It runs every hour, in small steps, so the server goes on answering
after a long time off. A row goes only when it was too old an hour earlier
as well, so nothing goes in the first hour after a start.

A guard makes it unlikely that a wrong clock empties the logs. The
clean-up stores when it last ran with a clock it believed, in the table
`log_clean_up_last_pass`. When the clock is more than 30 days ahead of
that, counting the time that passed since, nothing is deleted until the
server has been on for a day. That gives the clock time to be put right.
The stored time does not move meanwhile, so a fault that comes back is
noticed again. A clock that jumps far ahead during that day starts the day
again. A server that was off for more than 30 days, or that has no
stored time yet, waits a day too.

The guard does not catch everything:

- A clock that stays wrong for more than a day is believed then, and rows
  are deleted too early.
- A clock that is up to 30 days ahead is not noticed, and rows are deleted
  up to 30 days too early. Several jumps of under 30 days add up.
- A server that is never on for a day at a time does not get through the
  wait, and deletes nothing until it is.

## Speed targets

These are targets to tune against, not gates.

| From the end of the person's speech to the first sound of the answer | Target |
|---|---|
| With cloud speech and a cloud model | 1.5 seconds |
| With local speech and a local model on low-power hardware | 3 seconds |

## Open questions

None at the moment.
