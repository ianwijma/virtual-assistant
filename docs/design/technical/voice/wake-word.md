# Wake word

Detecting the word that summons an assistant. Part of
[the voice design](README.md).

Status: draft. There is no wake word model for now: the wake word is looked for in a transcript.

## Design

- **The wake words belong to the assistant.** Each assistant has a list
  of them, such as "Hey Jeff", and the list comes with the assistant to
  every device. The server sends them in `assistants.assigned`, as
  `wake_phrases` on each assistant: each phrase with its spellings, the
  phrase as typed first, then its other spellings. See
  [protocol](../server/protocol.md). The household chooses the words
  and types them in; any word can be used. They are stored with the
  assistant in the database, with its voice and its character. The
  default assistant starts with one phrase, "Hey" plus its name, such as
  "Hey Jeff", following the name chosen in set-up
  ([assistants](assistants.md)). The line in the server's connection
  code that fills `wake_phrases` from the assistant record belongs to
  the "Assistant voice and character" pull request, because it needs
  that package's store; the pull request of the contract sends an empty
  list. When an assistant's wake phrases change, the server sends
  `assistants.assigned` again to the connected devices of that
  assistant. The package that adds the update, Admin backend, builds
  it.
- **The list can hold other spellings of the same word,** for when an
  accent makes the usual one fail. When an admin adds a phrase, the server
  says it with the household's voice and listens to itself: what it heard,
  and would not react to, is offered as another spelling.
