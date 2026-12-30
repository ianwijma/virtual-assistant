# Voice enrolment screens

The screens where a person records their voice and deletes it, in the
desktop app, the phone app and a personal web app. Part of [the visual design](README.md).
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

- **The page "Your voice" is in the Voice group of the settings,** in each
  of them.
- **The app's first set-up has a step for it,** which a person can skip
  with "Not now". It is the last step, right after the pane with the
  device's name and room (decision 1957), on a person's own phone,
  computer or web app. The set-up has six dots. It is left out when the server
  already has their voice.
- **The set-up waits up to 2 seconds for the voice's state** (decision
  1958). When none has arrived, the step is left out and the set-up
  finishes. The card in the assistant's area and the page "Your voice"
  still offer it.
- **Start in the set-up records there.** The dots on top stay, and the
  app opens after it. The recording shows the same screens as "Your
  voice", with the desktop's microphone picker and the phone's "Open
  settings" (decision 1964). Stop or leaving a recording returns to the
  voice step (screen 2), where the person can start again or choose "Not
  now" (decision 1959).
- **A small card in the assistant's area offers it** while no voice is
  recorded. A cross closes the card, and it does not come back on that
  device. The page in the settings stays.
- **A card of the same kind offers a new wake word** (decision 1950),
  while a voice is recorded and a wake word is still to record. Its title
  is "Juno has a new wake word" (the assistant's name), with a microphone
  icon, a small primary "Record" button that opens the page "Your voice"
  (screen 15), and a cross that closes it, as the card of screen 3.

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
  When only one is very quiet, the title is "1 recording is very quiet",
  with the same sentence under it and "The other 9 recordings are fine."
  (decision 1951).
- **When no microphone can be used, each app shows the text that fits
  the reason** (decision 1952): "Allow the microphone" when the
  microphone is not allowed, "Connect a microphone" when none is found.
- **The two texts the board does not draw** (decision 1954):
  - Phone, no microphone found: banner "No microphone found." Title
    "Connect a microphone". Text "Plug one in, then try again." Button
    "Try again" (primary).
  - Desktop, not allowed (a locked computer also gives it): banner "Juno
    cannot use the microphone." Title "Allow the microphone". Text "Heem
    is not allowed to use the microphone. Unlock the computer, or allow
    it in its settings, then try again." The microphone picker, then
    "Try again" (primary). There is no "Open settings": the desktop has
    no one place to allow it.
- **The web app has words of its own** (decision 2729), under the banner
  "Juno cannot use the microphone.", each with one button. None found is as on
  the phone.

  | Why | Title | Text | Button |
  |---|---|---|---|
  | Not allowed | Allow the microphone | Allow it for this page in the browser, then try again. | Try again |
  | Used by another app | The microphone is not available | Another app may be using it. Close that app, then try again. | Try again |
  | No certificate | This device needs a certificate | The browser gives Heem no microphone without the certificate of your home. | Show how |

  In the set-up of the web app each of these pages also has "Not now".
- **Leaving halfway asks first:** "Stop recording? Nothing is kept." The
  recordings are then thrown away. Every way out of a running recording
  asks (decision 1965): within the settings, and also leaving the
  settings from the launcher, with the app's own back button or the
  phone's system back, and by opening the list of notification cards.
  After Stop the person goes on to where they were going; Keep recording
  stays on the page. Only what cannot ask ends a recording without it:
  the window closing, a page reload and a lock of the desktop.
- **"Saving your voice" waits 30 seconds for the server's answer,** then
  shows "Your voice was not saved" for a lost connection (screen 13a)
  (decision 1956). The value is fixed in the screens' code.
- **When the voice is not saved the page says why,** and Try again sends
  the same recordings. They are kept only while the page is open. When
  the wake words changed meanwhile, the app takes the new list and records
  what is missing, or starts again.
- **In the desktop app the microphone is chosen on the recording page.**
  It is the same setting as in Sound. The phone uses the system's
  microphone.
- **The last screen makes a plain promise:** "Juno knows your voice now"
  and "On shared devices, your assistants can now recognise you. Your own
  phone and tablet can now listen while they are locked, for your voice
  alone, and your own computer listens on after an answer." The drawn
  screens still have the older words, from before decisions 2441 and 2587.

### A voice that is recorded

- **The page shows since when it is recorded,** with Record again and
  Delete my voice.
- **Recording again keeps the old voice until the new one is saved,** and
  the page says so.
- **A wake word that is added later is recorded alone:** its five
  recordings, and nothing else.
- **While a wake word is still to record, the page shows screen 15** in
  place of screen 14 (decision 1948). Once that wake word is recorded,
  the page shows screen 14 again.
- **Deleting asks one question,** in a sheet with Delete in the danger
  colour and Keep. No word is typed. The first page then says "Your voice
  is deleted."
- **A refused delete keeps the page "Your voice"** (screen 14) with the
  warning banner "Your voice was not deleted. Try again." (decision
  1955). The same when the device is offline or the server does not
  answer within 30 seconds. "Your voice is deleted." shows only once the
  server confirms.

The options that were weighed are on
[the second voice enrolment board](examples/voice-enrolment-board-2.html).

### With several assistants

- **Each wake word is named** (decision 1944). The title of the page, the
  set-up step and "Record again" names the assistant of the first wake
  word in the list. The sentence names every wake word: "then say “Hey
  Juno” and “Hey Bo” five times each". The time adds 15 seconds for each
  further wake word.
- **Screen 15 with several new wake words follows the same rule**
  (decision 1949): the title names the assistant of the first new wake
  word, the sentence names every new wake word ("Say “Okay Juno” and
  “Hey Bo” five times each."), and the time is 15 seconds for each new
  wake word.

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
  It holds cards that are closed once and for all.
- The card "Juno has a new wake word" (decisions 1950 and 1953) is
  closed per wake word, in a table of its own, `closed_wake_word_cards`:
  a row for each wake word whose card was closed, with
  `wake_word_phrase` (text, the key, for example `Okay Juno`) and
  `closed_at`. A wake word added after the card was closed brings the
  card back. The card shows while a wake word to record has no row.

## Open questions

None at the moment.
