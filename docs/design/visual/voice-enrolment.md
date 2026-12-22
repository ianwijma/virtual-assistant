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

### With several assistants

- **Each wake word is named** (decision 1944). The title of the page, the
  set-up step and "Record again" names the assistant of the first wake
  word in the list. The sentence names every wake word: "then say “Hey
  Juno” and “Hey Bo” five times each". The time adds 15 seconds for each
  further wake word.

### The microphone on the desktop

- **The desktop app has a microphone setting in Sound** (decision 1943).
  The recording page shows the same setting as its picker. Until a microphone is chosen the system's default is used.
- The chosen microphone is a fact of one machine, so the desktop app
  keeps it in its own database, not on the server: the table
  `chosen_microphones`, with at most one row, holding `microphone_name`
  (the input's name as the desktop lists it) and `chosen_at`. No row
  means the system's default. It is not in the settings catalogue, and
  the admin panel does not show it.

### Where a closed card is kept

- The app keeps that the card was closed in its own database, in the
  table `closed_cards`: a row for each card closed on the device, with
  `card_name` (the key, for example `voice_enrolment`) and `closed_at`.

## Open questions

1. How does the page "Your voice" lead to screen 15 ("Juno has a new
   wake word")? The board says it is reached "from the page of screen
   14", but draws no row or button for it.
   Suggested answer: while a voice is recorded and a wake word is still
   to record, the page "Your voice" shows screen 15 in place of screen 14.
   Once that wake word is recorded, the page shows screen 14 again.
2. What does screen 15 say when more than one wake word is new? Only one
   new wake word is drawn.
   Suggested answer: as decision 1944: the title names the assistant of
   the first new wake word, the sentence names every new wake word ("Say
   “Okay Juno” and “Hey Bo” five times each."), and the time is 15
   seconds for each new wake word.
3. Is there a card in the assistant's area for a new wake word? The
   board names "a card of screen 3's kind" for it, but draws only the
   card for a voice that is not recorded.
   Suggested answer: not now. Only the page "Your voice" leads to screen
   15; the card of screen 3 shows only while no voice is recorded.
4. What does screen 10 say when only one recording is very quiet? Only
   "2 recordings are very quiet" is drawn.
   Suggested answer: "1 recording is very quiet", with the same sentence
   under it and "The other 9 recordings are fine."
5. What does screen 4 show for the reason that is not drawn for an app:
   "microphone not found" on the phone, or "not allowed" on the desktop?
   Suggested answer: each app shows the screen 4 drawn for it, whatever
   the reason: the phone "Allow the microphone", the desktop "Connect a
   microphone".
