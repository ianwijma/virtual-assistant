# Voice enrolment screens

The screens where a person records their voice and deletes it, in the
desktop app and the phone app. Part of [the visual design](README.md).
What enrolling does is in
[speaker identification](../technical/voice/speaker-identification.md).

Status: agreed.

## Design

The eighteen screens are on
[the voice enrolment page](components/screens/voice-enrolment.html), each
for the phone app and the desktop app, with a note for whoever builds it.
The recording step in motion is on
[its film page](components/motion/voice-enrolment.html).

### Where it is

- **The page "Your voice" is in the Voice group of the settings,** in both
  apps.
- **The app's first set-up has a step for it,** which a person can skip
  with "Not now". It is the last pane, after the device's name, room and
  microphone, on a person's own phone or computer. It is left out when
  the server already has their voice.
- **Start in the set-up records there.** The dots on top stay, and the
  app opens after it.
- **A small card in the assistant's area offers it** while no voice is
  recorded. A cross closes the card, and it does not come back on that
  device. The page in the settings stays.

### Recording

- **The assistant is on the screen while a person records.** Its figure
  listens and reacts to the voice. The phrase to say is its caption, on a
  card under it, with the live sound level and a dot for each recording
  below. This is "C. With the assistant" on
  [the voice enrolment board](examples/voice-enrolment-board.html).
- **One Start begins everything.** Each recording ends by itself when the
  person stops speaking: its dot fills, the assistant nods, and the next
  one begins. A Pause button stops
  it, and offers Continue, Start again and Stop.
- **The sentences come first,** then the wake words, one assistant after
  the other.
- **While the sentences are read the figure is the assistant whose wake
  word comes next.** There is one figure on the screen at a time.
- **A single recording cannot be done again.** A person who wants that
  starts the whole recording again.
- **Recordings that are too quiet are named at the end,** in a list,
  before anything is sent. The person starts again or sends them anyway.
- **Leaving halfway asks first:** "Stop recording? Nothing is kept." The
  recordings are then thrown away.
- **When the voice is not saved the page says why,** and Try again sends
  the same recordings. They are kept only while the page is open. When
  the wake words changed meanwhile, the app takes the new list and records
  what is missing, or starts again.
- **In the desktop app the microphone is chosen on the recording page.**
  It is the same setting as in Sound. The phone uses the system's
  microphone.
- **The last screen makes a plain promise:** "Juno knows your voice now"
  and "On shared devices, your assistants can now recognise you."

### A voice that is recorded

- **The page shows since when it is recorded,** with Record again and
  Delete my voice.
- **Recording again keeps the old voice until the new one is saved,** and
  the page says so.
- **A wake word that is added later is recorded alone:** its five
  recordings, and nothing else.
- **Deleting asks one question,** in a sheet with Delete in the danger
  colour and Keep. No word is typed. The first page then says "Your voice
  is deleted."

The options that were weighed are on
[the second voice enrolment board](examples/voice-enrolment-board-2.html).

## Open questions

- The desktop page has a microphone picker, "the same setting as in
  Sound", but the desktop app has no microphone setting; it always uses
  the system's default microphone.
  Suggested answer: the first build leaves the picker out and uses the
  system's microphone, as the phone does. The setting is added to Sound
  later, in a small pull request of the desktop voice folders, and then
  shown on the recording page too.
- Where does the app keep that the card in the assistant's area was
  closed on that device?
  Suggested answer: in the app's own database, a new table `closed_cards`
  with a row for each card closed on the device: `card_name` (text, the
  key, for example `voice_enrolment`) and `closed_at` (time). Added with
  its own migration in a small pull request.
- What do the page, the set-up step and "Record again" say when the
  person uses several assistants? The drawn texts name one ("Teach Juno
  your voice", "say “Hey Juno” five times. About 40 seconds").
  Suggested answer: the title names the assistant of the first wake word
  in the list; the sentence names every wake word, "then say “Hey Juno”
  and “Hey Bo” five times each"; the time adds 15 seconds for each
  further wake word.
