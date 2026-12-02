# The harness

The part of the server that lets an AI model act: it asks the model,
runs the tools the model calls, gives the results back and asks again,
until there is an answer. Part of
[the technical design](../README.md).

Status: proposal. The server has its own harness, with outside tool
servers (MCP) and long-term memory supported by design; that is decided
(decision 966 in [decisions](../../../decisions.md)). What it consists
of is proposed in the files below, from research done on
1 December 2026 into the code of Codex, Goose, Pi, OpenCode, Hermes
Agent, T3 Code, Vibe Kanban, Zed, Home Assistant, LiveKit Agents,
Pipecat and OpenClaw.

## Design

- **The server has its own harness, written in Rust.** No existing
  harness is adopted as the base. What was compared, and what was
  measured, is in [research](research.md).
- **It is made for a household that talks.** It knows who is speaking,
  keeps each person's memory apart, and is built around speech: being
  interrupted, answering early, and covering a wait.
- **It supports outside tool servers and long-term memory.** Both are
  designed in from the start, and neither has to be in the first
  release.

## Proposal: what the harness consists of

```text
   speech, typing, background work
                 │
        ┌────────▼─────────┐
        │   conversation   │  turns, interruption, answering early   voice.md
        ├──────────────────┤
        │       core       │  the loop, events, history              core.md
        ├────────┬─────────┤
        │ memory │  tools  │  memory.md        tools.md, skills.md
        ├────────┴─────────┤
        │     backends     │  the models behind it                   backends.md
        └──────────────────┘
   our own loop: OpenRouter, Ollama     the vendor's loop: Claude Code, Codex
```

| Part | What it is | File |
|---|---|---|
| Core | The loop, the events it sends, the history of a conversation, stopping and discarding a turn | [core](core.md) |
| Backends | One interface with two kinds of model behind it, and how the vendors' tools are kept running | [backends](backends.md) |
| Tools | How a tool is defined, the order of the gateway's checks, outside tool servers, and safety in a home | [tools](tools.md) |
| Skills | Instructions an assistant can load, and other ways to extend it | [skills](skills.md) |
| Memory | Keeping a long conversation short, and what is remembered for longer | [memory](memory.md) |
| Voice and background work | What speech needs around the loop, ways to cover a wait, work without a conversation, and tracing | [voice](voice.md) |
| Research | The harnesses that were compared, the measured delays, the terms of the subscriptions | [research](research.md) |

### Two kinds of backend

A subscription to Claude or ChatGPT can be used only through the
vendor's own tool, and that tool runs its own loop. So the harness has
one interface with two kinds of backend behind it:

- **Our loop.** For OpenRouter and Ollama the harness runs the loop
  itself and has full control: the prompt, the memory, stopping and
  discarding.
- **The vendor's loop.** For Claude Code and Codex the vendor's tool
  runs the loop, stripped of its own tools and prompt, and calls back
  into our gateway for every tool. We keep the tools, the gateway, the
  memory we add to a turn, and the events.

Everything above the backends is the same for both: the conversation,
the tools, the gateway, the memory and the events a device receives.

In the code that exists, the model interface is the `AiProvider` port in
`crates/core/src/ports/ai.rs`, and a tool is the `Tool` port in
`crates/core/src/ports/tool.rs`. Until the agent runtime is decided, the
first working path uses one provider through `genai` behind
`AiProvider` (decision 847, see
[AI providers](../server/ai-providers.md#the-first-working-path)). How
the proposal fits these ports is in [backends](backends.md).

### How big it is

The size of each part was counted in the harnesses that were read. It
shows what is small and what is not.

| Part | In the smallest harness that has it | In the largest |
|---|---|---|
| The loop itself | 700 lines (Goose) | 16,000 (Hermes) |
| Stopping and steering | 50 (Pi) | over 1,000 (Codex) |
| Putting the prompt together | 200 (Pi) | 8,600 (Codex) |
| Keeping a conversation short | 1,500 (OpenCode) | 13,000 (Hermes) |
| Saving conversations | 2,000 (Pi) | 62,000 (Codex) |
| Driving Claude Code from Rust | 4,500 (Vibe Kanban) | 16,500 (T3 Code) |
| Driving Codex from Rust | 5,900 (Vibe Kanban) | 10,000 (T3 Code) |

The loop is the small part. The work is in driving the vendors' tools,
in the quirks of each model provider, and in what speech needs.

### What is built first, later and not at all

| | Parts |
|---|---|
| **First** | The loop with our own tools behind the gateway. The events. Stopping a turn and keeping only what was spoken. The two kinds of backend. A step limit. Time marks on every turn |
| **Later** | Outside tool servers. Skills that are instructions. Long-term memory. Keeping a long conversation short. A fast model in front of a slow one |
| **Not built** | Assistants that start other assistants. Everything made for writing code: plans, file changes, a shell. Skills that run scripts, until there is a safe place to run them. A plugin format |

### Lessons the other harnesses learned

These recur across the code that was read, and the design follows them.

1. **Never change the start of the prompt; add to the end.** A model
   provider keeps the start of a prompt ready as long as it is the same,
   and that is what makes an answer fast.
2. **Every tool call gets exactly one result,** also when the turn is
   stopped or the server restarts.
3. **A tool call from an answer that was cut off is not run.**
4. **When interrupted, keep what was said and tell the model** that it
   was interrupted.
5. **Start a tool as soon as its call is complete,** while the model is
   still writing.
6. **Try again only before the first word.** After that, a second try
   would say things twice.
7. **Keep the core small.** New abilities are added at the edges.

## Open questions

- Agree to the proposal above and in the files it lists.
- Reading: "our own harness" is read as: our own loop, tools, gateway
  and memory for every provider, with Claude Code and Codex kept as
  backends that run their own loop, since a subscription cannot be used
  any other way.
- Where does the harness live in the code: is it the code the packages
  already build (the conversation in the server, the gateway in the
  modules crate, the vendor tools in the AI crate), grown in place, or
  a crate of its own?
  Suggested answer: grown in place; no crate and no package of its own
  before the first working product.
