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
- It is not needed on a personal device, where the owner is known. The
  exception is a desktop set to always listen, which answers only its
  owner. See [summoning](summoning.md#ways-to-start-talking-on-a-desktop).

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
- **A wrong match is reported on the spot,** by a touch on the chip or by
  saying that the match is wrong. A report does not choose another
  person: nobody is given someone else's permissions by a touch or a
  word. The conversation carries on as a guest, under the rules for
  guests, and the report is logged with the [summoning](summoning.md)
  decisions.
- **A report starts a separate flow.** Every report sends a notice to
  the admins only, as an item in
  [Notifications](../server/notifications-and-routing.md). The person the
  voice was matched to is not told. A short voice snippet of the wake
  word, from the utterance that was wrongly matched, is kept with the
  notice, so that an admin can listen and tell who it was.
- **An admin can forward the notice to a person** as a request to train
  their voice again, or to train their voice for that specific device
  when it keeps happening there. Nothing in the report changes the
  voiceprint.
- **The snippet is kept by default, only with its notice.** It is
  removed with the notice, or after 30 days at the latest. Only admins
  can listen to it. An admin can switch the keeping of snippets off for
  the household; the notice is then sent without one. See
  [settings](../server/settings.md).
- **A report is not a security check.** Recognition is a convenience, so
  a touch must not open what a sensitive action protects. See
  [identity and sharing](../server/identity-and-sharing.md).
- **A report is logged; it is not used to improve recognition.** The
  snippet is not used to train a voiceprint. Voice data is what a person
  recorded themselves, and the snippet kept with a notice.

## Verified and assumed

Assumed, needing a build to confirm:

- Accuracy in a real home, with several people, background noise and
  children's voices.

## Settings

The timings and thresholds of this part are settings of an assistant,
with defaults. See [assistants](assistants.md).

## Open questions

- On a desktop that always listens, who may give the follow-up after a
  "keep listening" tag? This conflicts decisions 99, 172 and 618: a desktop
  set to always listen answers only its owner, but after a "keep listening"
  tag anyone may answer, with the permissions of the person who started.
  On such a desktop a second speaker could then act with the owner's
  permissions.
  Suggested answer: on a desktop that always listens, the follow-up is also accepted only from the owner's voice. (from 2. Next)
