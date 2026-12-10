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
| [reply-tags.md](reply-tags.md) | Metadata in a reply: character expressions, and staying awake for an answer |
| [character-control.md](character-control.md) | How the character is controlled: by the AI model, the voice and the system |

## Rules for voice

- **Providers are modular and configurable.** Each speech job (wake word,
  speech to text, text to speech) has local models and cloud ones behind
  one interface, chosen in settings.
- **Local must be enough.** The system works fully with on-box models.
- **English first,** built so that other languages can be added.
- **Voice devices** are tablets in kiosk mode, the phone app and the
  desktop client. The voice page, a browser as a voice device, comes
  after the first release. See [clients](../clients/README.md).
- **Licences matter.** Every model and voice must allow use in hardware
  that is sold. See
  [licensing and hardware](../licensing-and-hardware.md).
- **The first release has a gap.** Without the voice page, a guest who
  has only a browser cannot talk to an assistant by voice. The first
  release accepts this gap and says so, since the voice page comes after
  it.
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
- **Audio format:** 16 kHz, one channel, 16-bit, in 20 ms frames, sent as
  binary messages on the device's connection. A binary message carries
  only the samples, little-endian 16-bit, one 20 ms frame, with no
  header. A device sends one microphone stream, and the server tells
  clauses of speech apart by counting samples against the playback
  position the device reports (see
  [the protocol](../server/protocol.md#playback-position-and-stopping-speech)),
  so speech needs no clause number.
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
- **Android's own echo cancellation is an option per device,** since its
  quality depends on the maker.
- **While the device speaks, "stop" needs a stricter match,** and text
  that matches the reply being spoken is ignored.

- **The echo test uses synthesised speech in place of recordings:** one
  voice as the answer the device plays and a second voice saying "stop".
  Recordings are not kept in the repository.

Assumed, needing a measurement on a tablet: that this hears "stop" while
the device speaks.

## A timeline of every request

Every request has a timeline that shows how long each step took: when
the person started and stopped speaking, when each call to a provider or
a tool was made and when its answer came back, how long a cloud voice
took to arrive, and when the first sound was played. It is shown per
request in the [admin panel](../clients/web-admin.md), as in the earlier
voice assistant. It records timings, and does not need to record what was
said. It is how latency is understood and improved.

Each request's timeline is stored in the database, with its steps, so
that the admin panel's timeline view can show it.

A stored timeline records the device and the person the request came
from, so the Admin pages: logs can filter on them. The tables are keyed by
`request_timeline_id`, and the building thread chooses their columns.

Stored timelines are kept for a limited time, by age: a timeline older
than a set number of days is deleted. The number of days is 30.

Reading: stored request timelines are deleted after 30 days. This is
listed under "To confirm" in [open questions](../../../open-questions.md#to-confirm).

## Speed targets

These are targets to tune against, not gates.

| From the end of the person's speech to the first sound of the answer | Target |
|---|---|
| With cloud speech and a cloud model | 1.5 seconds |
| With local speech and a local model on low-power hardware | 3 seconds |

## Open questions

- While the device speaks, "stop" needs a stricter match, and text that
  matches the reply being spoken is ignored (decision 723). How strict
  is that match, and which package builds it? The Echo cancelling
  package built only the canceller in `crates/voice/src/echo`; the match
  works on recognised text, which is the voice loop's part.
- Where does the wake word check happen? The voice loop turns speech into
  text, and the summoner decides whether a wake word was said, but no
  code joins the two.
  Suggested answer: a small wrapper in the server start-up code checks
  each heard text for the device's wake phrases before the loop passes it
  to the assistant. If there is no wake word and no conversation is open,
  the text is dropped. Side effect: speech that is only overheard still
  shows "thinking" for a moment.
- How does a spoken turn reach the conversation? The voice loop needs an
  assistant that answers with text pieces as they come, but the
  conversations part only has the typed turn.
  Suggested answer: the conversations part gets a spoken turn that streams
  the answer in text pieces, added in a small pull request of its own to
  the folder of the Conversations package. The voice adapter that calls it
  is written in the server start-up code.
- Who builds the real speaker matcher (CAM++) and the real speech gate for
  the running server? Until then the server runs only with fakes.
  Suggested answer: the package "Speech engines in the server" builds them
  and hands them to the voice start-up code, next to the speech to text
  and text to speech engines.
