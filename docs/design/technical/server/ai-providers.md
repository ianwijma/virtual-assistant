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
| Ollama | Local and private; on the server or elsewhere on the home network |

### The first working path

The first working path uses one provider, OpenRouter or Ollama, called
with `genai` behind the `AiProvider` interface. The agent runtime is
the server's own [harness](../harness/README.md). `genai` behind
`AiProvider` is kept for OpenRouter and Ollama, and is replaced only if
the Ollama provider package shows that it cannot set the window size,
keep the model loaded, or handle tool calls without an id. Claude Code
and Codex run behind their own interface, beside `AiProvider`, see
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

## Where a subscription runs

A Claude or Codex subscription is used through its command-line tool. The
tool runs on the server. It is not installed by default, in any form of
the server: the program, the container image or a sold box. The
[admin panel](../clients/web-admin.md) has a button that downloads and
installs it when wanted, and it carries the tool's sign-in, so an admin
never needs a terminal. Every device can then use it, and nothing depends on a desktop being on.

- **The server downloads the vendor's own signed release** into a tools
  folder in its data. In a container that is on the persistent volume.
- **Sign-in is done from the admin panel.** It shows the device code or
  the sign-in link and passes the pasted code to the tool. The tool keeps
  its own credential file.
- **One shared subscription of an admin may serve the household.** The
  owner chose this knowing two risks from Anthropic's terms, set out
  below: a subscription is meant for "ordinary, individual usage", and
  the terms do not allow another application to offer the sign-in of a
  Claude plan or to send requests through it. The account could be
  closed. The admin panel states both risks where the sign-in is made.
- **A ChatGPT plan is used through the Codex tool,** as for every
  vendor's tool. OpenAI's "Sign in with ChatGPT" is not used for now.
  The admin panel states Codex's own warning, that its sign-in is not
  meant for commercial services, where the sign-in is made. See
  [harness research](../harness/research.md).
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

## Confirmation

An assistant does not ask for confirmation before it acts, for now, with
two exceptions: it asks before it searches a person's clipboard (see
[clipboard](clipboard.md)), and a reply to an email is sent only
after the person has seen or heard it (see [email](email.md)). Such a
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
server compiles it into A2UI JSON, checks it against our catalog, and
sends it back to the model to fix when it is wrong. This is one path for
every provider, command-line tools included. See [A2UI](../a2ui.md).

## Open questions

- The Ollama provider package found that `genai` 0.7.6 cannot set the
  window size or keep the model loaded through its Ollama adapter; it
  does handle a tool call without an id. By decision 972 it is then
  replaced. What replaces it, and for which providers?
  Suggested answer: for Ollama only, our own small client for Ollama's
  own chat interface, in `crates/ai/src/ollama`, which sets the window
  size and how long the model stays loaded. `genai` stays for
  OpenRouter.
  Feedback from the owner: first compare three options for both
  OpenRouter and Ollama: build our own, keep `genai` as it is, or copy
  the source of `genai` into this repository and fix it there, with
  upstream ignored from then on.
