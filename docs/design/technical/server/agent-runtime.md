# The agent runtime

How an AI model calls the tools of a module: what runs the loop of
"ask the model, run a tool, give the result back, ask again", and how
skills and outside tool servers fit. Part of
[the server design](README.md).

Status: proposal, from research done on 30 November 2026. Nothing in
this file is decided until the owner agrees to it.

Words used here:

- A **harness** is a program that runs that loop around a model. Claude
  Code and Codex are harnesses. So are Goose and OpenCode.
- **MCP**, the Model Context Protocol, is the common way to offer tools
  to a harness.
- **ACP**, the Agent Client Protocol, is a common way for one program to
  drive a harness.
- A **skill** is a folder with a `SKILL.md` file: instructions for the
  model, sometimes with scripts.

## Proposal: one tool layer, and the vendor's harness where there is one

```text
                        the server
  conversation ──► agent runtime ──► one of three drivers
                        │              ├─ Claude Code   (the vendor's harness)
                        │              ├─ Codex         (the vendor's harness)
                        │              └─ our own loop  (OpenRouter, Ollama)
                        ▼
                    the gateway ──► module tools ──► the system
```

### The tools are defined once

- **A tool is defined once, in the shape MCP gives a tool:** a name, a
  description for the model, its inputs as a schema, and whether it only
  reads. Every driver gets the same definitions.
- **The gateway is the only thing that runs a tool.** Whichever driver
  asks, the call arrives at the gateway of
  [modules](../modules/README.md), which checks who is speaking, whether
  the assistant has the module, and the risk of the tool.
- **The risk of a tool is our own field.** MCP has four hints (reads
  only, destroys, repeatable, reaches outside). Our five risks (read,
  change, message, money, security) do not fit them, so the risk is kept
  in the tool's extra data. The "reads only" hint is filled in too, and
  it is what allows a tool to run early, see
  [speech to text](../voice/speech-to-text.md).
- **An approval is a tool call that waits.** The gateway holds the call
  open until the person answers, as [approvals](approvals.md) describes.
  The harness needs no approval feature of its own, and its own is
  switched off.
- **The harness never learns who is speaking.** A harness has no notion
  of several people at one device. The server knows which conversation a
  tool call belongs to, and so which person, because it started that
  conversation itself.

### Claude Code and Codex are driven, not rebuilt

For a subscription, the vendor's harness runs the loop. We do not write
a loop for these two providers. This is the same shape T3 Code and
OpenCode's "Claude Agent" provider use.

- **The server speaks each vendor's own protocol,** from Rust, to a
  process it keeps running:
  - Claude Code: lines of JSON over the process's input and output.
  - Codex: its app-server, which is JSON-RPC over the same kind of pipe.
- **The process stays alive between turns.** Starting Claude Code fresh
  for each request was measured at about 12 seconds; a running process
  avoids that.
- **The harness is stripped to our tools.** Its own tools (shell, file
  editing, web search) are switched off, its system prompt is replaced
  by the assistant's, and it reads no project or user settings. Both
  harnesses allow this, with one point unverified, listed below.
- **Our tools are answered on the same pipe.** Both protocols let the
  program that drives the harness answer tool calls itself. No second
  process and no network port is needed.
- **The memory of a conversation stays ours.** The harness keeps a
  session only as long as the server remembers the conversation, see
  [assistants](../voice/assistants.md), and stores nothing on disk.
- **ACP is not used at first.** For Claude Code and Codex it needs an
  extra adapter written in TypeScript, which puts Node on the server
  and adds 150 to 250 MB of memory for each. As measured below, it costs
  Claude Code no time and Codex about half a second. It also hides the
  controls we need for stopping and discarding a turn. It is the way to
  add "any other harness" later, and the alternative to this proposal
  is under "Open questions".

### OpenRouter and Ollama get a small loop of our own

Neither has a harness of its own. A general harness could be pointed at
them, but the research speaks against it for a voice assistant:

- **A harness sends a long prompt before every answer.** On a small box
  a local model reads about 60 to 100 words a second, so a harness's
  own instructions cost tens of seconds whenever they are not cached.
  One report has OpenCode on Ollama taking minutes for "2+2".
