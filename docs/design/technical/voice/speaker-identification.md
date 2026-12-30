# Speaker identification

Working out who is speaking on a household device. Part of
[the voice design](README.md).

Status: draft. Nothing like this exists in the earlier voice assistant.

## Design

- It is the second step of [summoning](summoning.md): after the wake word,
  the utterance is compared with enrolled voices.
- The result decides whose permissions the assistant uses.
- **A person enrols by recording the wake words** of the assistants they
  use, **and by reading about five short sentences,** some 20 seconds in
  all. The sentences are five fixed sentences in English, as in the
  measurement. They are: "The birch canoe slid on the smooth planks.",
  "Glue the sheet to the dark blue background.", "It's easy to tell the
  depth of a well.", "These days a chicken leg is a rare dish." and
  "Rice is often served in round bowls." The voiceprint is made from both. A household device compares the
  wake word and the request together, which is longer than a wake word
  alone. In the measurement on read English, enrolling with longer
  samples of speech left fewer members unrecognised. See
  [wake word](wake-word.md) and [what was measured](#what-was-measured). They can do it on any of their
  devices that has a microphone: the phone app or the desktop client,
  and the web app.
- **The recordings are made in this order** (decisions 1748 and 1744):
  the sentences first, then the wake words, one assistant after the
  other. A wake word that is added later is recorded alone, with its five
  recordings. The server adds them to the kept recordings and makes the
  voiceprint again from all of them.
- **The old voice stays until the new one is saved** (decision 1750). A
  person who records again keeps the voice they have until the server
  has saved the new one.
- **The server tells a person's own apps the state of their voice**
  (decision 1754): what is recorded for the voice, and what is still to
  record. The apps use it for the page "Your voice", the first set-up
  step and the card in the assistant's area. See
  [the state message](#the-state-message).
- **Voice data stays on the server.** The recordings and the voiceprint
  made from them are kept there and never leave it. They are stored as
  blobs in database tables, so that one file holds everything to back up
  and a person's deletion is one transaction. A person can delete
  their own at any time, and they are then no longer recognised.
- **The voice of a removed person is kept but not used.** They are not
  recognised from the moment they are removed. When they are restored,
  their voice works again without a new recording.
- **A deleted voice stays in older database copies.** The copies made
  before an update are left as they are. The voice goes with them when
  they are removed, after 90 days by default. An admin can remove a copy
  sooner.
- An unknown or uncertain voice is treated as unrecognised. There is no
  "probably this person" level. If recognition is not good enough, it is
  improved; it is kept as a part that can be replaced.
- Once a household device recognises a person, it can give them their own
  information when they ask. It does this only for a request made with the
  wake word, and never unprompted.
- A person's presence is known only at that moment. Nobody is tracked
  through the home.
- **It is a convenience, not security.** A voice can be recorded and
  replayed. It chooses whose calendar to read, but it is never the only
  check on a sensitive action. See
  [identity and sharing](../server/identity-and-sharing.md).
- On a personal device that is unlocked it decides nothing: every voice is
  taken as the owner's (decisions 2441 and 2587). It only counts the voices
  nobody recognises in a conversation that listens on, so that a television
  ends it.
- On a personal phone or tablet that is locked it is not needed with the
  push-to-talk key and in a call started with a button: there the owner is
  known. It is needed for the wake word, which works there for the owner's
  recorded voice only, and for speech without the wake word in a
  conversation that listens on. See
  [summoning](summoning.md#ways-to-start-talking-on-a-desktop).

## The model

- **The speaker model is 3D-Speaker CAM++, Chinese and English.** Its
  file is `3dspeaker_speech_campplus_sv_zh_en_16k-common_advanced.onnx`,
  from the speaker models that
  [sherpa-onnx publishes](https://github.com/k2-fsa/sherpa-onnx/releases/tag/speaker-recongition-models).
  It runs in sherpa-onnx, the library that also runs speech to text. The
  owner chose it from the measurement below, as the best of the eight.
- **How it works.** The model turns a clip of speech into a list of 192
  numbers that describes the voice, not the words. Two clips of one
  person give lists that lie close together; clips of two people give
  lists that lie far apart.
  - Enrolling: a person's voiceprint is made from the lists of their
    recordings, the wake words and the sentences. The measurement
    averaged them.
  - Matching: the list of the new utterance is compared with every
    voiceprint. The closest one wins, but only when it is closer than
    the strictness allows. Otherwise the voice is unrecognised.
  - What is compared is the wake word and the request together, on every
    device (decision 2358), also when there was a pause between them.
  - The silence around the speech is cut first, in the recordings of the
    voice and in what is heard: the model hears the room in it. A
    voiceprint says how its sound was prepared. One that was made in
    another way matches nobody, and the server makes it again from the
    kept recordings when it starts. A recording that cannot be used stops
    only its own person's voiceprint, and no recording is removed.
- **Licence.** The code and the weights are under Apache-2.0, see
  [the model's page](https://www.modelscope.cn/models/iic/speech_campplus_sv_zh_en_16k-common_advanced).
  The publisher does not name the data it was trained on. This is
  allowed by the rule in
  [licensing and hardware](../licensing-and-hardware.md#speech-models-and-voices).
- **Size and speed.** The file is 28 MB. A clip of one second takes
  about 15 ms on one processor core, without a graphics card.
- **It is downloaded, not bundled.** The server downloads it when it is
  first set up, as it does the default speech model and voice. See
  [licensing and hardware](../licensing-and-hardware.md#speech-models-and-voices).
- **It stays a part that can be replaced.** A voiceprint belongs to the
  model that made it. When the model changes, the voiceprints are made
  again from the kept recordings, and nobody has to enrol again.

### What was measured

Measured on 2 December 2026 with sherpa-onnx 2.0.3, on one processor
core. The clips are single words of about one second from Speech
Commands v2, said by many people. A person is enrolled from three clips
of a word and tested with later clips of the same word, as with a wake
word. There were 880 trials with the person's own voice and 43,120 with
another voice. The strict setting of the measurement lets 1 in 1,000
comparisons with another person's voice through, per comparison of one
clip with one voiceprint. The product's default is set after a test in
a real room; see the open questions. The noisy clips have household
noise mixed in at 10 dB.

A wake word alone gives the model less speech to compare. A household
device compares the wake word and the request together, which is longer.
See [what more speech does](#what-more-speech-does).

| Model | Size | Time for 1 s | Members missed, quiet | Members missed, noisy | Trained on |
|---|---|---|---|---|---|
| **3D-Speaker CAM++, Chinese and English** | 28 MB | 15 ms | 3.8% | 20% | Not named |
| 3D-Speaker ERes2NetV2, Chinese | 71 MB | 77 ms | 5.7% | 22% | Not named |
| 3D-Speaker ERes2Net, English | 27 MB | 29 ms | 7.8% | 25% | VoxCeleb |
| 3D-Speaker CAM++, English | 30 MB | 15 ms | 9.1% | 29% | VoxCeleb |
| WeSpeaker ResNet34 | 27 MB | 32 ms | 9.2% | 36% | VoxCeleb |
| NVIDIA TitaNet small | 40 MB | 13 ms | 10.5% | 56% | VoxCeleb and paid corpora |
| NVIDIA TitaNet large | 101 MB | 41 ms | 10.6% | 29% | VoxCeleb and paid corpora |
| WeSpeaker CAM++ | 29 MB | 15 ms | 12.0% | 45% | VoxCeleb |

- The chosen model was also the best with five enrolment clips (1.5%
  missed in quiet, from 326 trials) and on one-second pieces of read
  English from LibriSpeech.
- In 3,000 simulated households of four members and four guests, at the
  strict setting, it named the right member 96% of the time in quiet and
  75% in noise. A guest was taken for a member 0.4% of the time, and a
  member for another member almost never. At a setting ten times
  looser it named the right member 99% of the time in quiet and 90% in
  noise, and took a guest for a member 3.8% of the time.
- More guests get through as a household grows: about the number of
  members times the share the setting lets through.
- The two WeSpeaker models gave wrong results in sherpa-onnx 2.0.3 as
  they are published. On the quiet one-word clips above, with three enrolment clips,
  WeSpeaker ResNet34 had an equal error
  rate of 17.6%, and 2.5% once the mean of each recording was taken off
  its features, as WeSpeaker's own code does. The numbers above are with
  that step added. WeSpeaker also says a model follows the licence of
  its data, so the project does not use them.
- Not measured, for their licence or for having no file for sherpa-onnx:
  WeSpeaker's VoxBlink2 models (non-commercial), SpeechBrain ECAPA,
  pyannote and Resemblyzer.

### What more speech does

A second measurement, of the chosen model alone, on 2 December 2026. It
used read English from LibriSpeech, 40 people, at the strict setting,
with 800 trials of a person's own voice and 31,200 of another voice in
each cell. The enrolment clips and the tested clips come from different
recordings.

Members missed in quiet:

| Enrolled with | Hears 1 s | 2 s | 3 s | 4 s |
|---|---|---|---|---|
| 3 clips of 1 s | 12.6% | 5.0% | 2.8% | 2.8% |
| 5 clips of 1 s | 8.6% | 2.6% | 1.6% | 1.5% |
| 3 clips of 3 s | 7.4% | 2.6% | 1.3% | 1.1% |
| 5 clips of 4 s, 20 s in all | 4.4% | 1.6% | 1.0% | 0.8% |
| 10 clips of 4 s, 40 s in all | 4.1% | 1.4% | 0.9% | 0.9% |

Members missed in noise:

| Enrolled with | Hears 1 s | 2 s | 3 s | 4 s |
|---|---|---|---|---|
| 3 clips of 1 s | 38% | 23% | 14% | 10% |
| 5 clips of 1 s | 29% | 10% | 6.6% | 5.4% |
| 3 clips of 3 s | 29% | 10% | 5.0% | 3.3% |
| 5 clips of 4 s, 20 s in all | 22% | 6.1% | 2.6% | 1.9% |
| 10 clips of 4 s, 40 s in all | 22% | 7.0% | 2.4% | 2.0% |

- Hearing more speech helps most, up to about three seconds.
- Enrolling with more speech helps next, most of all in noise. Past
  about 20 seconds it showed no clear gain in this test: 40 seconds did
  no better than 20.
- Few trials decide the strict setting, so small differences between
  cells should be read with care. The speech is read from
  audiobooks, with one microphone for each person.
- A voiceprint made from wake words and sentences together was not
  measured; the sets used have no person who recorded both.

### The match on a person's own computer

A computer takes every voice as its owner's now (decision 2441). The
numbers hold for a phone or a tablet that is locked, which matches in the
same way.

Measured on 27 December 2026 at the default strictness of 0.6, with 96
generated voices: each is the owner once and a stranger to the 95 others.
"Before" matched a lone "Hey Cheese" only. "Now" matches it with the
request after it, without the silence, and lets a voice try twice.

| | Owner before | Owner now, first try | Owner now, with the second | Stranger before | Stranger now, first try | Stranger now, with the second |
|---|---|---|---|---|---|---|
| Quiet | 100% | 100% | 100% | 7.8% | 3.5% | 5.5% |
| Noise at 10 dB | 88% | 89% | 99% | 1.8% | 0.8% | 1.4% |
| Cheap microphone | 14% | 33% | 52% | 0.1% | 0.02% | 0.1% |
| Speaking softly | 96% | 96% | 100% | 2.9% | 1.5% | 2.4% |

- In no condition does a stranger get through more often than before, also
  not with two tries. That is why the strictness stays 0.6.
- Read the numbers against each other only. Voices of one speech model are
  more alike than people are: real strangers scored 0.49 at most in the
  test of the speaker model, and generated ones up to 0.76.
- "Cheap microphone" is a voice recorded on a good microphone and heard on
  a bad one. Recording the voice on the computer itself helps there.

**A request that is clearly somebody else's gets no rights from another
person's wake word** (decision 2358). Ana says the wake word, waits, and Bo
asks: the joined sound can match Ana. So a request of at least 0.7 seconds
is matched without the wake word too. Ana is not recognised when the
request alone is 0.25 or more under the strictness, or when it fits another
recorded person better by more than 0.05. Measured the same day with 64
generated voices, the wake word and the request joined:

| | Ana before | Ana now | Bo before | Bo now, recorded | Bo now, not recorded |
|---|---|---|---|---|---|
| Quiet | 100% | 100% | 37% | 0.6% | 22% |
| Noise at 10 dB | 91% | 91% | 13% | 0.3% | 7% |
| Cheap microphone | 28% | 28% | 0.3% | 0% | 0.3% |
| Speaking softly | 99% | 98% | 20% | 1.2% | 11% |

- **The same holds for a request in one breath with the wake word.** The
  recogniser gives no times of words, so the wake word is taken to be as
  much of the sound as it is of the text. Measured the same way, Bo starting
  right after Ana's wake word: in quiet he got through 33% before, and now
  0.9% when he is recorded and 16% when he is not; in noise 13%, 1.2% and
  7%. It refused Ana not once more than before.
- A shorter request, such as "yes", is too short to judge alone.
- Somebody whose voice is not recorded still gets through at times, when
  they ask right after the owner's own wake word. A stricter limit stops
  more of them and refuses the owner more: at 0.15 under the strictness
  Bo gets through 12% in quiet, and Ana in noise 81%.

## What a household device shows

- **A recognised person is named in a chip** beside the assistant's name,
  for as long as the conversation lasts. The server sends the device the
  person's name, photo and accent, in `speaker.recognised`; the name is
  the one set on the person's page (see
  [identity and sharing](../server/identity-and-sharing.md#a-persons-profile)). An unrecognised voice that carries on
  as a guest gets a Guest chip. Each recognised chip has an id, made for
  one accepted match. A touch sends `speaker.wrong_match` with that id;
  the server takes it only from the connection the chip was sent over,
  while the conversation it was sent in is open, and only once. See [colour](../../visual/colour.md).
- **The chip stays on a household tablet when a later voice in the same
  conversation is refused.** The server forgets the chip,
  but no message tells the tablet, so a touch on it then does nothing.
- **The device takes the person's accent** while the conversation lasts,
  and returns to its own or the household's when it ends. An unrecognised
  voice changes nothing. This holds for a household device only; a
  personal device shows its own accent when it has one, and otherwise its
  owner's (decision 2101).
- **A wrong match is reported on the spot,** by a touch on the chip or by
  saying that the match is wrong. A report does not choose another
  person: nobody is given someone else's permissions by a touch or a
  word. The conversation carries on as a guest, under the rules for
  guests, and the report is logged. It has no link to a
  [summoning](summoning.md) decision for now. A report is found by its
  device, assistant and time.
- **What a recognised person says runs as that person,** with their role as
  it is at that moment, and their memory. A card an assistant made for
  them may be tapped by anyone at that device while their chip shows, and
  not after it (decision 2200). A personal approval is not answered on a
  household device: it goes to the person's own devices. See
  [approvals](../server/approvals.md).
- **Text typed on a household device always has a guest's rights,** also
  while a recognised person's chip shows (decision 2197).
- **An accepted report takes effect at once.** The server sends the device
  `speaker.guest`. An answer that still runs with that person's permissions
  is stopped, with its tools. Until the conversation closes nobody is
  recognised in it again: each later voice is a guest, or is refused where
  guests are not allowed. A stale report changes nothing, and nothing is
  sent back.
- **What was said and asked before the report stays the person's**
  (decision 2196): the lines stay in their conversation, and a waiting
  approval stays theirs to answer. What comes of that approval goes to
  their own conversation, never to the device that reported them.
- **A report starts a separate flow.** Every report sends a notice to
  the admins only, as an item in
  [Notifications](../server/notifications-and-routing.md). The notice
  reads "Voice" with "Wrong voice match reported", and each admin has one
  of their own. The person the
  voice was matched to is not told. The snippet is the whole utterance
  that was wrongly matched, the wake word and the request, and is
  stored with the report, so that an admin can listen and tell who it
  was. The notice
  holds only the key of the report. The snippet is read from the stored
  report when an admin listens.
- **An admin can forward the notice to a person** as a request to train
  their voice again, or to train their voice for that specific device
  when it keeps happening there. Nothing in the report changes the
  voiceprint.
- **The snippet is kept by default, only with its report.** It is
  stored once, with the report, so removing it removes the only copy.
  Notifications removes it as soon as the first admin removes their
  notice of the report. A
  snippet older than 30 days is left out whenever reports are read, and
  removed whenever reports are read or a new report is recorded. No timer
  runs a clean-up. Only admins can listen to it. An admin can switch the keeping of snippets off for
  the household; the notice is then sent without one. When the setting
  cannot be read, no snippet is kept either. See
  [settings](../server/settings.md).
- **A report is not a security check.** Recognition is a convenience, so
  a touch must not open what a sensitive action protects. See
  [identity and sharing](../server/identity-and-sharing.md).
- **A report is logged; it is not used to improve recognition.** The
  snippet is not used to train a voiceprint. Voice data is what a person
  recorded themselves, and the snippet kept with a notice.

## Verified and assumed

Verified by measurement on 2 December 2026:

- The numbers under [what was measured](#what-was-measured).

Verified from the publishers' pages on 2 December 2026:

- The licences of the models in the table. VoxCeleb is "available to
  download for research purposes under a Creative Commons Attribution
  4.0 International License", and the copyright of its videos stays with
  their owners, see <https://mm.kaist.ac.kr/datasets/voxceleb/>.
- WeSpeaker says a pretrained model "follows the license of its
  corresponding dataset", see
  <https://github.com/wenet-e2e/wespeaker/blob/master/docs/pretrained.md>.
- The Rust crate of sherpa-onnx has the speaker embedding and an example
  of matching against enrolled voices.

The messages to a household device are tested on the real server with
stand-in sound frames and a matcher written in the test. Real recorded
speech with the real matcher is tested in M2 The joined voice path.

Assumed, needing a build to confirm:

- Accuracy in a real home. The measured clips of a person were mostly
  recorded in one sitting on one microphone. In a home a person enrols
  on a phone and is heard by a device across the room, so the real
  numbers may be worse.
- Children's voices. Models trained on adults do clearly worse on
  children, see <https://arxiv.org/abs/2402.15214>.
- Dutch. The model was best on English, which it was trained on, and a
  model trained on Chinese alone did as well as the English ones on
  single English words. Dutch itself was not measured.

## The enrolment messages

- `enrolment.submit` carries a list of recordings. Each recording is
  either a wake word, with its phrase, or a sentence, with its number,
  and holds its audio frames as JSON, like `speech.voice_tested`.
- The server answers `enrolment.done`, or `enrolment.refused` with a
  short reason.
- `enrolment.submit` may also carry only the recordings of a wake word
  that was added later. The server adds them to the kept recordings and
  makes the voiceprint again from all. The old voice stays until the new
  one is saved.
- **Sending the same recordings twice does no harm.** The recordings of a
  wake word or a sentence replace the kept ones of the same, and are
  never added beside them. An app that lost the answer can send again.
- **The last thing the person did counts.** When they press Try again
  after their voice was deleted or recorded on another device, the
  recordings sent again are saved.
- **A refused submit never cancels another.** Each submit is numbered in
  the order it is received. The submits of one person, on all their
  connections, are handled one at a time in that order, so an older one
  never overwrites a newer one; different people do not wait for each
  other. Only a delete supersedes earlier submits: a submit received
  before a delete is not saved. Submits of different parts keep each
  other's recordings; the voiceprint is made from exactly the recordings
  that are kept. A submit's number is removed soon after it is handled,
  or when the server next starts, and numbers are never reused. A submit
  that ends early gives up only its own place. A recording of a sentence
  the server does not know is dropped, and a submit left with nothing is
  refused.
- **A wake word that changes while a voice is being saved does not stop
  the saving.** The server then sends the state message, and the app asks
  for the new wake word alone.
- `enrolment.delete` removes the person's voiceprint and recordings.
- `enrolment.state` tells the person's own apps the state of their
  voice. See [the state message](#the-state-message).
- Only a signed-in person may use them, for their own voice.
- The messages are in the protocol crate, in a file of their own. See
  [protocol](../server/protocol.md#enrolment).
- **The screens where a person records the wake words, reads the five
  sentences and deletes their voice** are drawn first, in the design
  package "Design: voice enrolment screens" of stage 4, and then built
  in the package "Voice enrolment screens" of stage 5, for the desktop
  app and the phone app (decision 1628). See
  [the screens](../../visual/voice-enrolment.md) and
  [the work packages](../../../implementation-packages.md).

## The state message

The message is `enrolment.state`, built in the package "Voice enrolment:
what is recorded". Since when the voice is recorded is kept in the table
`recorded_voices`.

- **It lists all that is recorded for a voice, in order:** first the
  sentences, each with its stable number and its text, then for each
  assistant the person uses its wake word phrases, with which assistant
  each phrase is. The list is complete also when nothing is left to
  record, so that "Record again" has a list to work from and the app can
  show the right figure.
- **The assistants a person uses are those on all their own devices and
  on the household's shared devices** (decision 1760), whichever device
  they record on. Recording once is then enough for every device.
- **For each of them it says how many recordings are kept,** and which of
  them are still to record.
- **It says since when the voice is recorded,** when it is. A full
  "Record again", a submit in which every part of the list is sent anew,
  sets the date to that moment: when the server received the submit,
  read together with its number. Recordings of only an added wake word
  leave it as it is. Deleting the voice removes it (decision 1834).
- **The server sends it when the person's app connects,** and again after
  a submit, a delete and a change of the wake words or of the assistants
  of the person.
- **The message and the check of `enrolment.submit` use the same list,**
  worked out in one place, so they never disagree. After a submit that is
  refused for too few recordings the server sends the message again, and
  the app waits for it before it goes on.

## Recording on the device

How the desktop app and the phone app record a person's voice for the
screens.

- **A recorder in the app's Rust side records the clips** (decision
  1940). It takes the same microphone sound the app streams to the server.
  The wake word is found in the server's transcript, so while a recording
  runs the microphone sound is not streamed to the server, and saying
  "Hey Juno" does not wake the assistant. It opens the microphone itself
  when listening is off.
- **It gives the screens** the live sound level, each finished recording,
  and "microphone not allowed" or "not found".
- **A loudness gate on the device finds the speech** (decision 1945).
  Speech starts when the sound rises above the gate's level. It is Rust
  shared by both apps, behind the same commands and events. The gate's
  level is -50 dBFS, a fixed value in the recorder's code (decision
  1947). If the proof run with a real microphone shows that recordings do
  not end, the measured level is put to the owner again.
- **Each recording ends by itself** (decision 1941), as soon as the sound
  has been below the gate's level for 650 ms. It waits for speech as long
  as it takes. The limits count from
  the moment speech is first heard: a sentence is cut 10 seconds after
  that, and a wake word 4 seconds after.
- **A recording is very quiet** when the loudness of its speech part is
  below -40 dBFS. The check is made on the device.
- **The numbers are fixed values in one place in the recorder's code**
  (decision 1946), not settings in the app or of an assistant, and not
  shown to a person.
- **The app's core keeps the last `enrolment.state` in memory**
  (decision 1942), forgotten on restart; the server sends it again when
  the app connects. The screens read it as they read the lists: with a
  read request, and a "changed" notice when a new one arrives.

## Settings

The matching thresholds of this part, the strictness below, are
settings of an assistant, with defaults. See [assistants](assistants.md).
The defaults of the enrolment recorder are not; they are in
[recording on the device](#recording-on-the-device).

- **The default strictness for now is 0.6.** The strictness is the
  lowest cosine similarity of the two lists that counts as a match, from
  -1 to 1. The value was chosen by the owner and not measured at the
  1-in-1,000 point of the research. It is replaced after a test in a
  real room.
- **Where the strictness is kept.** The settings table holds only
  household, person and device values, so the strictness has a table of its
  own, `assistant_recognition_strictness`, as the listening time has: one
  row per assistant, `assistant_id` (the key) and `strictness_percent`, the
  similarity in hundredths. An assistant with no row uses the default. The
  assistant messages of the admin panel carry it as `strictness_percent`.
  It is read for each request, for the assistant that was woken.
- **Only an admin changes the strictness,** also for a person's own
  assistant (decision 2198). It goes from 40 to 100, with 60 as the
  default; the server refuses anything else (decision 2199). On the
  assistant's page it is a slider in a group "Recognising voices", with a
  line on what too low and too high do. A member does not see it
  (decision 2217).

## Open questions

- Which default strictness replaces 0.6 after a test in a real room?
  Set during the build, after that test.
- "Voice recognition doesn't work on all of my devices": is it who speaks
  that is not recognised, or what is said? (from feedback 80)
  Suggested answer: who speaks.
