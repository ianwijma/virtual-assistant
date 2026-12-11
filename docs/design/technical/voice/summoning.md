# Summoning

The process that decides whether an assistant answers, for whom, and on
which device. Part of [the voice design](README.md).

Status: draft. This is designed fresh. The earlier voice assistant's rules
are not copied.

## Design

Summoning is one explicit state machine on the server:

1. **The wake word is detected.** See [wake-word.md](wake-word.md).
2. **The speaker is identified** against enrolled voices. See
   [speaker-identification.md](speaker-identification.md).
3. **Permissions are resolved.** The assistant acts as that person. An
   unrecognised voice carries on as a guest, at guest level, with a
   Guest chip, unless guests are not allowed on that device or in the
   household. Both switches count: an unrecognised voice carries on as a
   guest only when the assistant is a guest assistant and guests are
   allowed on the device and in the household. Any other assistant gives
   a short refusal, such as "Sorry, I don't recognise your voice", and
   does nothing. The refusal is how it works for now: a voice can go
   unrecognised for innocent reasons, such as distance or a mask, so
   this will be looked at again. A wrong match is reported, not
   corrected, and the conversation then carries on as a guest. See
   [speaker identification](speaker-identification.md).
4. **One device answers.** If several devices heard the wake word, exactly
   one responds: the one that heard it loudest and clearest, which is
   usually the one the person is nearest to. The choice is one replaceable
   step, so that a weighting per device can be added later, for a device
   that hears well from a corner. The wake word gives only a score for how
   well it was heard, so the device with the highest score answers; on a
   tie, the one that heard it first.

A voice that is not matched with enough certainty counts as unrecognised.
There is no in-between level and no fallback such as a PIN. If this goes
wrong too often, speaker identification itself is improved.

Three words work without the wake word, each only in its own situation:

| Word | When |
|---|---|
| "Stop" | While a timer or an alarm rings on that device |
| "Stop" | While the assistant is speaking |
| "Snooze" | While an alarm rings on that device |

A follow-up without the wake word is possible only when the assistant's
reply asked for it, or just after a household device has spoken a
notification. See [reply tags](reply-tags.md).

Every decision to wake or to ignore is logged with its reason, stored in a
table in the server's database, and shown in the [admin panel](../clients/web-admin.md).

Any client can be typed to. In a signed-in personal session, typing
skips steps 1 and 2, because the owner is known. A guest who types on a
voice page that is not set up stays a guest, and the server's permission
check applies guest permissions. See [the voice
page](../clients/web-voice.md).

## Why it is designed this way

In the earlier voice assistant it is hard to tell why an assistant did or
did not answer. A survey of its code found the causes:

- there is no wake-word detector; a wake is a match on transcribed text;
- the decision is spread over about nine places and four layers of
  settings;
- windows in which no wake word is needed open implicitly and stack up;
- nothing is recorded when an utterance is ignored;
- nothing arbitrates when several devices hear the same phrase.

See [the reference](../../../reference/existing-voice-assistant.md).

This leads to four rules:

- **One place decides.** The state machine is the only thing that starts
  or ends listening.
- **Every transition is recorded,** including the reason an utterance was
  ignored.
- **Windows are explicit.** If a follow-up needs no wake word, that is a
  named state with a visible end.
- **Settings stay shallow.** The effective behaviour of a device can be
  shown on one screen.

## The states

Each device that can listen is in exactly one state. The server holds
the state and is the only thing that changes it.

