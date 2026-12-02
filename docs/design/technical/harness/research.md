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
  command-line tool, Codex included; whether this programme is used
  instead is an open question in
  [AI providers](../server/ai-providers.md).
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

## Open questions

None of its own. The questions that follow from this research are in
the files of [the harness design](README.md) and in
[AI providers](../server/ai-providers.md).
