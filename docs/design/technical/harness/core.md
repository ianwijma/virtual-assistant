# The core of the harness

The loop, the events it sends, the history of a conversation, and how a
turn is stopped or thrown away. Part of
[the harness design](README.md).

Status: proposal.

## Proposal

### The words

| Word | Meaning |
|---|---|
| Conversation | One person's talk with one assistant. Its text is kept and can be continued; the assistant remembers it for a short time only (decision 964). See [assistants](../voice/assistants.md) |
| Turn | One thing a person said or typed, and everything it causes |
| Item | One entry in the history: what the person said, what the assistant said, a tool call, a tool result, an approval |

### The loop

```text
waiting ──► preparing ──► asking the model ──words──► speech
                              │
                              ├─ tool calls ──► running tools ──► asking the model
                              │                    └─ needs approval ──► waiting for approval
                              ├─ step limit reached ──► one last answer without tools
                              └─ no tool calls ──► done

from any state: interrupted ──► stop the model, stop the tools, keep what was spoken
```

- **A tool starts as soon as its call is complete,** while the model is
  still writing.
- **Tools that only read run side by side.** Tools that change something
  run one after another.
- **Every tool call passes the gateway.** See [tools](tools.md).
- **A turn has a step limit,** and a guard against the same call being
  made again and again. At the limit the model must give its answer
  without tools.
- **A tool call from an answer that was cut off is not run.**
- **A failed request is tried again only before the first word.**

### The events

What the harness tells the rest of the server. About a dozen are enough;
Codex has about ninety, most of them for writing code.

| Event | Used for |
|---|---|
| Turn started | Time marks |
| Text | Feeds the speech, see [text to speech](../voice/text-to-speech.md) |
| Tool call started, tool call done | A sound or a short word while waiting; the chat's history |
| Tool progress | Tools that take long |
| Approval asked | The card and the notification, see [approvals](../server/approvals.md) |
| Trying again | Time marks |
| Conversation shortened | See [memory](memory.md) |
| Usage | Tokens in and out, and how full the model's window is |
| Turn ended | With the reason: done, interrupted, thrown away, failed |

What the server tells the harness: start a turn, confirm or throw away a
prepared turn, interrupt with how far the speech got, add words to a
running turn, and the answer to an approval.

### The history

Speech needs things from the history that a harness for writing code
does not have. Each is one operation.

- **Cut an answer to what was spoken.** When a person interrupts, the
  history keeps the words that were played, not the words the model
  wrote, and marks the answer as interrupted.
- **Throw away a prepared turn** without a trace.
- **Replace the early words by the final words** of what the person
  said.
- **Keep a tool result that needs no answer.** A tool that already acted
  stays in the history with its real result, also when the person
  interrupted, so it is not done twice.
- **Add a late result.** A tool that ran on in the background adds its
  result when it comes.
- **Add an answer that did not come from the model,** see
  [voice](voice.md).
- **Add a note from the server,** such as "the person interrupted".

Each item carries: who spoke and how sure the server is, the device, the
assistant, whether it was spoken or typed, whether it was interrupted,
and the time.

### Answering early

Decided in [speech to text](../voice/speech-to-text.md): at the early
end of turn the assistant starts preparing an answer. In the harness
this is a prepared turn:

- It runs on a copy of the conversation and its words are held back,
  not spoken.
- It is confirmed if the final words, the history and the tools are the
  same as when it started; then its items join the conversation.
- It is thrown away otherwise.

LiveKit Agents and Pipecat both prepare an answer early. Neither runs
any tool before the turn is confirmed: LiveKit lets the model write the
call and runs it after, Pipecat drops the prepared answer as soon as it
wants a tool. Our decided rule, that tools that only read may run early,
goes further than both. In the code a tool states this as its risk,
`Read`, in `crates/core/src/ports/tool.rs`.

### Interrupting

- The model's answer and the speech stop at once.
- A tool that can be stopped is stopped, with a short time to finish.
  A tool that cannot is left to run, and its result is added later.
- Every open tool call gets a result, "stopped" if nothing else.
- The answer is cut to what was spoken, and the model is told.

A home has a television. A short sound such as "mm-hm" does not
interrupt, an interruption needs about half a second of speech, and if
silence follows a false interruption the answer goes on. The numbers are
settled while building.

### Saving

- A conversation is saved as a list that only grows, so a restart loses
  nothing and every tool call can get its result.
- A conversation can be copied, which is what a prepared turn uses.
- It is saved in the server's SQLite database (decision 715), see
  [data and sync](../server/data-and-sync.md).

### What the core does not have

- Assistants that start other assistants.
- Plans, file changes, a shell, or anything else made for writing code.
- More than one way of counting tokens: the model's own count, and a
  rough estimate for what is newer.

## Open questions

- Agree to the proposal above.
- A tool that waits minutes for an approval: does the turn stay open
  until the answer, or does the assistant say that it has asked, end
  the turn, and take the answer up as a new turn when it comes? A model
  provider keeps a prompt ready for about five minutes, so a turn that
  stays open longer answers slowly. The second fits
  [approvals](../server/approvals.md), where the assistant reminds the
  person while they keep talking.
  Suggested answer: the assistant says that it has asked and ends the
  turn; the answer starts a new turn.
- Answering early: neither LiveKit nor Pipecat runs a tool before the
  turn is confirmed. Does our rule stay, that tools that only read may
  run early? And is the result still used when the person recognised at
  the end of the turn is not the person assumed at the early end?
  Suggested answer: the rule stays; a prepared turn is thrown away when
  the person differs.
- The numbers for interrupting: how much speech interrupts, and how
  long a silence lets the answer go on.
  Suggested answer: settled while building, in the package "Voice
  loop", starting from about half a second of speech.