| State | What happens | Leaves when |
|---|---|---|
| Idle | The device listens only for wake words | A wake word is heard |
| Choosing a device | The server waits a short moment, about 200 ms, for other devices that heard the same wake word, and picks the one that heard it best | A device is picked; the others go back to idle |
| Refusing | After listening, a non-guest assistant tells an unrecognised voice it cannot help | The refusal has been spoken |
| Listening | The request is turned into text. At the same time the voice is compared with enrolled voices, using the wake word and the request together, so that identifying does not delay the answer. On a desktop that always listens, the owner's voice is checked on the wake word only | The person stops talking, or says nothing for 8 seconds after a lone wake word (a setting of the assistant), which is logged as a false wake. The same time ends Listening after talking over the answer with nothing said. A closed connection ends any state in Idle |
| Thinking | The AI provider works and may call tools | An answer is ready, or it fails |
| Speaking | The answer is spoken and any screen is shown | It finishes, or the person says "stop" or talks over it |
| Follow-up | The device listens without the wake word for a short time. After "keep listening" anyone may answer, with the permissions of the person who started | Someone speaks, or the time runs out |
| Ringing | A timer or an alarm rings; only "stop" and "snooze" are heard | It is stopped or snoozed |

```text
Idle -> Choosing a device -> Listening and identifying -> Thinking -> Speaking -> Idle
                                       |                                 |
                                       v                                 v
                                   Refusing -> Idle                  Follow-up -> Listening
                                                                         |
                                                                         v
                                                                        Idle
```

- **Follow-up** is entered after a reply with the "keep listening" tag,
  and after a household device has spoken a notification.
- **The speaker may be known only after the request ends.** The request
  goes on to Thinking at once. An answer that is ready waits until the
  speaker is known, and an unrecognised voice that may not carry on as a
  guest is refused, also from Thinking. If no result comes within 2
  seconds, the voice counts as unrecognised. The time is a setting for
  the whole home, 2 seconds by default, and a device can have its own
  value that overrides the home's.
- **Typing** enters at Thinking. In a signed-in personal session the
  owner is known; a guest who types stays a guest.
- **The steps are separate parts.** Each can be changed, replaced or
  reordered without rewriting the others, so the pipeline can be tuned.
- **A conversation** is the chain of turns that follow each other. Its
  context is kept as long as the conversation is remembered, see
  [assistants](assistants.md).
