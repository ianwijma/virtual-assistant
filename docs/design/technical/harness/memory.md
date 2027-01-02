# Memory in the harness

Keeping a long conversation short, and what an assistant remembers for
longer. Part of [the harness design](README.md). That a conversation is
remembered while it is open, and that the text of every conversation is
kept, is decided in [assistants](../voice/assistants.md).

Status: draft. Of long-term memory only
[About you](#the-first-version-about-you) is built. The rest is after the
first release.

Decided in [assistants](../voice/assistants.md) (decision 761): an
assistant keeps a fact when a person asks it to, or when it proposes one
and the person agrees. A person sees, changes and removes their memories
in the app. Nothing is forgotten by itself. A long conversation is
summarised for the model when it no longer fits, after the first release
(decision 978), and the full text stays in the history. The design below fits inside these rules.

## Design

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
| Past conversations | The text is kept already, as decided in [assistants](../voice/assistants.md). Open: whether a short summary is added by one call to the model after a conversation. See the open questions | Open: whether a tool the model calls may search the text. See the open questions | None, unless the tool is used | The person; an admin, logged (decision 980) |
| A profile of the person | A fact is kept when the person asks, or when the model proposes it and the person agrees (decision 761). The model may look for facts to propose after a conversation, in a fixed form; code removes doubles and keeps it small | Always in the prompt, about 300 to 400 tokens, the same for a whole conversation | None for fetching; the model reads it once | The person; an admin, logged (decision 980) |
| Facts of the household | Open: who may add them. See the open questions | In the prompt or through a tool | Small | Open: see the open questions |
| Ways of doing things | Approved by an admin only | A tool | None | By scope |

The profile is built after the first release. Open: whether an assistant
may search past conversations, and whether that comes before the
profile. See the open questions. Both would work with a local model
alone: searching needs no model, and filling a fixed form of proposals
is one call in the background.

- **Only what a recognised person said themselves is written to their
  memory.** Never the result of a tool, an email, or what a guest said.
- **Something said about another person stays with the speaker.** "My
  wife's birthday is in May" is the speaker's memory, not the wife's.
- **Nothing is kept for guests** beyond the conversation.
- **Memory is one for a person,** shared by all their assistants.
- **An admin can read memories,** as all data, and that is logged. Only
  the person changes or removes their own memories. Memory for a child
  waits for the children's role.
- **Text is stored, never sound.**
- **Every remembered thing can be traced to its conversation,** so
  "forget that conversation" removes all that came from it.
- **What is recalled is not learned again:** it is taken out before the
  model looks for things worth keeping.
- **Memory is given to the model as facts, not as instructions.**

### The first version: About you

The profile of a person has a first version. What an assistant knows about
a person is on one page, "About you".

- **Three fields and a list.** What to call the person, their birthday and
  what they do not eat have a field. Everything else is a short sentence in
  the list "Good to know". The person adds, changes and removes them.
- **Every assistant is told it** in its instructions, only when it is
  certain that this person talks (see
  [the core](core.md)). So it goes to the company of the model, and the
  page says so. For a guest, an uncertain voice or a removed person
  nothing goes along.
- **"Remember that I do not eat meat" goes to the page,** with the tool
  `about_person.remember`. Anything else to remember, such as an idea,
  stays a private note, see [lists](../server/lists.md). A recipe is a note
  too until the [kitchen](../modules/kitchen.md#recipes) is built, and goes
  there from then on.
- **An assistant may propose a fact itself.** It asks first, and keeps it
  only after a yes. The model does the asking: the server cannot see
  whether it did. The page shows which facts came through an assistant.
- **Nothing is kept from outside.** The tool is refused while the turn has
  read text from outside the house, and when it is not certain who talks.
- **It is information, never an instruction.** Each fact is one quoted
  line under a heading that says so.
- **It stays small:** at most 30 sentences of at most 160 characters.
- **Only the person opens and changes the page.** An admin sees on the
  person's page how many things are known, and not what. That an admin may
  read memories (decision 980) has no screen yet. But an admin reads in the
  request list what was asked and answered (decision 2506), so also an
  answer that names a fact, and the words "remember that I ...".
- **An uncertain voice gets no facts, but hears a running conversation.**
  When a fact was named in it, it is in that conversation's history, as
  everything else that was said.
- **An allergy is not lost.** An assistant adds a food and never replaces
  one, and says so when there is no room. When something was kept since the
  page was opened, saving the fields saves nothing and shows what is there
  now.
- **Allergies get a field of their own that every member can see,** for
  the [kitchen](../modules/kitchen.md#allergies-and-what-people-do-not-eat).
  Not built yet. The others see that field in the kitchen, and do not open
  this page. Only the person changes it, and the page says who can see it.
  Everything else on the page stays private. A guest does not see it.
- **The page is in the admin panel** at `/about-you`, for admins and
  members. A row in the settings of the phone and the desktop opens it.
- **Two tables:** `person_details`, one row for each person, and
  `remembered_facts`, one row for each sentence.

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

An assistant remembers a conversation while it is open, and a person can
continue an old conversation from its kept text, see [assistants](../voice/assistants.md). Summarising a long
conversation comes after the first release (decision 761). In the first
release, when the kept text of a conversation no longer fits the model's
window, the newest turns that fit are sent word for word and the oldest
are left out; nothing is summarised. With summarising:

1. Old results of tools are shortened first, without the model.
2. The last six to ten exchanges stay word for word.
3. When the conversation fills about half of the model's window, a
   running summary is brought up to date, in the background, after the
   answer was spoken. Never before the first word.
4. If the window is full in the middle of a turn, the oldest turns are
   dropped; nothing is summarised while the person waits.
5. Open: whether, when the assistant no longer remembers the
   conversation, that summary becomes the summary kept with past
   conversations. See the open questions. The full text stays in the
   history.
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

- After the first release: may an assistant search a person's past
  conversations, and is a short summary of each kept for that? The
  text itself is kept already.
- "Remember that I ..." goes to About you now. Are the
  [lists](../server/lists.md) entries that were kept that way before moved
  there?
- Is there a memory of the household, who may add to it, and may guests
  hear it?
- Does an assistant say when it uses something it remembered, such as
  "you told me last week"? Is there a switch to turn memory off for a
  person?
- To research: how fast a small box reads the kept memories at the
  start of a conversation, and whether searching by words is enough in
  Dutch.
