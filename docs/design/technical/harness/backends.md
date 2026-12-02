# Backends of the harness

The models behind the harness: one interface, two kinds of backend, and
how the vendors' tools are kept running. Part of
[the harness design](README.md). Which providers exist is in
[AI providers](../server/ai-providers.md).

Status: proposal.

## Proposal

### One interface at the level of a conversation

Every project that was read and that has both kinds of backend puts them
behind an interface for a whole conversation, not for a single request
to a model: T3 Code, Zed and Goose. OpenCode does the opposite for
Claude Code and pays for it: tools run one at a time, and it must
compare histories to stay in step.

What the interface offers:

| Asked of a backend | Meaning |
|---|---|
| Open | Start a conversation with a prompt, a model and our tools |
| Start a turn | Send what the person said |
| Add to a turn | Words that arrive while it runs |
| Interrupt | Stop the turn |
| Throw away | Go back to before a turn |
| Copy | A second conversation from the same history |
| Answer | Reply to a question the backend asks |
| Check | Is it installed, which version, is it signed in |

A backend answers with the events of [the core](core.md).

Each backend also states what it can do, since they differ:

| It states | Our loop | Claude Code | Codex |
|---|---|---|---|
| Who runs the loop | We | The vendor | The vendor |
| Throwing away a turn | At once | Needs a new process | At once |
| Copying a conversation | At once | Yes | Yes |
| The prompt | Ours | Ours, replaced | Ours, replaced |
| Keeping a conversation short | We | The vendor, or switched off | The vendor, on request |
| How it gets our tools | Directly | As a tool server | As a tool server |
| Conversations in one process | Any number | One | Any number |

**How this fits the interface that is built.** The merged `AiProvider`
port, in `crates/core/src/ports/ai.rs`, is for a single request, not a
conversation: `stream` takes the model, the messages and our tools, and
gives back text, tool calls and a stop reason. Dropping the stream
cancels it. It keeps no conversation and does not run tools.

- It fits our loop: it is the small interface to a model described
  below.
- It does not fit a vendor's loop. A vendor's tool keeps the
  conversation in its own process, runs the loop, and calls our tools
  itself. Open, start a turn, add to a turn, throw away, copy, answer
  and check have no place in `AiProvider`, and the stop reason "tool
  calls" never comes back to us.
- So the conversation-level interface above would be a new port, or a
  change to `AiProvider`. Decision 886 lets the thread that needs a
  different shape change the ports in a small pull request.

### What cannot be made the same

- **The history.** With a vendor's loop the vendor keeps the history. We
  can only add to it.
- **Memory.** Changing the prompt of a running Claude Code restarts it.
  So what the assistant remembers is added at the start of a turn, and
  the prompt stays the same. See [memory](memory.md).
- **Keeping the prompt ready.** With a vendor's loop the vendor decides.
  We can only keep the prompt and the list of tools the same, to the
  letter.
- **Throwing away a turn.** In our loop the turn is simply not added.
  Codex can go back in place. Claude Code needs a new process, which
  costs 4 to 7 seconds; a spare process, already started at the last
  confirmed turn, would hide that. No project that was read does this,
  so it must be tried first.
- **The vendor's own features.** They are switched off, not mapped:
  the vendor's tools, its settings and instruction files, its own
  memory, its skills, and its search for tools.

### Our loop: OpenRouter and Ollama

The harness runs the loop of [the core](core.md) over a small interface
to a model: send a prompt, receive words and tool calls as they come.
Two forms cover the providers: the form OpenAI made common, which
OpenRouter and Ollama speak, and Anthropic's.

