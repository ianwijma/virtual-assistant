# AI providers

The AI models behind assistants and features, and how one is chosen for a
request. Part of [the server design](README.md).

Status: draft.

## Design

AI is part of the core of the system, not an addition at the end. It
answers assistants, performs actions through module tools, and powers
features such as summaries.

Providers supported from day one:

| Provider | Notes |
|---|---|
| Claude Code subscription | Uses a subscription instead of paying per request |
| Codex subscription | Uses a subscription instead of paying per request |
| OpenRouter | Any model, paid per request |
| Ollama | Local and private; on the server or elsewhere on the home network. On the AI providers page its row has one "Address" field, with http://localhost:11434 filled in, saved with the Save bar; the row then shows "Set up" |

### The first working path

The first working path uses one provider, OpenRouter or Ollama, behind
the `AiProvider` interface. The agent runtime is the server's own
[harness](../harness/README.md). Both providers are called by our own
clients, not by `genai`: `genai` cannot set Ollama's window size or keep
the model loaded per request. The Ollama client speaks Ollama's own chat
interface and lives in `crates/ai/src/ollama`. The OpenRouter client
speaks OpenRouter's chat interface and lives in `crates/ai/src/openrouter`
(decision 1190). `genai` is not in the workspace. Claude Code and Codex
run behind their own interface, beside `AiProvider`, see
[harness backends](../harness/backends.md).

## What the model is told about the device

Each request carries the [capabilities](protocol.md) of the device it
came from: whether it has a screen, whether it can draw A2UI, whether it
can speak. The model shapes its reply to fit, such as a described screen
for a tablet and plain words for a device that only speaks.

## Providers and assistants

- **Several providers can be configured** on the server, by an admin.
- **Each assistant uses exactly one of them.** It is chosen when the
  assistant is set up, to match what the assistant must do. An assistant
  with demanding tools, such as coding, gets a strong model.
- **Nobody overrides it per person or per request.** That would let a weak
  model be put behind tools it cannot handle, with unintended results.
- The step that decides which provider serves a request is kept as one
  replaceable step.
- Ollama is the likely brain of a future hardware box, so the system must
  be fully usable with a local model only.
- **The OpenRouter key is kept in the vault** under the name
  `openrouter_api_key`. The name of the provider and of the model are
  fields of the assistant record, set when the assistant is made (in the
  set-up, and later on the admin page for assistants). There is no
  default model in the code.

## A model that takes too long

A model that stalls never holds its conversation for good. The limits hold
for each time the model is asked, so after each tool they start again.

| What | OpenRouter | Ollama |
|---|---|---|
| The first sign of life | 30 seconds | 60 seconds, as the model may have to load (decision 2439) |
| No sign of life after that (decision 2437) | 30 seconds | 30 seconds |
| Busy, such as thinking, without a word (decision 2438) | 60 seconds | 60 seconds |

- **A piece of a tool call counts as a word:** a card that is being
  written is on its way. Spaces and empty lines alone do not count.
- **The assistant then says "Sorry, that took too long. Please try
  again."** (decision 2440), aloud or in the chat. Words that were said
  already stay, and what a tool did is kept.
- **Claude Code and Codex keep their own limit:** 5 minutes without a sign
  of life. (A reading, to confirm.)

## Where a subscription runs

A Claude or Codex subscription is used through its command-line tool. The
tool runs on the server. It is not installed by default, in any form of
the server: the program, the container image or a sold box. The
[admin panel](../clients/web-admin.md) has a button that downloads and
installs it when wanted, and it carries the tool's sign-in, so an admin
never needs a terminal. Every device can then use it, and nothing depends on a desktop being on.

- **The server downloads the vendor's own signed release** into a tools
  folder in its data. In a container that is on the persistent volume.
- **The download is checked against a pinned SHA-256.** The SHA-256 of
  each platform's download is pinned in our code at the fixed version of
  the tool. The vendor's signature is checked by hand when a version is
  pinned.
- **Each tool has a home folder of its own** under the data folder
  (`<data>/tools/<tool>/home`, set with `CLAUDE_CONFIG_DIR` and
  `CODEX_HOME`), apart from any personal sign-in of the server's user.
  The tool keeps its credential file and settings there.
- **Sign-in is done from the admin panel.** It shows the device code or
  the sign-in link and passes the pasted code to the tool. The tool keeps
  its own credential file.
- **An admin can install a tool, sign in to it, and update it** to the
  new fixed version. Signing out and removing a tool come later, in
  small pull requests of their own.
- **One shared subscription of an admin may serve the household.** The
  owner chose this knowing two risks from Anthropic's terms, set out
  below: a subscription is meant for "ordinary, individual usage", and
  the terms do not allow another application to offer the sign-in of a
  Claude plan or to send requests through it. The account could be
  closed. The admin panel states both risks where the sign-in is made.
