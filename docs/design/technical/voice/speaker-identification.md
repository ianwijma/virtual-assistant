# Speaker identification

Working out who is speaking on a household device. Part of
[the voice design](README.md).

Status: draft. Nothing like this exists in the earlier voice assistant.

## Design

- It is the second step of [summoning](summoning.md): after the wake word,
  the utterance is compared with enrolled voices.
- The result decides whose permissions the assistant uses.
- **A person enrols by recording the wake words** of the assistants they
  use. See [wake word](wake-word.md). They can do it on any of their
  devices that has a microphone: the phone app or the desktop client,
  and later a voice page.
- **Voice data stays on the server.** The recordings and the voiceprint
  made from them are kept there and never leave it. A person can delete
  their own at any time, and they are then no longer recognised.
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
- It is not needed on a personal device, where the owner is known.

The expected technology is voice embeddings with sherpa-onnx, matched
against voices enrolled per person.

## What a household device shows

- **A recognised person is named in a chip** beside the assistant's name,
  for as long as the conversation lasts. The server sends the device the
  person's name, photo and accent. An unrecognised voice that carries on
  as a guest gets a Guest chip. See [colour](../../visual/colour.md).
- **The device takes the person's accent** while the conversation lasts,
  and returns to its own or the household's when it ends. An unrecognised
  voice changes nothing. This holds for a household device only; a
  personal device shows its owner's accent.
- **A wrong match is corrected on the spot,** by a touch on the chip,
  which offers the other people and Guest, or by saying that the speaker
  is someone else. The correction changes who the rest of the conversation
  acts for, and the accent follows. Both ways are logged with the
  [summoning](summoning.md) decisions.
- **A correction is not a security check.** Recognition is a
  convenience, so a touch must not open what a sensitive action protects.
  See [identity and sharing](../server/identity-and-sharing.md).

## Verified and assumed

Assumed, needing a build to confirm:

- Accuracy in a real home, with several people, background noise and
  children's voices.

## Settings

The timings and thresholds of this part are settings of an assistant,
with defaults. See [assistants](assistants.md).

## Open questions

- Who may be chosen in the chip, and what a correction allows. Anyone at
  the tablet can touch it, so choosing another person gives that person's
  permissions to whoever touched it. Options: any person of the
  household; only people the device has recognised or can see; or a
  correction that only moves to Guest or back and cannot raise the
  permissions. Recommendation: allow any member, as everything sensitive
  needs more than a voice already, and log every correction.
- Whether a correction is used to improve recognition, such as by adding
  the utterance to that person's voiceprint, which touches the rule
  that voice data is only what a person recorded themselves.
  Recommendation: not used for now; it is only logged.
