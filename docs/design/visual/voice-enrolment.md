# Voice enrolment screens

The screens where a person records their voice and deletes it, in the
desktop app and the phone app. Part of [the visual design](README.md).
What enrolling does is in
[speaker identification](../technical/voice/speaker-identification.md).

Status: draft.

## Design

- **The assistant is on the screen while a person records.** Its figure
  listens and reacts to the voice. The phrase to say is its caption, on a
  card under it, with the live sound level and a dot for each recording
  below. This is "C. With the assistant" on
  [the voice enrolment board](examples/voice-enrolment-board.html).

## Open questions

The options are drawn on
[the second voice enrolment board](examples/voice-enrolment-board-2.html).

- Does a person press a button for every recording, or once for all of
  them?
- Where does a person come across enrolling: only in the settings, or
  also when they set up the app?
- When a wake word is added, does a person record only that wake word, or
  everything again?
- What happens when a recording is too quiet or holds no speech?
  Suggested answer: it does not count; the assistant asks at once to say
  it once more.
- Which recordings can a person do again before they are sent?
  Suggested answer: the last one, with "Redo last".
- What happens to the recordings when a person leaves halfway?
  Suggested answer: the app asks first, then throws them away.
- In which order are the wake words of several assistants and the
  sentences recorded? Suggested answer: the wake words, one assistant
  after the other, then the sentences.
- Whose figure is on the screen while the sentences are read? Suggested
  answer: the assistant of the last wake word stays.
- What happens to the old voice while a person records again? Suggested
  answer: it stays until the new one is saved.
- How is deleting a voice confirmed? Suggested answer: with one question,
  without typing a word.
- Where does a person choose the microphone for recording? Suggested
  answer: on the recording page of the desktop app, as the same setting
  as in Sound. The phone uses the system's microphone.
- What does the last screen promise? Suggested answer: that the
  assistants on shared devices can now recognise the person, without a
  try-out.
- How do the apps learn whether a person has enrolled, and which wake
  words and sentences to record? No message tells them today. Suggested
  answer: a new message from the server, built in a small server package
  before the screens.