A library saves writing these. The first working path uses `genai`
behind `AiProvider` (decision 847, and the
[starting list of crates](../repository.md#the-starting-list-of-crates)).
It is kept or replaced when the agent runtime is decided. rig was the
other candidate; it changed its main interface in a recent version.

What each provider needs, as found in the code of others:

| Provider | What the harness must handle |
|---|---|
| Ollama | The size of the model's window can be set only through Ollama's own interface, not the common one. The model must be kept loaded. A tool call may come without an identifier, or as text in a model's own form. Thinking arrives inside the text and must be taken out. Whether a model can call tools is asked from Ollama |
| OpenRouter | Usage must be asked for. A model's thinking must be sent back as it came. Markers for keeping a prompt ready work for some models only. Which company serves a model can be steered |
| Every provider | A tool call arrives in pieces and may be broken: missing parts are repaired, and what cannot be repaired is given back to the model as an error. Some models call one tool at a time. A model without tool calls needs a different way, or is refused |

A list of models and what each can do is taken from models.dev, as
OpenCode and Goose do, with a copy shipped in the server.

### The vendor's loop: Claude Code and Codex

- **Each is driven over its own protocol,** from Rust. Vibe Kanban, a
  Rust project under Apache-2.0, does this: the types for Claude Code's
  protocol are about 450 lines, and for Codex it uses the vendor's own
  Rust library at a fixed version.
- **Our tools reach them as a tool server** on the server itself, with a
  key for each conversation. This is the way T3 Code and OpenCode use.
  Codex can also take tools directly, but marks that as experimental.
  `rmcp` is the MCP crate in the
  [starting list of crates](../repository.md#the-starting-list-of-crates).
- **ACP is not the interface.** It has no way to go back or throw away
  a turn, it cannot replace the prompt, and it reaches Claude Code and
  Codex only through adapters that others maintain, written for Node.
  It can be added later as a third kind of backend, for any other
  harness; an adapter for one more harness is a few hundred lines.

### Keeping the vendors' tools running

- **Claude Code: one running process for each conversation.** It is
  restarted only when its prompt, tools or model change. A process that
  is not used is closed after some minutes.
- **Codex: one running process for all conversations.**
- **The number of running processes follows the memory of the box.**
  Each uses 200 to 360 MB.
- **A process that hangs or crashes** marks its turn as failed. The
  conversation goes on in a new process.
- **The versions are fixed.** A version that was not tested is not
  used, and recorded answers of each tool are replayed in the tests.
  This fits installing the tool on request, as decided in 717: the
  vendor's own signed release, downloaded into a tools folder in the
  server's data. See [AI providers](../server/ai-providers.md).
- **Whether it is signed in** is asked from the tool itself. The server
  never reads or stores the sign-in; the tool keeps its own credential
  file (decision 717). See [research](research.md) for what the terms
  allow.
- **The driver is native only.** It starts processes, so it cannot run
  in the browser, while `crates/ai` is listed among the crates that
  also build for the browser (see [repository](../repository.md)).
- **A tool that waits long** for an approval needs the vendor's time
  limit for tools raised.

## Verified and assumed

Verified in the code of the named projects, on 1 December 2026: the
interfaces of T3 Code, Zed, Goose, OpenCode and Vibe Kanban; that Codex
can go back in place and copy a conversation; the provider quirks
listed.

Assumed: that a running Claude Code cannot go back in place; that a
spare process hides the restart; that the vendors keep these protocols
stable enough to follow.

## Open questions

- Agree to the proposal above.
- To research, with a small prototype: whether a prepared turn can be
  thrown away in a running Claude Code, and whether a spare process
  hides the restart when it cannot.
  Suggested answer: tried inside the package "Claude Code and Codex";
  until then a Claude Code backend starts at the real end of the turn.
- Is `genai` kept for OpenRouter and Ollama, now that the harness keeps
  its own loop (decision 847)?
  Suggested answer: kept, behind `AiProvider`. It is replaced only if
  the Ollama provider package shows that it cannot set the window size,
  keep the model loaded, or handle tool calls without an id.
- To research: how a local model on a small box fares with our own
  loop, and whether Ollama keeps the start of a prompt ready between
  requests. Measured in the package "Ollama provider".
- Claude Code and Codex run their own loop, which does not fit
  `AiProvider`, an interface for one request. Is their backend a new
  interface beside `AiProvider`, or is `AiProvider` changed?
  Suggested answer: a new interface beside it, added by the package
  "Claude Code and Codex" in a small pull request of its own.
- Is a screen always written as the input of one of our tools, so that
  a wrong screen comes back as that tool's error and the words for
  speech stay apart from it? With a vendor's loop this is the only way
  to send it back in the same turn.
  Suggested answer: yes, for every provider.