- **Harnesses expect a large context window,** 64,000 tokens or more.
  Ollama's default on modest hardware is 4,000.
- **Voice products do not sit on a harness.** Home Assistant, Pipecat
  and LiveKit each run a thin loop of their own over a fast model, and
  add MCP as a source of tools. The one project that puts a harness
  behind a voice keeps it as a slow helper that a fast model calls.
- **The gateway is ours in any case.** No harness knows about speakers,
  so adopting one does not remove the part that is real work.

So for these two providers the server runs its own loop, built on an
existing Rust library for talking to models (rig is the first
candidate, genai the second) and on rmcp, the official Rust library for
MCP. The loop itself is a few hundred lines. The work is in the parts
around it: stopping a turn, fitting the memory into the context window,
and the quirks of each provider.

### Skills and outside tool servers

These are after the first release. The design leaves room for them:

- **A skill that is instructions only works in every driver.** The
  assistant is told the name and description of each skill, and a tool
  loads the full text when it is needed. Claude Code and Codex read the
  same folders natively.
- **A skill with scripts needs a shell.** We give the model no shell, so
  such a skill is not offered, until a sandbox exists.
- **An outside MCP server is an install by an admin.** Its tools pass
  the same gateway. An admin sets their risk at install, they never run
  early, and a change to its list of tools needs approval again. A tool
  server can steer a model through what it returns, so this is a real
  risk and not a formality.
- **Claude Code plugins** work only inside Claude Code and are not
  planned.

### What the research found on the terms

This shapes which providers can be offered, and to whom.

- **Claude subscription.** Anthropic's terms allow "an end user" to sign
  in to "the unmodified Claude Code binary with their own Claude
  subscription". They forbid a product to offer the Claude sign-in
  itself, to store or pass on the credentials, or to route requests
  through a plan "on behalf of their users". Products built on the
  Agent SDK "should use API key authentication". Limits assume
  "ordinary, individual usage", and running Claude Code in a product
  needs Anthropic's commercial terms.
  - What fits: an admin installs the unmodified tool and signs in
    through the tool's own sign-in, as
    [AI providers](ai-providers.md) already says. The server must never
    hold the token itself.
  - What is unclear: a household where several people and guests talk
    through one person's plan, and a box that is sold.
- **Codex subscription.** Codex is open source under Apache-2.0 and can
  be shipped. But its documentation says sign-in through the app-server
  "has never been permitted for commercial or hosted services". OpenAI
  has an official programme, "Sign in with ChatGPT", which lets an
  application use a person's plan directly, without the Codex tool. It
  needs a registration.
- **An API key is always allowed,** for both harnesses.

## Measured

Measured on 30 November 2026 on a 16-core x86 machine, with Claude Code
2.1.332 and Codex 0.166.0, three to six runs each. The time is from the
message being sent to the first word of the answer. The charts are in
[the latency report](../../../reference/agent-harness-latency.html).

| Set-up | A new process | A running process |
|---|---|---|
| Claude Code as installed | 7.1 s | 1.6 s |
| Claude Code, stripped, Sonnet | 4.1 s | 0.67 s |
| Claude Code, stripped, Haiku | 4.3 s | 0.92 s |
| Codex app-server | 4.8 s | 1.2 s, and it varies from run to run |
| Claude Code through its ACP adapter | | 1.6 s |
| Codex through its ACP adapter | | 1.7 s |
| Goose driving Claude Code over ACP, Haiku | | 0.94 s |

- **A process must be kept running.** A new process costs 4.1 to 7.1
  seconds before the first word, also when stripped.
- **Stripping matters.** Claude Code as installed sends about 45,000
  tokens before the person's words; stripped it sends about 1,100.
- **Nothing reaches half a second.** The fastest is 0.67 seconds, before
  speech is made from the text.
- **A turn that calls one tool** takes about 2.1 seconds to the first
  word with Claude Code and about 4.8 seconds with Codex.
