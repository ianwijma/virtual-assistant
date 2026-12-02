# Memory in the harness

Keeping a long conversation short, and what an assistant remembers for
longer. Part of [the harness design](README.md). How long a
conversation is remembered, and that the text of every conversation is
kept, is decided in [assistants](../voice/assistants.md).

Status: proposal. Long-term memory is after the first release.

Decided in [assistants](../voice/assistants.md) (decision 761): an
assistant keeps a fact when a person asks it to, or when it proposes one
and the person agrees. A person sees, changes and removes their memories
in the app. Nothing is forgotten by itself. A long conversation is
summarised for the model when it no longer fits, and the full text stays
in the history. The proposal below fits inside these rules.

## Proposal

### The rule under every layer

**Memory is kept apart in the database, not by asking the model.**
Every stored row belongs to one person, to the guests, or to the
household, and names the conversation it came from. Only the rows of
the person speaking are fetched, before anything is searched or ranked.
When another person speaks, everything of the first person leaves the
prompt.

No system that was read does this for people who share one device.
Hermes Agent keeps memory for a profile, not for a speaker. OpenClaw
comes closest: it always writes to the person who is signed in, never to
a person the model names.

### The layers

| Layer | Who writes it, and when | How it is recalled | Cost before the first word | Who may read it |
|---|---|---|---|---|
| The conversation, decided today | Every turn | Always in the prompt | None | The person; guests share one |
| Past conversations | The text is kept already, as decided in [assistants](../voice/assistants.md). One call to the model after a conversation adds a short summary | A tool the model calls, which searches the text | None, unless the tool is used | The person only |
| A profile of the person | A fact is kept when the person asks, or when the model proposes it and the person agrees (decision 761). The model may look for facts to propose after a conversation, in a fixed form; code removes doubles and keeps it small | Always in the prompt, about 300 to 400 tokens, the same for a whole conversation | None for fetching; the model reads it once | The person only |
| Facts of the household | Only when a person says it is for everyone, or by an admin | In the prompt or through a tool | Small | To be decided |
| Ways of doing things | Approved by an admin only | A tool | None | By scope |

Past conversations are built first, then the profile. Both work with a
local model alone: searching needs no model, and filling a fixed form of
proposals is one call in the background.

- **Only what a recognised person said themselves is written to their
  memory.** Never the result of a tool, an email, or what a guest said.
- **Something said about another person stays with the speaker.** "My
  wife's birthday is in May" is the speaker's memory, not the wife's.
- **Nothing is kept for guests** beyond the conversation.
- **Text is stored, never sound.**
- **Every remembered thing can be traced to its conversation,** so
  "forget that conversation" removes all that came from it.
- **What is recalled is not learned again:** it is taken out before the
  model looks for things worth keeping.
- **Memory is given to the model as facts, not as instructions.**

### What the evidence says

- **Simple ways do as well as heavy ones.** On one test, searching
  plain text scored 41.5, against 28.3, 24.0 and 21.1 for three well
  known memory systems. On another, an assistant with plain files
  scored 74.0 against the 67 to 68 a memory system claimed for itself.
- **The claims of vendors are not to be trusted.** In one much-used
  test, 6.4% of the answers that count as right are wrong, and the
  judge accepts most wrong answers that sound fitting. Scores above 90
  on it mean little.
- **A small local model is the weak part.** Asked to manage memory by
  itself, small models score 15 to 28 where a large one scores 74, and
  Hermes Agent's documentation warns that small models say they saved
  something without doing it. So a small model fills a fixed form in
  the background, code checks it, and the person agrees before anything
  is kept.
- **Fetching is fast, the extra call to a model is not.** A search takes
  0.1 to 0.6 seconds without a model. That is why nothing is fetched
  before every answer.

### Keeping a long conversation short

An assistant remembers a conversation for two minutes by default, at
most an hour, and a person can continue an old conversation from its
kept text, see [assistants](../voice/assistants.md). Summarising a long
conversation comes after the first release (decision 761). With it:

1. Old results of tools are shortened first, without the model.
2. The last six to ten exchanges stay word for word.
3. When the conversation fills about half of the model's window, a
   running summary is brought up to date, in the background, after the
   answer was spoken. Never before the first word.
4. If the window is full in the middle of a turn, the oldest turns are
   dropped; nothing is summarised while the person waits.
5. When the assistant no longer remembers the conversation, that
   summary becomes the summary kept with past conversations. One call
   serves both. The full text stays in the history.
6. The order of the prompt stays the same, so the model keeps its start
   ready: instructions, profile, summary, recent turns.

The harnesses that were read start between 50% and 90% of the window,
and all keep the newest part word for word.

### Built in, not a separate service

There are memory systems that run beside a server: Hindsight (MIT),
Mem0 (Apache-2.0), Graphiti (Apache-2.0), Letta (Apache-2.0) and Honcho
(AGPL). Each adds a program in Python or TypeScript, and most ask a
model on every write, which competes with the voice on a small box.

- **Memory is part of the server,** in its own database. The server uses
  SQLite, whose full-text index (FTS5) searches text (decision 715), see
  [data and sync](../server/data-and-sync.md).
- **Searching by meaning comes later,** after the first release, as
  decision 715 also says, if searching by words falls short. Small models for it exist that run on a small box and allow
  hardware that is sold, for English and Dutch.
- **The harness keeps a place where a memory system could be plugged
  in,** with four moments: before a turn, after a turn, when a
  conversation ends, and before it is shortened.

## Verified and assumed

Verified in code or primary documentation, on 1 December 2026: how
Hermes Agent, OpenClaw, Claude Code, Codex, Letta, Mem0, Graphiti,
Hindsight and Honcho store, write and recall memory, and the test
scores quoted above.

Assumed, or from one source only: the scores of small local models; how
fast a small box reads a profile of 400 tokens; how well searching by
words alone works in Dutch.

## Open questions

- Agree to the proposal above.
- A person can continue an old conversation from its kept text, and
  summarising comes after the first release. When that text no longer
  fits the model's window, what is sent?
  Suggested answer: the newest turns that fit, word for word; the
  oldest are left out, and nothing is summarised in the first release.
- After the first release: may an assistant search a person's past
  conversations, and is a short summary of each kept for that? The
  text itself is kept already.
- After the first release: does "remember this for me" go to memory
  instead of a [lists](../server/lists.md) entry, and are the entries
  kept that way before then moved into memory?
- Is there a memory of the household, who may add to it, and may guests
  hear it?
- May an admin remove what is remembered for another person? And for a
  child, once that role exists: is memory on, and may a parent see it?
  Suggested answer: an admin can read memories, as all data, and that
  is logged; only the person changes or removes them. Memory for a
  child waits for the children's role.
- Is memory one for a person across all assistants, or one for each
  assistant?
  Suggested answer: one for a person, shared by all their assistants,
  since a person manages their memories in one place in the app.
- Does an assistant say when it uses something it remembered, such as
  "you told me last week"? Is there a switch to turn memory off for a
  person?
- To research: how fast a small box reads the kept memories at the
  start of a conversation, and whether searching by words is enough in
  Dutch.
