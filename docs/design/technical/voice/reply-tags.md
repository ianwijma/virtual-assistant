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
- **The AI model controls the character through these tags.** See
  [character control](character-control.md).
- **Each figure has its own character tags.** Not every character has
  the same tags. A figure declares which tags it has and what each one
  does, and the model is told this, so that it can choose well which tag
  to use, where and when.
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
- **A tag takes effect where it stands, and the speech is never
  compromised for it.** A tag does not cut the reply into a new clause,
  so the voice is never cut or broken by a tag. Speech is produced clause
  by clause, and a tag's time within its clause is estimated from its
  place in the text, as a share of the clause's length in audio, for
  every voice in the first release. Exact timings from the voice are used
  later, where a voice gives them. The device fires the tag at that
  moment by its own clock as the clause plays.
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
| `[[smile]]`, `[[laugh]]`, `[[think]]`, `[[surprised]]`, `[[sad]]`, `[[wink]]`, `[[eye-roll]]`, `[[nod]]`, `[[shake]]` | An expression of the character | The device shows a character, and the figure has the tag |
| A figure's own tags | What the figure declares | The device shows a character |

- A tag the system does not know is removed and logged.
- `[[smile]]` shows the figure's open-eyed `smile`. `[[laugh]]` uses
  `happy`, a laugh with closed eyes. The figures add expressions of their
  own, such as `yawn`, the bee's body shapes and a pointing hand; see
  [figure data](../figure/figure-data.md).
- The nine expressions above are the first list, the nine the visual
  design names. Which tags a figure has, and what each does, is declared
  by the figure, and the model says what the character does while the
  system says where. Walking about, looking around and sleeping come from
  the character's own behaviour model, not from tags. See
  [character control](character-control.md) and
  [character](character.md).
- **Timing:** see "A tag takes effect where it stands" and "A tag with
  no audio after it still fires" above, and
  [character control](character-control.md).

## Open questions

- How is a tag lined up with the moment in the speech where it stands,
  so that it is reliable and the voice does not sound cut? The owner
  wants the two to line up for certain. One way he proposes: split the
  spoken text at the tags, so that the text of each part is known, and
  use the length of each part's audio to know when a tag fires. This is
  research, to be compared with other ways, such as timings from the
  voice engine and lining the text up with the audio afterwards. Until
  then the moment is estimated from the tag's place in the text. The
  owner finds this important and wants it researched early, beside the
  set-up and the contracts. If the research finds it too hard, building
  it is postponed. The research of 2 December 2026 raised these parts:
  - Are the voice's own timings used in the first release: for the
    cloud voices, for the local voices, or both?
  - What places a tag for a voice that gives no timings?
  - sherpa-onnx 2 no longer turns text into phonemes for Piper. Which
    version is used, and what makes the phonemes? And is a local voice's
    timing taken from a changed sherpa-onnx, or by running the voice
    file directly? This part is for the Speech parts thread.