- **Starting up and memory:** Goose is ready in 0.23 seconds and uses
  137 MB; the Codex app-server 0.3 seconds and 274 MB; a running
  stripped Claude Code uses 200 MB. Goose with Claude Code behind it
  uses 760 MB in six processes.

## Hermes Agent, looked at for long-term memory

Hermes Agent, by Nous Research, was looked at on 1 December 2026 as a
possible base, for its long-term memory. It is not proposed as the base:

- **It is a whole assistant product in Python,** with its own gateway,
  scheduler and message channels. It is under the MIT licence.
- **Its memory is not kept per person.** Everyone who talks to one
  profile shares one memory. Our memory must be per person, see
  [assistants](../voice/assistants.md).
- **Its own prompt cannot be replaced in full,** and is about 11,000
  tokens. It is ready in about 1.5 seconds and uses 177 MB.
- **Its Claude route reuses the sign-in of Claude Code,** and works only
  with extra usage that is paid for.
- **Its reputation for memory is not backed by a measurement.** The
  scores that go around belong to memory layers that plug into it.

What is worth taking is in the long-term memory question of
[assistants](../voice/assistants.md).

## Verified and assumed

Verified from the vendors' own documentation and code, on 30 November
2026:

- Claude Code can run without its own tools, with only ours, with a
  replaced system prompt, and can ask the driving program before each
  tool call; such a question can wait without limit.
- Codex's app-server offers threads, turns, stopping a turn, copying a
  thread, and tools answered by the driving program. That last part is
  marked experimental.
- Vibe Kanban, a Rust project under Apache-2.0, drives both harnesses
  this way. T3 Code does the same from TypeScript.
- rmcp has both the server and the client side, and its licence fits
  GPLv3. So do rig and genai.
- The wording of Anthropic's and OpenAI's terms quoted above.

Assumed, or found only in reports by others:

- How fast a local model answers through any harness on a small box.
  The measurements above are with the vendors' own models.
- Whether a turn that was prepared early can be thrown away cleanly in
  Claude Code. Codex can copy a thread for a trial turn; for Claude
  Code this is not documented.
- Whether Codex's file-editing tool can be switched off.
- That a household's use of one plan is acceptable to the vendors.

## Open questions

- Agree to the proposal above.
- How the server is wired to the harnesses. Three ways were compared:
  1. Direct, as proposed: Claude Code and Codex each over its own
     protocol, and a small loop of our own for OpenRouter and Ollama.
     The fastest and lightest, with the most code of our own.
  2. ACP everywhere: one ACP client in the server, and every harness
     behind an adapter. One protocol to write and any harness can be
     added, but it needs Node on the server and costs Codex half a
     second.
  3. Goose in the middle: Goose is written in Rust under Apache-2.0,
     runs its own loop for OpenRouter and Ollama, and drives Claude
     Code and Codex over ACP. One harness for all four providers and
     skills with scripts sooner, at 0.94 seconds and 760 MB with Claude
     Code behind it. Not yet known: whether its own prompt can be
     replaced in full, and how a local model on a small box fares.
- Is 0.67 seconds to the first word, and about 2 seconds for a turn
  with a tool, acceptable for an assistant on a subscription? If not,
  what covers the wait: a short spoken acknowledgement, or a fast model
  in front that calls the harness as a slow tool.
- Is a Claude subscription still offered as a provider from day one,
  given that the terms speak of individual use and of an end user's own
  plan, while a household shares it? And is an Anthropic API key
  offered beside it, as the route the terms clearly allow?
- Is a ChatGPT plan used through the Codex tool, as planned, or through
  OpenAI's "Sign in with ChatGPT" programme, which needs the project to
  register and may need a commercial agreement once hardware is sold?
- After the first release: may a household install skills and outside
  tool servers at all, and is it enough that only an admin may?
- To research, with a small prototype: whether a turn that was prepared
  early can be thrown away in Claude Code and in Codex, how the timing
  holds over a long conversation, and how Goose and our own loop compare
  with a local model on a small box.
- To research: the points listed as assumed above, and whether rig
  streams text while a tool call is still forming.
