# Backends of the harness

The models behind the harness: one interface, two kinds of backend, and
how the vendors' tools are kept running. Part of
[the harness design](README.md). Which providers exist is in
[AI providers](../server/ai-providers.md).

Status: draft.

## Design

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

All eight operations are in the interface. In the package "Claude Code
and Codex", open, start a turn, interrupt, check and throw away (Codex)
are real. Add to a turn, copy and answer refuse until a part needs them.
The backend's abilities report what can be called now, so copying shows
as not possible until it is built, and a caller gates on that.

Answering does not hold a call open: the turn ended when the question
was asked, so the answer starts a new turn and gives back its events,
like starting a turn (decision 970).

Each backend also states what it can do, since they differ:

| It states | Our loop | Claude Code | Codex |
|---|---|---|---|
| Who runs the loop | We | The vendor | The vendor |
| Throwing away a turn | At once | Needs a new process | At once |
| Copying a conversation, what the tool can do | At once | Yes | Yes |
| The prompt | Ours | Ours, replaced | Ours, replaced |
| Keeping a conversation short | We | The vendor, or switched off | The vendor, on request |
| How it gets our tools | Directly | As a tool server | As a tool server |
| Conversations in one process | Any number | One | Any number |

Copying is not built yet: the interface refuses it until a part needs
it (decision 1802).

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
- So the conversation-level interface above is a new interface beside
  `AiProvider`, and `AiProvider` stays as it is. It is added by the
  package "Claude Code and Codex" in a small pull request of its own
  (decision 973).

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
  confirmed turn, would hide that. No project that was read does this.
  Whether a prepared turn can be thrown away in a running Claude Code is
  tried inside the package "Claude Code and Codex"; until then a Claude
  Code backend starts at the real end of the turn.
- **A screen** is always written as the input of one of our tools, for
  every provider, so a wrong screen comes back as that tool's error and
  the words for speech stay apart from it. With a vendor's loop this is
  the only way to send it back in the same turn. See
  [voice](voice.md) and [A2UI](../a2ui.md).
- **The vendor's own features.** They are switched off, not mapped:
  the vendor's tools, its settings and instruction files, its own
  memory, its skills, and its search for tools.

### Our loop: OpenRouter and Ollama

The harness runs the loop of [the core](core.md) over a small interface
to a model: send a prompt, receive words and tool calls as they come.
Two forms cover the providers: the form OpenAI made common, which
OpenRouter and Ollama speak, and Anthropic's.

Both are called by our own clients behind `AiProvider` (decision 1189).
`genai` cannot set Ollama's window size or keep the model loaded per
request. The Ollama client speaks Ollama's own chat interface; the
OpenRouter client speaks OpenRouter's. rig was the other
candidate; it changed its main interface in a recent version.

What each provider needs, as found in the code of others:

| Provider | What the harness must handle |
|---|---|
| Ollama | The size of the model's window can be set only through Ollama's own interface, not the common one. The model must be kept loaded. A tool call may come without an identifier, or as text in a model's own form. Thinking arrives inside the text and must be taken out. Whether a model can call tools is asked from Ollama |
| OpenRouter | Usage must be asked for. A model's thinking must be sent back as it came. Markers for keeping a prompt ready work for some models only. Which company serves a model can be steered |
| Every provider | A tool call arrives in pieces and may be broken: missing parts are repaired, and what cannot be repaired is given back to the model as an error. Some models call one tool at a time. A model without tool calls needs a different way, or is refused |

For OpenRouter:

- **Markers for keeping a prompt ready** go on models whose name starts
  with `anthropic/` or `google/gemini`: on the last system message, and
  on the last message when it is a user or tool message.
- **Usage** is asked for and written to the debug log only. Passing it
  on to the harness is a later change to `AiProvider`, in a small pull
  request of its own, when a part needs the numbers.
- **Which company serves a model** is left to OpenRouter. The client
  keeps a routing setting ready; the server sets none until there is a
  need.
- **A model's thinking** is kept in memory inside the OpenRouter
  client, by tool call id, at most 256 entries, the oldest dropped
  first. There is one store for the whole server process, shared by
  every client, so a later turn that replays an earlier tool call, such
  as an approval turn, finds its thinking. It is lost on a restart.
  Storing thinking with the conversation needs a change to the shared
  `AiProvider` interface and a table, and is a later change of its own.

A list of models and what each can do is taken from models.dev, as
OpenCode and Goose do, with a copy shipped in the server.

### The vendor's loop: Claude Code and Codex

- **Each is driven over its own protocol,** from Rust. Vibe Kanban, a
  Rust project under Apache-2.0, does this: the types for Claude Code's
  protocol are about 450 lines, and for Codex it uses the vendor's own
  Rust library at a fixed version.
