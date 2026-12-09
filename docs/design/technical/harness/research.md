# What was compared and measured

The harnesses that were looked at before the choice to build our own,
with their measured delays, and what the terms of the subscriptions
allow. Part of [the harness design](README.md).

Status: research, done on 30 November and 1 December 2026. It records
findings and decides nothing.

Words used here: a **harness** is a program that runs the loop of "ask
the model, run a tool, give the result back, ask again" around a model.
**ACP**, the Agent Client Protocol, is a common way for one program to
drive a harness.

## The candidates

| Harness | Written in | Licence | Ready in | Memory | What speaks against it as the base |
|---|---|---|---|---|---|
| Claude Code | closed | Anthropic's commercial terms | 3.4 s | 200 MB | Claude only, and it cannot be shipped |
| Codex | Rust | Apache-2.0 | 0.3 s | 274 MB | Speaks one kind of model interface only, and sends about 20,000 tokens of its own |
| Goose | Rust | Apache-2.0 | 0.23 s | 137 MB | 760 MB with Claude Code behind it, and its own prompt is long |
| OpenCode | TypeScript on Bun | MIT | 1.1 to 2.7 s | 252 MB | Built for coding; its prompt cannot be replaced in full |
| Pi | TypeScript on Node | MIT | 0.4 s | 113 MB | Needs Node on the server |
| Hermes Agent | Python | MIT | 1.5 s | 177 MB | A whole assistant product; its memory is shared, not per person |

What no harness offers, and why the owner chose to build our own
(decision 966 in [decisions](../../../decisions.md)): none knows about several people at
one device, none keeps memory apart per person, none is made for
speech, and each brings a long prompt of its own that a small local
model must read before it can answer.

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

## The terms of the subscriptions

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
    [AI providers](../server/ai-providers.md) already says. The server must never
    hold the token itself.
  - What is unclear: a household where several people and guests talk
    through one person's plan, and a box that is sold. The owner chose
    to offer it anyway: one shared subscription of an admin may serve
    the household, and the admin panel states the risks where the
    sign-in is made (decisions 717 and 751).
- **Codex subscription.** Codex is open source under Apache-2.0 and can
  be shipped. But its documentation says sign-in through the app-server
  "has never been permitted for commercial or hosted services". OpenAI
  has an official programme, "Sign in with ChatGPT", which lets an
  application use a person's plan directly, without the Codex tool. It
  needs a registration. Decision 717 uses every vendor's own
  command-line tool, Codex included, and the programme is not used for
  now. The admin panel states Codex's warning where the sign-in is made
  (decision 969). See [AI providers](../server/ai-providers.md).
- **An API key is always allowed,** for both harnesses. Decision 717
  keeps API keys as the other way.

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

What is worth taking is in [memory](memory.md).

## What is reused and what is written

Looked at on 3 December 2026, from crates.io, docs.rs and the source
repositories, with no prototype. It asks, part by part, whether a Rust
crate could supply a part of the first release, not whether a whole
harness fits. It records findings and decides nothing; the choices that
followed are decisions 986 to 988.

| Part of the harness | Reuse or write | Why |
|---|---|---|
| Talking to OpenRouter and Ollama | Our own clients behind `AiProvider` | Decision 1177. `genai` cannot set Ollama's window size or keep the model loaded per request; it also has no loop and no tool runner. OpenRouter stays on `genai` until its own client is built |
| The loop with tool calls and streaming | Write, about 700 lines (decision 986) | rig's loop (`rig-agent`) is the only close fit, but it runs tools after the model's answer, not while it writes, and brings a second model client beside ours. Goose's loop (`oi-kit-agent`) is an alpha, renamed in November 2026. See [the core](core.md) |
| Running a tool while the model writes | Write | None of the crates looked at does this |
| Stopping a turn, keeping what was spoken | Write | Dropping a stream stops it in `genai` and rig alike. Cutting the history to the words played is ours alone |
| Step limit, guard against repeated calls | Write | A few dozen lines. rig and Goose have a turn budget, but it is tied to their loop |
| The history of a conversation | Write | It needs the speech operations of [the core](core.md) and SQLite (decision 715). rig's memory saves nothing for a stopped run |
| The gateway in front of tools | Write | It knows who speaks and the risk of a tool. None of the crates looked at has this. rig's hooks could deny a call, but only inside rig's loop |
| The MCP client | Reuse `rmcp` | Already on the starting list. Official, Apache-2.0, released 26 November 2026 |
| Driving Claude Code | Write the types, about 450 lines as in Vibe Kanban (decision 987) | No official Rust crate. The community crates are MIT, but each has one maintainer, and none had a release after April 2026, while Claude Code changes often |
| Driving Codex | Reuse Codex's own `codex-app-server-protocol`, at a fixed version from its repository (decision 988) | Not on crates.io from OpenAI; it pulls in about a dozen other Codex crates. Codex can also write the protocol out as JSON Schema |
| A common way to drive both (ACP) | Not used now | `agent-client-protocol` is alive and Apache-2.0, but ACP stays out of the first release (see [backends](backends.md)). Its types are worth using when ACP is added as a third kind of backend |

- **rig** (`rig`, `rig-core`, `rig-agent`): MIT, 0.47.1 of 25 November
  2026, very active. Its loop is a state machine that steps from a model
  call to the tool calls; it builds for the browser, but its MCP part
  does not.
  [README of rig-agent](https://github.com/0xPlaygrounds/rig/blob/main/crates/rig-agent/README.md)
- **genai**: MIT or Apache-2.0, 0.7.6 of 28 November 2026. Requests and
  streams only; the loop is left to the program that uses it.
  [rust-genai](https://github.com/jeremychone/rust-genai)
- **Goose as a library**: the `goose` name on crates.io is an unrelated
  load-testing tool. Goose's own loop was published as `goose-agent`,
  now renamed `oi-kit-agent`, Apache-2.0, 0.1.0-alpha.16 of 25 November
  2026. [oi-kit-agent](https://docs.rs/oi-kit-agent)
- **Codex**: `codex-core` is not published. The crates named
  `codex-protocol` and `codex-app-server-protocol` on crates.io come from
  a fork and stopped at December 2025.
  [Codex app-server-protocol](https://github.com/openai/codex/tree/main/codex-rs/app-server-protocol)
- **Claude Code crates**: `claude-agent-sdk-rs` (MIT, 0.6.4 of
  9 February 2026), `cc-sdk` (MIT on crates.io, no licence named on
  GitHub, 0.8.1 of 3 April 2026), `anthropic-agent-sdk` (MIT, December
  2025). Anthropic has none of its own.
  [claude-agent-sdk-rs](https://github.com/tyrchen/claude-agent-sdk-rs)
- **Others, alive, not a fit**: `swiftide-agents` (MIT, December 2026)
  has a loop inside a library made mostly for search over documents; `async-openai` (MIT) and
  `ollama-rs` (MIT) only send requests, like `genai`.
  [swiftide-agents](https://docs.rs/swiftide-agents)

## Open questions

None of its own. The questions that follow from this research are in
the files of [the harness design](README.md) and in
[AI providers](../server/ai-providers.md).