- **The phrase is matched on how it sounds,** not on its letters. A small
  model writes a name it does not know as words that sound like it, such
  as "a cheese" or "h. e. s." for "hey cheese". See
  [matching on sound](#matching-on-sound).
- **People can record themselves saying the wake words.** The
  recordings, with a few sentences the person reads, are used to
  recognise who is speaking. They are not needed to make a
  wake word work. See
  [speaker identification](speaker-identification.md).
- **For now there is no wake word model.** A small, fast speech-to-text
  model runs on the audio, and the wake word is looked for in its text.
  This model may be a different one from the model that transcribes
  requests, chosen for speed over accuracy.
- **Within one turn of speech, each wake word wakes at most once.** A
  turn lasts until the person pauses. Speech to text revises its text
  while a person talks and gives no word timing, so a revision cannot be
  told from a repeat. Saying the same wake word twice without a pause
  counts as one wake. Two different wake words in one turn each still
  wake. This is kept per assistant: two phrases of one assistant, both
  said in one turn, wake it once.
- **The wake word part is modular,** so that a detector can replace the
  transcript route later. **The detector planned for later is the keyword
  spotting of sherpa-onnx, with a model the project trains itself.** A
  wake word is given to it as text and needs no training. Its published
  English model was trained on data that is for non-commercial use. The
  project trains that small model itself, on data that allows commercial
  use, before it is shipped. The research after the first release checks
  the licence of the published weights against the rule. The detector
  itself needs no training per person or per room.
- **A device can override it.** A device can use a different wake word for
  an assistant. This is expected to be rare, so the setting sits in an
  advanced section.
- **Listening for a wake word is a setting of the device.** It is switched
  on for a device, and that device then listens for the wake words of the
  [assistants](assistants.md) assigned to it.
- A device with its own settings screen, such as the desktop client, sets
  this itself. A device without one, such as a tablet in kiosk mode, is set
  in the [admin panel](../clients/web-admin.md).
- **How sensitive detection is, is set on the Speech page** of the admin
  panel, with the provider, language and voice and a test of each. It is
  set for each device, since rooms differ, with a household default.
  The household default is 0.8 until a test in a real room: the stored
  value is the lowest match score that wakes, from 0 to 1. The page's
  slider shows sensitivity, so higher wakes more easily: the stored
  threshold is one minus the slider's value. A line under it says how
  alike it has to sound, the number the summoning log calls needed. See
  [speech to text](speech-to-text.md) and
  [text to speech](text-to-speech.md).
- **A household device shows no hint of the wake word** on its idle
  screen, since a device can have several assistants with a wake word
  each. See [household tablet](../clients/household-tablet.md).
- Detection is the first step of [summoning](summoning.md).
- Where detection runs depends on the device:

| Device | Where the wake word is detected |
|---|---|
| Web app in a browser | On the server. While listening is switched on, the page streams its microphone, so it stays small. On a household page it is on at first (decision 2749). This costs server processing per device. The web app does not listen while the page is not visible, so the page hears the wake word only while it is shown |
| Android tablet or phone | On the device. The app can keep listening with the screen off |
| iPad or iPhone | On the server, as for every web app (decision 2629) |
| Desktop client | On the server. While listening is switched on, the desktop streams its microphone to the server |

## Matching on sound

- espeak-ng gives the sounds of the heard words and of the phrase. The
  score is 1 for the same sounds. Sounds that are made alike, such as "ch"
  and "j", or "s" and "z", cost little; others cost more.
- **At the start of a sentence the score counts as it is.** Elsewhere a
  difference weighs three times as much: in "pass me a cheese" nobody is
  called.
- When two assistants have names that sound the same, the one that is
  written most like it is taken.
- **A short piece of sound gets one second of silence after it** before the
  local speech model reads it. Without it the model often wrote nothing
  for a lone wake word.

Measured on 27 December 2026 with generated voices: 28 English and 4 Dutch
ones, six names ("Cheese", "Jeff", "Juno", "Bartholomew", "Henk", "Noor"),
the local Moonshine model and a sensitivity of 0.8. "Noise" is at 10 dB.

| How often the wake word was heard | Before | Now |
|---|---|---|
| Alone, quiet | 32% | 69% |
| With a question after it, quiet | 56% | 82% |
| In the middle of what is said, quiet | 58% | 78% |
| Alone, noise | 8% | 28% |
| With a question after it, noise | 17% | 31% |
| In the middle of what is said, noise | 18% | 26% |

| How often ordinary talk woke "Hey Cheese" | Before | Now |
|---|---|---|
| 200,000 everyday sentences | 7 | 16 |
| 640 sentences made to be hard, such as "Hey, keys are on the counter" | 45 | 71 |

For the other names it was 0 to 7 of the 200,000. Noise stays hard for the
small model: only another model helps there. Real voices in a real room
were not measured.

## Why it did not react

- **The summoning log holds a score for each wake word and each voice that
  was compared:** how close it was and how close it had to be, in
  hundredths. An admin reads it in the admin panel, under Logs, Summoning.
- **What nearly sounded like a wake word on an idle device is logged too**
  (decision 2359), with the few words that were compared: a score of at
  most 15 hundredths below the sensitivity, and never below 50. At most
  six words are kept. What was said around them and the sound never are.
- **The words are removed after 30 days,** and not shown after that, also
  when the clean-up is late. The score stays as long as its
  row in the log. The table is `summoning_decision_scores`.

## Verified and assumed

Verified from documentation on 29 and 30 November 2026: the best open
detector that takes any typed word, sherpa-onnx keyword spotting, has an
English model trained on GigaSpeech, whose terms are for non-commercial
research. The ready-made models of openWakeWord are under a
non-commercial licence themselves, so they cannot ship in hardware that
is sold. For the sherpa-onnx model the plan is to train our own; the
licence of the published weights is checked in the later research.

Verified from documentation and source code on 30 November 2026:

- The ready-made models of openWakeWord are under CC BY-NC-SA and cannot
  be shipped. See
  <https://github.com/dscripka/openWakeWord>.
- microWakeWord is under the Apache-2.0 licence but needs a second
  runtime, TensorFlow Lite. See
  <https://github.com/kahrendt/microWakeWord>.
- The keyword spotting of sherpa-onnx takes a wake word as text. The
  GigaSpeech data set is for non-commercial research. See
  <https://k2-fsa.github.io/sherpa/onnx/kws/index.html>,
  <https://huggingface.co/datasets/speechcolab/gigaspeech>.

From the earlier voice assistant:

- It has no wake-word detector. It transcribes all audio and matches the
  text, which misses and misfires when a word is misheard.
- A trial of a small sherpa-onnx detector missed 21% of wakes, with
  synthetic voices on a desktop processor. It was never tried on small
  hardware.

Assumed, needing a build to confirm:

- A small, fast model finds the wake word often enough, and the
  transcript route stays under one false wake per device per day.
- Detection on the server scales to several devices on a low-power ARM
  box. Measured on 30 December 2026: a server held to 2 ARM cores and 4 GB
  heard 8 household pages, and used 22% of the two cores while people
  talked. Those cores are those of a data centre. A small board was not
  measured. See [listening pages](../../../reference/listening-pages.md).

## Training a device

A person can train one device on their own voice. From the phone app,
they choose the device, stand in several places in the room, and say the
wake words. This helps where a device does not pick a person up well.
The keyword detector planned for later does not use this training.

## Measuring wakes

- A false wake is a wake after which nothing was said, or which the
  person cancelled. [Summoning](summoning.md) logs each one in the
  summoning log with the reason `false_wake`. A cancelled wake is
  recorded so once the summoning design has a cancel event. The count
  per device is worked out from that log by a query in the summoning
  module. Nothing else keeps a count. A false wake counts at the time it
  is logged, a few seconds after the wake itself.
- A follow-up window that ends with nothing said, after a request that
  succeeded, in silence or after sound that held no words, is not a false
  wake. The summoning log gives it the reason "follow_up_timed_out", and
  it is not counted.
- A missed wake cannot be seen by the system. A person reports one with
  "that should have woken you" in [feedback](../server/feedback.md).
- The target is less than one false wake per device per day.

## Open questions

- Which small model finds the wake word in a stream, after the first
  release, and is its licence fit for hardware that is sold? The first
  release finds the wake word in a transcript, so this is not needed
  before it. The keyword spotting of sherpa-onnx, with a model the
  project trains itself, is the plan. This is research. The research
  also checks the licence of the published model's weights against the
  rule that the weights decide, in
  [licensing and hardware](../licensing-and-hardware.md#speech-models-and-voices):
  if it is fit, the project may not need to train its own.
- Which default wake word sensitivity replaces the interim one after a
  test in a real room? Until then it is 0.8. Set during the build, after
  that test.
- Where does a person train a device on their voice? The design has it in
  the phone app only (decision 191). (from feedback 77)
  Suggested answer: on the device itself too.