- **Every change of state is logged,** with the device, the assistant,
  the person if known, and the reason. A wake that ends in Listening with
  nothing said is logged as a false wake. The count per device, against
  the target of less than one a day, is worked out from this summoning
  log (see [wake word](wake-word.md#measuring-wakes)). A follow-up
  window that ends with nothing said, after a request that succeeded, in
  silence or after sound that held no words, is not a false wake. It is
  logged as "follow_up_timed_out" and is not counted.
- **A device that is not picked** logs "another device answered".
- **Talking over the assistant** stops the answer and starts a new turn.
  That turn keeps the permissions of the person who started, as in a
  follow-up.

## How a conversation closes

- **A call started with a button (`call.start`) stays open until the
  person ends it.** For the whole call the assistant listens without a
  wake word. Whether the setting below also applies to it is an open
  question. See [assistants](assistants.md).
- **A conversation started by the wake word ends** by a spoken end
  ("stop", "goodbye", which the assistant answers with the `[[end]]`
  tag), by a long silence with no reply, or with an End button where the
  device has one (a reading). How long the silence is, and who sets it,
  is an open question below.
- **How it goes on is a setting per household,** with an override per
  device (a reading). "Continuous": it stays open and listens without the
  wake word until a long silence or a spoken end. "The assistant
  decides", the default: after each answer the conversation ends, unless
  the reply carries the keep-listening tag, `[[listen]]` (see [reply
  tags](reply-tags.md#follow-up-without-the-wake-word)), as for a
  knock-knock joke.
- **The server holds the state,** as it holds every state.
- **Closing returns the device to its idle screen.** A question to approve that is still unanswered stays in
  Notifications. See
  [notifications and routing](../server/notifications-and-routing.md).
- **There is no close-time setting, no winding-down state and no
  two-minute memory after a close** (a reading). They were made for a
  conversation that closes after a fixed time of silence.

## Sounds of a conversation

Our own tones in a conversation, such as the one when an assistant
starts to listen, are off unless a person switches them on, for a
device. Every other sound, such as a timer ending, is on unless
switched off. The screen shows what happens, so the tones are not needed
to follow it. The tones are bundled with the client. See
[design tokens](../design-tokens.md). The assistant's spoken voice is
not one of these tones.

## Ways to start talking on a desktop

A desktop offers several ways, and a person uses whichever suits:

| Way | How |
|---|---|
| Wake word | As on any device |
| A shortcut or a launcher action | Wakes the assistant and makes it listen, with no wake word |
| Listening always | The desktop listens while the person works, and the assistant answers when it is spoken to. A person switches it on |
| Typing | In the launcher |

A shortcut also mutes the microphone for the assistant.

- **Push-to-talk with the global shortcut is the default way to start on
  a desktop.** No keys are set for it at first; a person chooses them in
  the settings of the desktop client. Always listening is switched on by the person.
- **A desktop that listens always still needs the wake word,** and
  accepts only its owner's voice, by
  [speaker identification](speaker-identification.md).
- **The owner's voice is checked on the wake word only.** A follow-up
  after a "keep listening" tag may come from anyone, as on any device.
  Once the conversation ends, the wake word is needed again, and the
  owner's voice with it.
- **It listens only while the computer is unlocked.** Keeping an account
  unlocked only skips the passcode at unlock. It does not make the
  desktop listen while the computer is locked.
- **It pauses while another application records from the microphone,**
  such as a call. On Linux the client watches PipeWire for capture
  streams. It is assumed that call applications mark themselves as
  recording.

## Open questions

- Reading: a desktop that always listens does so only while the computer
  is unlocked. Where a computer holds several accounts, the passcode is
  asked at each unlock, unless a person chooses to keep their account
  unlocked, which is off by default.
- Reading: a conversation started by the wake word ends by a spoken end
  ("stop", "goodbye", which the assistant answers with the `[[end]]`
  tag), by a long silence with no reply, or with an End button where the
  device has one.
- Reading: how a wake-word conversation goes on is a setting per
  household, with an override per device. "Continuous": it stays open and
  listens without the wake word until a long silence or a spoken end.
  "The assistant decides" (the default): after each answer the
  conversation ends, unless the reply carries the keep-listening tag,
  `[[listen]]` (decisions 87 and 88), as for a knock-knock joke. This
  agrees with 88 and 1429 and adds the continuous mode; it narrows 1455
  for wake-word conversations in the default mode.
- Reading: the close-time setting, the winding-down state and the
  two-minute memory after a close are removed.
- Who sets the time after which a conversation on a personal device
  closes? The design says the close time is set by an admin, since
  household devices are managed by admins. Personal devices now close
  too, and the text does not say who sets their time. For now a personal
  device uses the same time as a household device. Falls away if the
  reading on removing the close time stands.
- How long before a conversation closes does the character start winding
  down? The design says "shortly before". Until the final time is set
  after it is seen on a device, the server wiring passes 5 seconds.
  Falls away if the reading on removing the close time stands.
- Does the household/device setting also apply to a call started with a
  button (`call.start`), or does a button call always stay open until
  End, as decision 1454 and the built Call messages do? a) A button call
  always stays open until End. b) The setting applies to button calls
  too.
- How long is the "long silence" that ends a conversation, and who sets
  it, now that the close-time setting is removed? a) One fixed time in
  the code. b) A setting per household with an override per device, next
  to the conversation mode. c) Per assistant, like the other timings
  (decision 160).
- In the continuous mode, may anyone in the room answer without the wake
  word, as after "keep listening" (decision 99), or only the person who
  started? a) Anyone. b) Only the person who started, checked by voice.
  Suggested answer: a) Anyone, as after "keep listening" (decisions 99
  and 754).
- How long are the rows of the summoning log, the access-log entries and
  the settings audit entries kept, and is speech without a wake word on
  an idle device stored at all? Every event is now one row, and nothing
  is deleted. The access log and the settings audit log are decided
  together with this.
- The design counts a wake that the person cancelled as a false wake.
  Summoning has no cancel path yet, so that kind is never recorded as a
  false wake in the summoning log. When is it added?
  Suggested answer: when the summoning design gets its cancel event; the
  summoning log then records it as a false wake.
