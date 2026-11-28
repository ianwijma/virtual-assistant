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
   household. Then the assistant gives a short refusal, such as "Sorry, I
   don't recognise your voice", and does nothing. The refusal is how it
   works for now: a voice can go unrecognised for innocent reasons, such
   as distance or a mask, so this will be looked at again. Whether an
   assistant that is not a guest assistant carries on is an open
   question below.
4. **One device answers.** If several devices heard the wake word, exactly
   one responds: the one that heard it loudest and clearest, which is
   usually the one the person is nearest to. The choice is one replaceable
   step, so that a weighting per device can be added later, for a device
   that hears well from a corner.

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

Every decision to wake or to ignore is logged with its reason and shown in
the [admin panel](../clients/web-admin.md).

Any client can be typed to. Typing skips steps 1 and 2, because the
device's owner is known.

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
| Listening | The request is turned into text. At the same time the voice is compared with enrolled voices, using the wake word and the request together, so that identifying does not delay the answer | The person stops talking, or says nothing for a few seconds |
| Thinking | The AI provider works and may call tools | An answer is ready, or it fails |
| Speaking | The answer is spoken and any screen is shown | It finishes, or the person says "stop" or talks over it |
| Follow-up | The device listens without the wake word for a short time | Someone speaks, or the time runs out |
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
- **Typing** enters at Thinking. The device's owner is known.
- **The steps are separate parts.** Each can be changed, replaced or
  reordered without rewriting the others, so the pipeline can be tuned.
- **A conversation** is the chain of turns that follow each other. Its
  context is kept until the pause that ends a conversation has passed.
- **Every change of state is logged,** with the device, the assistant,
  the person if known, and the reason. A wake that ends in Listening with
  nothing said is logged as a false wake.
- **A device that is not picked** logs "another device answered".

## How a conversation on a household device closes

- **It closes after a time without speech.** The time is 30 seconds at
  first. It is set once for the server, and a device can have its own.
  An admin sets it, since household devices are managed by admins.
- **The server holds the timer,** as it holds every state.
- **The character winds down first.** Shortly before the time runs out
  the server sends a winding-down state, and the device shows the
  character winding down. No countdown is shown. The winding down is the
  only sign.
- **Closing returns the device to its idle screen.** A question to approve that is still unanswered stays in
  Notifications. See
  [notifications and routing](../server/notifications-and-routing.md).
- The pause that ends a conversation's memory is a separate setting. See
  [assistants](assistants.md).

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
| Listening always | The desktop listens while the person works, and the assistant answers when it is spoken to |
| Typing | In the launcher |

A shortcut also mutes the microphone for the assistant.

## Open questions

- Whether closing a conversation on a household device also ends its
  memory, or the assistant still remembers it until the pause of two
  minutes has passed, so that the next wake word carries on.
  Recommendation: closing ends the conversation, so there is one
  meaning of "closed".
- Whether an assistant that is not a guest assistant carries on with an
  unrecognised voice as a guest when guests are allowed on the device
  and in the household, or still refuses, since "guest" is a setting of
  the assistant. Recommendation: carry on only when the assistant is a
  guest assistant and guests are allowed, so that both switches count.
- How a desktop that listens always knows that it is being spoken to,
  and not a colleague or a call. This is research still to do.