- **We write the types for Claude Code's protocol ourselves,** about
  450 lines, and test them against the fixed version of Claude Code.
  Anthropic has no Rust crate, and no community crate had a release
  after April 2026.
- **The types for Codex's protocol come from Codex's own crate,**
  `codex-app-server-protocol`, taken from the Codex repository at the
  same fixed version as the tool. If its dependencies get in the way,
  the types are made from the JSON Schema that Codex writes out. See
  [research](research.md#what-is-reused-and-what-is-written).
- **Our tools reach them as a tool server** on the server itself, with a
  key for each conversation. This is the way T3 Code and OpenCode use.
  Codex can also take tools directly, but marks that as experimental.
  `rmcp` is the MCP crate in the
  [starting list of crates](../repository.md#the-starting-list-of-crates).
  The tool server is built in the package "Claude Code and Codex".
- **ACP is not the interface.** It has no way to go back or throw away
  a turn, it cannot replace the prompt, and it reaches Claude Code and
  Codex only through adapters that others maintain, written for Node.
  It can be added later as a third kind of backend, for any other
  harness; an adapter for one more harness is a few hundred lines.

### Keeping the vendors' tools running

- **Claude Code: one running process for each conversation.** It is
  restarted only when its prompt, tools or model change.
- **Codex: one running process for all conversations.**
- **A process that is not used is closed after 10 minutes,** for both
  tools (decision 1803).
- **The number of running processes follows the memory of the box.**
  Each uses 200 to 360 MB. The cap is the free memory divided by 360 MB,
  and at least 1.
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
- **No call is held open for an approval.** The turn ends when an
  approval is asked, and the answer starts a new one (decision 970).

## Verified and assumed

Verified in the code of the named projects, on 1 December 2026: the
interfaces of T3 Code, Zed, Goose, OpenCode and Vibe Kanban; that Codex
can go back in place and copy a conversation; the provider quirks
listed.

Assumed: that a running Claude Code cannot go back in place; that a
spare process hides the restart; that the vendors keep these protocols
stable enough to follow.

## Open questions

- To research: how a local model on a small box fares with our own
  loop, and whether Ollama keeps the start of a prompt ready between
  requests. Measured in the package "Ollama provider".
- In the package "Claude Code and Codex", part 8 (a vendor turn is a
  turn that Claude Code or Codex runs for the assistant, with our tools
  served to it): what happens when a tool in a vendor turn needs an
  approval? Decision 1225 lets the loop make "one more request without
  tools", which a vendor loop cannot do. Options: (a) the tool server
  asks the approval through the turn (card, waiting call stored,
  decision 990) and answers "approval asked: tell the person and stop";
  the vendor ends in its own words, and the settled answer starts a new
  vendor turn that runs the waiting tool first; (b) for now, an error
  result ("cannot ask an approval yet"), and (a) later; (c) (a), then
  interrupt the vendor turn and say a fixed sentence.
  Suggested answer: (b) in part 8, (a) in a pull request of its own
  after it. (To confirm.)
- What does a vendor turn store in our conversation? Options: (a) the
  person's line and the final answer only; (b) also the tool calls with
  their arguments and results, reported by the tool server to the turn,
  as our own loop does.
  Suggested answer: (a); (b) when a history view needs it. (To
  confirm.)
- What does a conversation start with when it has no vendor session (the
  provider changed mid-conversation, the session was lost, or a resume
  failed)? Options: (a) empty; (b) the first turn's input starts with
  our stored conversation as a plain transcript.
  Suggested answer: (b). (To confirm.)
- After the first release, with spoken vendor turns: what happens when a
  spoken vendor turn is cut short? Our store keeps only what was heard;
  the vendor keeps the whole answer. Options: (a) nothing in part 8 of
  "Claude Code and Codex"; (b) the next turn's input starts with a note
  of what was heard.
  Suggested answer: (a) now, (b) when spoken vendor turns are built.
- In the package "Claude Code and Codex": Codex's own tools that cannot
  be switched off. The design says the vendor's own tools are switched
  off and only our tools are reached, through our tool server. In Codex
  0.174.0 everything is switched off by a setting or refused through
  approvals (commands, patches, asking the user, sub-agents, web
  search), except three things that have no switch: a JavaScript
  sandbox without files or network (`exec`/`wait`), the clock, and
  reading resources of our own tool server. Is Codex used with these
  three still on? Options: (a) yes: they cannot touch files, the
  network or anything outside our tool server; they are switched off
  when a Codex version offers a switch; (b) no: Codex is not offered as
  a provider until a version can switch them off.
  Suggested answer: (a). (To confirm.)