- **A ChatGPT plan is used through the Codex tool,** as for every
  vendor's tool. OpenAI's "Sign in with ChatGPT" is not used for now.
  The admin panel states Codex's own warning, that its sign-in is not
  meant for commercial services, where the sign-in is made. It shows the
  quote given in [harness research](../harness/research.md), without a
  link for now: the link comes when someone confirms OpenAI's page by
  hand. See [harness research](../harness/research.md).
- **API keys are the other way.**

Verified from
[Anthropic's legal page](https://code.claude.com/docs/en/legal-and-compliance#authentication-and-credential-use)
on 30 November 2026:

- The advertised usage limits of a subscription assume "ordinary,
  individual usage".
- Third-party developers may not offer Claude.ai login in their own
  applications, route requests through Free, Pro, Max or Ultra plan credentials
  on behalf of their users, or collect, store or pass on those
  credentials.
- The same page says this does not stop a person from signing in to the
  unmodified Claude Code program with their own subscription, also where a
  platform hosts that program, under stated conditions.

## The provider list in the admin panel

The list holds the supported providers, OpenRouter and Ollama, and Claude
Code and Codex, added in the package "Claude Code and Codex" in a small
pull request of its own. For these two, "set up" means installed and
signed in, and the models are a fixed list pinned with the tool version
(Claude Code: `sonnet`, `opus`, `haiku`; Codex: `gpt-6.2-sol`, the
default and first, `gpt-6.2-astra`, `gpt-6.1-terra`, `gpt-6-luna`). The
Codex names are the catalog models of the pinned Codex 0.174.0 that are
not marked previous or legacy.
When the tool is not installed or not signed in, the person hears the
usual "Sorry, something went wrong." and the admin log gets a line, as
for a provider that is not set up.

A provider's state is `not_set_up`, `ready` or `failing` (the last test
failed, kept in memory). For a provider with a key, `not_set_up` means it
needs a key and none is in the vault, and `ready` means a key is stored,
or none is needed. For Claude Code and Codex, `ready` means the tool is
installed and signed in, and `not_set_up` means it is not. A test of a
provider with a key is a one-token chat call to the chosen model.
Reading: for Claude Code and Codex the test is the tool's own check
(installed version and signed in), not a chat call. (To confirm.)

The server sets Ollama up when it starts, with its default address
http://localhost:11434, so that a second provider is set up beside
OpenRouter and an admin can change an assistant's provider on the real
server. The admin can change the address on the AI providers page, as
described above. The thread that builds the admin pages for assistants,
AI and speech makes this change in a small server pull request of its
own, and meets its "Done when" clause with it.

## Confirmation

An assistant does not ask for confirmation before it acts, for now, with
two exceptions: it asks before it searches a person's clipboard (see
[clipboard](clipboard.md)), and an email, a reply or a new one (decision
2819), is sent only after the person has seen or heard it (see
[email](email.md)). Such a
question is an approval, kept and answered as described in
[approvals](approvals.md). The first tools carry no real risk: nothing
buys anything, and a message or a broadcast to the household goes out
directly. Confirmation is added when
a tool arrives that needs it, or when use shows that one does. The gateway
every tool call passes is where it would be added.

One addition is decided. A turn that has read something from outside the
house, such as an email, is marked, and from then on a tool that sends a
message, spends money or touches security needs an approval. This adds
to the rule above. It is added with the email feature in milestone 3, see
[harness tools](../harness/tools.md#safety-in-a-home).

## A2UI screens

The model writes a screen in A2UI's compact text format, "Express". The
server compiles it into A2UI JSON, checks it against A2UI's basic
catalog and ours, and sends it back to the model to fix when it is wrong. This is one path for
every provider, command-line tools included. See [A2UI](../a2ui.md).

The messages that list the models of an AI provider (and the voices) are
added by the thread of the admin pages for assistants, AI and speech, in
a small protocol and server pull request of its own, merged before the
selector is used in the pages. See
[the admin panel](../clients/web-admin.md).

The model list of the selector shows every model the provider reports,
whether or not it can call tools. "Use a model by name" takes any model.

After an admin changes an assistant's provider, the selector shows
nothing chosen for the model ("Choose a model"), and Save waits until the
admin picks one of the new provider's models. The old provider's model is
never kept for the new provider.

## Open questions

- In the package "Claude Code and Codex": what can an admin do with an
  installed tool besides install, sign in and update? The owner decided
  that updating to the new fixed version is built in the package, and
  said nothing about signing out and removing.
  Reading: sign out and remove come later, in small pull requests of
  their own. (To confirm.)
- In the package "Claude Code and Codex": how is a test of Claude Code
  or Codex made, as they have no key and a chat call would use the
  person's subscription? (Decision 1809 says "set up" means installed
  and signed in, and says nothing about the test.)
  Reading: for Claude Code and Codex the test is the tool's own check
  (installed version and signed in), not a chat call. (To confirm.)
