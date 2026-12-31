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
  by clause, and a tag's time within its clause comes from the voice's
  own timings, for every voice in the first release: ElevenLabs,
  Cartesia, Piper and Kokoro. For a voice that gives no timings, or when
  the timings fail, the time is estimated from the tag's place in the
  text, as a share of the clause's length in audio, with the silence at
  the start and end of the clause's audio left out first. The device
  fires the tag at that moment by its own clock as the clause plays. See
  [the research](../../../reference/tag-timing.md).
- **A tag with no audio after it still fires.** A tag at the end of a
  reply fires when the last clause has finished playing. In a silent
  typed chat a tag fires when its place in the text is shown, and "keep
  listening" and "end" fire when the message is complete.
- **In a typed reply a reply tag fires at its place in the text,** not
  after the whole message: `TagMoment::AtTextOffset { text_offset_chars }`.
  The end and control tags stay after the answer.
- **A pause is silence in the sound itself,** so the device is not told of
  it. It stands before the word that follows the tag, at the quietest place
  close to that word's start. The times of the words and tags after it move
  along. A clause with a pause between its words is sent when its sound is
  complete, as the place is known only then. A pause after the last words
  does nothing.
- **A tag may be written a little differently.** Capitals, spaces and `_`
  do not matter: `[[Clear throat]]` is `[[clear-throat]]`. Any short words
  between `[[` and `]]` are taken out, also when nobody knows the tag, so
  that they are never spoken, shown or stored. So are `[[laugh!]]` and
  `[[/whisper]]`. A shell test such as `[[ -f notes ]]` is text.
- **An email that is read out keeps its words:** of `[[Urgent]]` in its
  subject only the brackets go.
- **Text from outside holds no tags.** In what a tool brings in from
  outside the house, such as an email, and in a notification that was just
  said, a space comes between brackets that open together before the model
  gets it. Text from the household's own things, such as a list, is left as
  it is.
- **A tag before punctuation leaves no space behind:** `funny [[smile]].`
  is spoken and shown as "funny."
- **A tag whose moment is never found is logged,** and not used.
- **A tag is used only where the figure and the device support it.**
  `[[listen]]` on a typed turn is offered only when the device can listen,
  and is otherwise not offered.
- **"Keep listening" and "end" always take effect after the whole
  answer,** wherever they stand in the reply: when the last clause has
  finished playing, or, in a typed reply, when the message is complete.

## Follow-up without the wake word

How a conversation started by the wake word goes on is a setting per
household, with an override per device. A call started with a button is
not affected: it listens until End or a goodbye. See
[summoning](summoning.md#how-a-conversation-closes):

- **"The assistant decides"** is the default. After each answer the wake
  word is needed again, unless the reply carried the "keep listening"
  tag. The device then stays awake and listens for the answer for a few
  seconds, as for a knock-knock joke.
- **"Continuous"** listens on without the wake word until a long silence
  or a spoken end.

Anyone may give the answer after "keep listening", not only the person
who started. It is handled with the permissions of the person who
started the conversation, whoever gives it. This is the explicit
follow-up state of [summoning](summoning.md): it is entered for a stated reason and has a
visible end. In the continuous mode, too, anyone may speak without the
wake word, but there each voice is matched again and has its own
permissions. A question of the assistant is the exception, when it is
asked to the person who started the conversation. On a personal device that
is unlocked every voice is taken as its owner's (decisions 2441 and 2587).

A person can also ask for it: "let's have a conversation". The assistant
answers with `[[converse]]`, and that one conversation listens on after
every answer until it closes. See
[summoning](summoning.md#how-a-conversation-closes).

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
| `[[listen]]` | Keep listening for an answer | A spoken turn; any other turn only when the device has a microphone |
| `[[end]]` | End the conversation and stop listening, such as after the person says goodbye. The next request starts fresh | Always |
| `[[converse]]` | Go on listening after every answer, without the wake word, until the conversation ends. For when the person asks to have a conversation | A spoken turn on a household device, or on a personal one whose owner has recorded their voice |
| `[[pause:ms]]` | A silence of that length, from 0 to 5000 ms. A pause outside that range is removed and logged | The device speaks |
| `[[smile]]`, `[[laugh]]`, `[[think]]`, `[[surprised]]`, `[[sad]]`, `[[wink]]`, `[[eye-roll]]`, `[[nod]]`, `[[shake]]` | An expression of the character | The device shows a live character, and the figure has the tag |
| A figure's own tags | What the figure declares | The device shows a live character |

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

## Expressions of the voice

- **Some voices can laugh, whisper or sound excited.** The model is
  offered a fixed list of such tags, and only while the voice of the
  answer can do them: ElevenLabs with v4 Turbo or v4.
- **The list is all that ElevenLabs names for a voice.** Its sound effects,
  accents and singing are not in it.
- **A sound comes once, at its tag. A way of speaking,** such as
  `[[whisper]]`, holds until the sentence ends, also when the sentence is
  spoken in more than one clause.
- **A tag of the voice alone is not sent to the device.** It is in the
  sound, as a pause is.
- **A voice that cannot do them leaves them out** and says the words as
  usual. So does the server's own voice when it takes over from a cloud
  voice that fails.
- **The figure and the voice go together:** with a voice that can laugh,
  `[[laugh]]` makes both laugh, at the moment the voice gives for its
  laugh.

## The offer and the prompt in the server

- The server's voice start-up builds an assistant's tag offer from the
  assistant's stored figure. An assistant with no figure is offered the
  system tags only.
- For now the offer reads the three figures built into the code. A
  custom figure gets the system tags only until figure files come from
  the data folder, which another package builds.
- The figure's tags are offered only when the device shows the character
  live. A still picture cannot act, as in
  [the views](../figure/animation.md), so it is offered none of them. The
  tags of the system stay on offer.
- Each answer looks at what the device shows at that moment, also when the
  device says so again during a conversation. An answer that has started
  keeps its offer.
- A device that shows the character can always show the whole figure, but a
  folded call shows only the face for a while. The offer does not follow
  that, so that the prompt stays the same when a person folds a call.
- In a folded call the character still waves, with its hand partly in
  view. The other tags play there as they do on the whole figure too. No
  fallback takes their place.
- No choice of the three figures takes away a part that a tag needs.
- The offer's tag section is added to the instructions of every turn: a
  spoken or typed one, and one that follows a card answer or an approval.
  Between turns of one kind it changes only with the assistant and with
  what the device can do. A spoken turn may also offer `[[converse]]`, and
  the first one after a spoken notification also gets a note of what was
  said.

## Open questions

None at the moment. A reading is under "To confirm" in
[the open questions](../../../open-questions.md#cloud-voices-and-live-transcription).
