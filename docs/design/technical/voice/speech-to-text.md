# Speech to text

Turning what a person says into words. Part of
[the voice design](README.md).

Status: draft. The starting point is taken from the earlier voice
assistant, where this part works. It is to be confirmed in Rust.

## Design

- Providers are modular and configurable: local models and cloud ones
  behind one interface, chosen on the Speech page of the
  [admin panel](../clients/web-admin.md), which also holds the language,
  the voice, the wake word sensitivity and a test of each. The Speech
  page sets the provider of each side, speech to text and text to
  speech, and the household's default language and voice. An assistant's own language and voice win.
- A local model must be enough for the system to work.
- **The default model is downloaded when the server is first set up,**
  not bundled in the package. See
  [licensing and hardware](../licensing-and-hardware.md#speech-models-and-voices).
- **The default is Moonshine** (MIT), a small local model, run through
  the sherpa-onnx 2 library (Apache-2.0), which has a Rust crate. A small
  footprint makes the system easy to adopt, even if accuracy is modest.
  One model transcribes a finished request, once the person has finished
  their turn; the pauses that end a turn are found by voice activity
  detection. Finding the wake word uses a different, small and fast model
  (see below).
- **A long turn is read in pieces of at most 20 seconds,** cut at a short
  pause, or at the quietest place when there is none. The person's turn
  goes on, and its text is that of all pieces. The memory of the
  recogniser grows with the square of the length and is not given back:
  measured, 20 seconds took about 200 MB and 2 minutes 4 GB. In pieces, 2
  minutes take about 60 MB.
- **The words are not shown while a person speaks.** Only the final text
  of a turn is shown, since words that still change would confuse.
- **Set-up suggests better ones:** Parakeet-TDT 0.6B v3 (CC-BY-4.0, needs
  attribution) for bigger machines, then the cloud options. Whisper is
  allowed (MIT) but does not stream.
- The first cloud provider is Deepgram.
- **Deepgram writes down a turn with Nova-3** on its streaming endpoint,
  with interim results and its voice activity messages. The model is a
  setting, with Nova-3 as default. Deepgram's pause setting
  (`endpointing`) is the early end of turn. The end of turn follows when
  no new words come in the rest of the end-of-turn pause, counted on the
  audio sent. New words after an early end give "turn resumed". Deepgram
  Flux, which reports these turn events itself, is not used for now.
- English first, built so that other languages can be added.
- **Transcribing a request runs on the server only, for now.** Devices
  send the audio of a request to the server. Running it on capable devices
  can be added later, and the design must not rule that out.
- A small, fast model also looks for the wake word in a transcript, for
  now. It may differ from the model that transcribes requests. On Android
  it runs on the device; the desktop and a browser stream their audio to
  the server. See [wake-word.md](wake-word.md).

## Cloud transcription

- **An admin can choose ElevenLabs, Deepgram, Moonshine or Parakeet.**
  ElevenLabs writes down with Scribe v3 Live, while the person speaks.
- **Only what is said to an assistant leaves the house.** A desktop sends
  the server all it hears, to find the wake word. The server finds it with
  its own model, and only then does sound go to the company: the request
  with the wake word in it, and what follows in that conversation. In a
  call, and while a push-to-talk key is held, it goes there from the start.
  This holds for every cloud company.
- **The server's own model hears everything all the same.** It finds the
  wake word, "stop" and the end of a turn, and gives the text that counts
  when the company fails. The company only writes down a turn that is for an
  assistant.
- **A request with the wake word is sent when it is finished,** as only
  then it is known to be one. In an open conversation, in a call and while
  the key is held the sound goes along while the person speaks. Measured
  on 28 and 29 December 2026 on the development machine, with sentences of
  2 to 4 seconds, from the end of the sound to the text, connecting
  included:

  | | Sent when finished | Sent while speaking |
  |---|---|---|
  | ElevenLabs Scribe v3 Live | 0.6 to 1.1 s | about 0.6 s |
  | Deepgram Nova-3 | 0.9 to 1.9 s | 1.1 to 1.7 s |

  A line that is open already gives its text after 0.2 seconds at
  ElevenLabs and 0.4 at Deepgram. Connecting takes 0.3 to 0.9 seconds, and
  Deepgram reads what was said meanwhile hardly faster than it was spoken,
  so a short sentence there gains little.

- **The Speech page says so** under the choice, as with a cloud voice.
- **When the company cannot write it down, the server's own model does,**
  from the same sound, so nothing has to be said again.
  A company that failed is left alone for a minute, unless its key
  changes. A text has to be there 2.5 seconds after the end of the sound,
  and a tenth of the length of the sound later. Measured on 29 December
  2026, the companies took up to 1.0 seconds for 2 seconds of sound, 2.0
  for 15 and 3.2 for 30. Speech of more than 30 seconds goes to no
  company.
- **The loop goes on hearing while it waits for the company's text.** What
  is said meanwhile is the next request. "Stop" ends the wait: the request
  starts with the server's own text and is stopped at once, so the
  conversation shows it. Words said with the push-to-talk key held replace
  the request that waits.
- **Each turn of a held key falls back by itself.** When one of them cannot
  be written down, the server's own text of that turn is used, and the
  company's text of the others.
- **The sound of a refused voice goes to no company.**
- **The choice is read for each request,** so a switch to the server's own
  model counts at once, also in a conversation that is going on.
- **Word hints are sent along** to ElevenLabs: the names of the
  household's people and its assistants, so that they are written well.

## Parakeet on the server

- **Parakeet writes down what is said to an assistant,** as a cloud company
  does, and nothing leaves the house. Moonshine hears everything all the
  same, and its text counts when Parakeet is not ready or not in time.
- **It is downloaded only when it is chosen.** After the choice is saved,
  the Speech page offers the download: 488 MB, 656 MB on the disk, and 1.15
  GB for a moment while it is unpacked. A server with another choice does
  not need it. The files stay on the disk when another model is chosen
  later.
- **It is in memory only while it is chosen.** It takes about 1.2 GB. With
  less than 1.5 GB of free memory it is not loaded, as the system could end
  the whole server. The Speech page says why, and its test does too.
- **It reads a turn when it is finished,** as a whole, with at most four
  processor threads, and one turn at a time. Measured on 29 December 2026
  on the development machine: 0.08 seconds for 2 seconds of sound, 0.2 for 6
  and 1.0 for 30. Loading takes 1.3 seconds. The small machine of CI, busy
  with other tests, took 0.6 seconds for 2, 1.4 for 6, and more than the 5.5
  it may take for 30. It was not measured on a small server.
- **When it is too slow it rests for a minute,** as a company that failed
  does, and Moonshine's text counts. It has the time a company has.
- **Sound shorter than 0.1 seconds never reaches it,** as less than 0.01
  ends the whole server. No silence is added to short sound, as Moonshine
  needs: with a second of it Parakeet wrote nothing for 8 of 14 short
  pieces of speech, and without it for 2.
- **Speech of more than 30 seconds is always written down by Moonshine.**
- **The model finds the language by itself.** It knows 25 European
  languages, and the language on the Speech page is not given to it.

## The tests on the Speech page

- **Both listen to the admin.** Test turns into Stop, and the page listens
  through the browser's microphone until Stop is pressed, for 8 seconds at
  most. The sound goes to the server and is not kept. Leaving the page or
  losing the connection closes the microphone, and nothing is sent.
- **Speech to text** shows all that was heard. It tests the chosen model:
  when that is a cloud one, the sound goes to that company, and the page
  says so before the recording starts.
- **The wake word** test says whether it woke, the wake word that came
  closest and how alike it was, with the sensitivity on the page, saved or
  not. It looks at the wake words of every assistant. It uses the server's
  own model, as finding the wake word does, and never the cloud.

## Starting point from the earlier voice assistant

**One interface for every provider.** A provider takes a stream of audio
and returns a stream of events:

| Event | Meaning |
|---|---|
| Speech started | The person began to talk |
| Interim | The words so far, which may still change. A provider may leave it out, and no client shows it |
| Early end of turn | A short silence: the person has probably finished |
| Turn resumed | The person kept talking after all |
| End of turn | The person has finished |

**Answering early.** At the early end of turn (about 250 ms of silence)
the assistant starts preparing an answer. Only tools that read, and change
nothing, may run at that point. At the real end of turn (about 600 ms) the
prepared answer is used if the words are unchanged, and thrown away if the
person kept talking, or if the person recognised at the end of the turn
is not the person assumed at the early end. In the earlier project's offline benchmark this cut
the time from end of turn to first sound from about 510 ms to about
310 ms.

**Providers.**

| Provider | Kind | Notes |
|---|---|---|
| sherpa-onnx | Local | Runs several models. It has a Rust interface and runs on Android and iOS |
| Deepgram | Cloud | Optional |

**Local models used there.**

| Model | Licence | Notes |
|---|---|---|
| Moonshine | MIT | The default |
| Parakeet-TDT 0.6B v3 | CC-BY-4.0, needs attribution | Suggested for bigger machines |
| Parakeet-TDT 0.6B v2 | CC-BY-4.0, needs attribution | Used in the earlier project |
| Whisper turbo | MIT | |
| Zipformer | Apache-2.0 | |
| Nemotron | NVIDIA's open model licence | Not checked; its archive carries no licence file |

Silero (MIT) detects when someone is speaking.

**Sharing.** Assistants with the same hearing settings share one
recogniser, so several assistants do not multiply the cost.

## Verified and assumed

Verified in the earlier project's code:

- The interface, the events and the answering-early behaviour.

From its documents only:

- The timings and the benchmark numbers. They were measured with recorded
  audio and a simulated AI model, never with a real microphone.
- Word error rates of 13% to 34% on phone-like audio.

Verified from documentation and source code on 30 November 2026:

- sherpa-onnx runs Moonshine and Moonshine v2 only through its offline
  recogniser. See
  <https://github.com/k2-fsa/sherpa-onnx/tree/master/sherpa-onnx/csrc>.
- Moonshine's own streaming models are under the MIT licence for
  English, but need Moonshine's own library. Its older models for
  languages other than English are under a non-commercial licence. See
  <https://github.com/moonshine-ai/moonshine/blob/main/docs/models/available-models.md>.

Assumed, needing a build to confirm:

- The default model is fast enough on a small ARM box. It can change when
  measured.
- The same models run fast enough through sherpa-onnx's Rust interface on
  a low-power ARM box.

## Settings

The timings and thresholds of this part are settings of an assistant,
with defaults. See [assistants](assistants.md).

## Open questions

- Which Parakeet models can an admin choose from? It is first checked which
  ones can be run. (from feedback 85)
