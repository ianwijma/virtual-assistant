# Voice and background work in the harness

What speech needs around the loop, the ways to cover a wait, work that
runs without a conversation, and tracing. Part of
[the harness design](README.md). When an assistant listens and answers
is in [summoning](../voice/summoning.md).

Status: draft.

## Design

### How fast it can be

Measured, see [research](research.md): with a subscription the first
word comes after 0.67 to 1.2 seconds, and a turn that calls a tool
takes 2 to 5 seconds. Neither subscription tool brought a command such
as "set a timer for five minutes" under one second; a local model was
not measured. The measures below are in the order of what they save.
Measures 1, 6 and 7 are not in the first release.

| Measure | What it saves | Who does it |
|---|---|---|
| 1. A fast path that answers simple commands without the model | A command is done in 0.3 to 0.8 seconds instead of 2 to 5 | Home Assistant |
| 2. Speech starts at the first part of a sentence | Home Assistant's first speech went from 6.6 to 0.5 seconds | Home Assistant, LiveKit, Pipecat |
| 3. Deciding that a person has finished from how they speak, not from a fixed silence | About half a second | LiveKit, Pipecat |
| 4. Preparing an answer at the early end of turn | Up to 0.35 seconds | LiveKit, Pipecat; decided for us in [speech to text](../voice/speech-to-text.md) |
| 5. A tool that runs on while the assistant already answers | The person hears something at once | LiveKit, Pipecat |
| 6. A fast model in front that hands hard questions to a slow one | The slow model's first word on ordinary talk | Pipecat, LiveKit, OpenClaw |
| 7. A sound or a short word while thinking | Nothing; the wait feels shorter | LiveKit, Pipecat |

### The fast path

There is no fast path in the first release: every command is answered
with the AI model. Once the voice loop runs, commands are measured
against the [speed targets](../voice/README.md#speed-targets), and the
fast path comes after the first release if they miss them. Its price is
that commands are understood by fixed patterns, in each language. It
works as follows.

- **Simple commands are matched without the model,** before the model
  is asked, such as a timer or a list. There is no smart-home control
  in the first release, see [modules](../modules/README.md). Home
  Assistant does this, and on
  a Raspberry Pi 5 a command takes about 150 ms.
- **It still passes the gateway.** A matched command is a tool call like
  any other, as the person speaking.
- **What it did goes into the history,** so the model knows it at the
  next turn.
- **What is not matched goes to the model.**
- **A short sound can replace a spoken answer** when the result is
  plain, as Home Assistant does for a light in the same room.

### Covering a wait

- **What is decided:** on a screen the character shows the thinking
  state while the AI model works, see
  [character control](../voice/character-control.md). The first set of
  sounds has no thinking sound, see
  [design tokens](../design-tokens.md).
- **Nothing else covers the wait in the first release.** Beside the
  character showing that it is thinking, there is no sound and no
  spoken word. A thinking sound, when nothing was said after about a
  second, is added if use shows that the wait is felt.
- **A tool that takes long runs on** while the assistant says that it is
  working on it, and tells the result when it comes. The model is told
  not to repeat what was already said.
- **A tool says whether it can be stopped** when the person interrupts,
  or runs on.

### A fast model in front of a slow one

For later. A small, fast model holds the conversation and has one tool:
hand this to the strong model. The strong model, such as Claude Code,
answers in the background, and the fast one tells the person.

This would give one assistant two providers, which changes decision 80
("each assistant uses exactly one"). It is not built until that is
decided.

- Pipecat tested this and found no wrong choice in 375 turns, with the
  fast model answering in 12 to 15 words while the strong one worked.
- OpenClaw does it for its talking mode.
- It makes a subscription usable for speech without waiting for it.

### What is said and what is shown

- **The assistant is told that it speaks:** short sentences, no lists or
  marks, numbers and dates as words.
- **One reader of the stream** takes the model's words apart as they
  come: words to the speech, [reply tags](../voice/reply-tags.md) to
  the character, and the whole, tags included, to the history. After an
  interruption the history keeps only the clauses the person heard, see
  [text to speech](../voice/text-to-speech.md). A tag that arrives in
  two pieces is held back until it is complete.
- **A screen is sent as a tool call,** not inside the words. It is
  always written as the input of one of our tools, for every provider,
  so a wrong screen comes back as that tool's error and the words for
  speech stay apart from it. No framework that was read makes speech
  and a screen from one answer in another way. The model writes the screen in A2UI's "Express", which
  the server compiles and checks, see [A2UI](../a2ui.md).

### Several people, devices and assistants

- **Every item names who spoke.** Home Assistant's history has no field
  for this; ours has, with how sure the server is.
- **A conversation belongs to an assistant and a person,** not to a
  device, as [assistants](../voice/assistants.md) decides.
- **One turn at a time in a conversation.** Words that arrive while a
  turn runs are added to it, or wait, or interrupt it.
- **Moving a running call to another device** is done by no project
  that was read. Later.

### Work without a conversation

Scheduled work and work started by an event, such as a new email, run
as a conversation of their own.

- **A run has a place to deliver to:** a device to announce on, or a
  notification, see
  [notifications and routing](../server/notifications-and-routing.md).
- **A run can end with "nothing to report",** and then says nothing.
  OpenClaw and Hermes Agent both have a word for this.
- **A run asks through an approval or a question,** and waits, as
  [approvals](../server/approvals.md) decides.
- **A run has limits:** steps, time, and the same call repeated. No
  project that was read limits what one person may spend. Open: whether
  there is a limit for each person and each run, and who sets it. See
  the open questions.

### Tracing and testing

- **Every turn carries time marks:** end of speech, end of turn, first
  word from the model, first sound, each tool's start and end. The
  earlier voice assistant had this, and it is kept.
- **Every turn is written as a list of events that can be played
  again,** to find out why an answer was slow or wrong.
- **A small set of recorded conversations is played** when the model or
  the prompt changes, and checks that the right tool was chosen. This
  is written when the first model is changed, not before.

### Small local models

- **The fast path, once it exists,** so a small model is asked less.
- **Few tools, and a short prompt.**
- **A list of things that stays the same, and a tool to ask their
  state,** as Home Assistant does. The list can then be kept ready.
- **Models of four billion parameters or fewer are not reliable for
  tools.** On Home Assistant's test, an 8-billion model chose right in
  83% of cases, a 4-billion one in 72%, a 1.7-billion one in 36%.
- **The model is kept loaded,** and its window is set on purpose; see
  [backends](backends.md).

## Open questions

- After the first release: is a fast model put in front of a slow one,
  so that a subscription can be used for speech without waiting for it?
  This would change decision 80, since an assistant would use two
  providers.
- Is there a limit to what one person, or one piece of background work,
  may use of the AI in a day, and who sets it?
- After the first release, with spoken vendor turns: what happens when a
  spoken vendor turn (a turn that Claude Code or Codex runs for the
  assistant) is cut short? Our store keeps only what was heard; the
  vendor keeps the whole answer. Options: (a) nothing in part 8 of
  "Claude Code and Codex"; (b) the next turn's input starts with a note
  of what was heard.
  Suggested answer: (a) now, (b) when spoken vendor turns are built.
- To research: which share of what a household says the fast path can
  handle. Home Assistant publishes no number. Only needed if the fast
  path is wanted.
