# Reply tags

The metadata an AI model can put inside its reply, next to the words to be
spoken. Part of [the voice design](README.md).

Status: draft.

## Design

- **A reply is words plus tags.** Besides the text to speak, the model can
  place tags anywhere in its reply: between sentences, or at the end.
- **A tag tells the system to do something,** not to say something.
  Examples:
  - an expression or a movement of the assistant's character, such as
    rolling its eyes, or laughing after a joke;
  - "keep listening", when the model expects the person to answer.
- **The model is told which tags exist,** so it can use them.
- **Tags are never spoken and never shown.** They are removed before the
  text goes to [text to speech](text-to-speech.md), and from an answer
  that is shown as text.
- **Character tags depend on the device.** Whether a device shows the
  assistant's character is one of its
  [capabilities](../server/protocol.md). When it does not, as on a
  voice-only device or in a plain chat, the model is not told about the
  character tags. If it sends one anyway, the tag is removed. The same
  holds for an assistant that has no figure and so shows a sound wave.
  See [character](character.md).
- **A tag takes effect where it stands.** Every tag cuts the reply into a
  new clause, and the device fires the tag when the first audio of that
  clause starts to play. No timestamps from the voice engine are needed. A
  cut in the middle of a sentence may sound slightly broken, and that is
  accepted.
- **A tag with no audio after it still fires.** A tag at the end of a
  reply fires when the last clause has finished playing. In a silent
  typed chat a tag fires when its place in the text is shown, and "keep
  listening" and "end" fire when the message is complete.

## Follow-up without the wake word

A person can answer without the wake word only when the reply carried the
"keep listening" tag. The device then stays awake and listens for the
answer for a few seconds. Anyone may give that answer, not only the
person who started. It is handled with the permissions of the person who
started the conversation, whoever gives it. This is the explicit
follow-up state of [summoning](summoning.md): it is entered for a stated reason and has a
visible end.

## Settings

The timings and thresholds of this part are settings of an assistant,
with defaults. See [assistants](assistants.md).

## After a spoken notification

When a household device speaks a notification, it listens for a moment
for a follow-up about it, without the wake word, in the same way as after
a "keep listening" tag.

## How tags are written, and the first list

A tag is written in double square brackets, such as `[[laugh]]`. A tag
with a value has a colon, such as `[[pause:500]]`. This form does not occur
in normal speech and is easy to cut out of text that is still arriving.

| Tag | What it does | Offered when |
|---|---|---|
| `[[listen]]` | Keep listening for an answer | Always |
| `[[end]]` | End the conversation and stop listening, such as after the person says goodbye. The next request starts fresh | Always |
| `[[pause:ms]]` | A silence of that length | The device speaks |
| `[[smile]]`, `[[laugh]]`, `[[think]]`, `[[surprised]]`, `[[sad]]`, `[[wink]]`, `[[eye-roll]]`, `[[nod]]`, `[[shake]]` | An expression of the character | The device shows a character |

- A tag the system does not know is removed and logged.
- The expressions are the nine the visual design names. They drive the
  figure's eyes and head. Whether they are enough for the simple figure
  is in the questions below. See [character](character.md).
- **Timing:** see "A tag takes effect where it stands" and "A tag with
  no audio after it still fires" above.

## Open questions

- Whether the nine expression tags are enough to animate the simple
  figure, or whether the character needs more, such as a look in a
  direction or a gesture. Walking about, looking around and sleeping
  come from the character's own behaviour model and not from tags, so the
  question is about what the model itself should be able to ask for. This
  is for research with the thread on the character.
- On a desktop that always listens, who may give the follow-up after a
  "keep listening" tag? This conflicts decisions 99, 172 and 618: a desktop
  set to always listen answers only its owner, but after a "keep listening"
  tag anyone may answer, with the permissions of the person who started.
  On such a desktop a second speaker could then act with the owner's
  permissions.
  Suggested answer: on a desktop that always listens, the follow-up is also accepted only from the owner's voice. (from 2. Next)
