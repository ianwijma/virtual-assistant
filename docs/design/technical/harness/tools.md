# Tools in the harness

How a tool is defined, the order of the gateway's checks, outside tool
servers, and safety in a home. Part of
[the harness design](README.md). What a module is, is in
[modules](../modules/README.md).

Status: draft.

**MCP**, the Model Context Protocol, is the common way to offer tools to
an AI model. A program that offers tools this way is a tool server.

## Design

### How a tool is defined

A tool is defined once, in the shape MCP gives a tool, so the same
definition serves our own loop, Claude Code, Codex and any outside tool
server.

| Field | What it holds |
|---|---|
| Name, title, description | What the model reads |
| Inputs | A schema of what the tool takes |
| Hints | MCP's four: only reads, destroys, safe to repeat, reaches outside |
| Module | The module it belongs to |
| Risk | Read, change, message, money or security |
| Approval | None, personal, household or admin, see [approvals](../server/approvals.md) |
| May run early | Only for our own tools that read |
| Leaves the house | No, the home network, or the internet |
| Fingerprint | A hash of the definition, for tools from outside |

- **A missing hint counts as the risky case,** as Codex and Home
  Assistant do: a tool that does not say it only reads is taken to
  change things.
- **A tool from outside gets its risk from an admin** when it is
  installed. What the tool server says about itself can only raise the
  risk, never lower it.
- **Names from outside carry the server's name,** as `server__tool`, so
  two servers cannot clash.
- **A long result is cut in the middle** before the model sees it.

Built so far: the `Tool` interface in `crates/core/src/ports/tool.rs`.
Its `ToolSpec` holds the name, the module, the description, the inputs
as a JSON Schema, and the risk, with the same five risks. A tool whose
risk is read may run early. The other fields in the table are not
built. Our own tools are named `module.tool`, such as `lists.add_item`.

### The gateway's checks, in order

The gateway is built by the package "S3 AI and tools", in
`crates/modules/src/gateway`; it does not exist yet. It checks the
person, the module and the risk. It asks the permission check in `crates/core/src/ports/permission.rs`,
which answers allow or refuse.

Every tool call passes these, whichever backend asks.

1. **Where the tool comes from:** one of our modules, an outside tool
   server, or a skill. For a tool from outside, the fingerprint must
   still match.
2. **Who is speaking.** A voice that is not recognised with certainty,
   or a turn that mixes two speakers, has the rights of a guest, but
   only where guests are allowed: with a guest assistant, on a device
   and in a household that allow guests. Otherwise the call is refused,
   see [summoning](../voice/summoning.md) and
   [identity and sharing](../server/identity-and-sharing.md). A
   follow-up after a "keep listening" tag is decided otherwise: anyone
   may give it, with the rights of the person who started the
   conversation, see [reply tags](../voice/reply-tags.md).
3. **Whether the assistant has the module** or the tool server. A tool of
   the system itself, such as the one that shows a card, belongs to no
   module, and every assistant has it. The other checks hold for it too.
4. **Whether the person may,** by role and by rule.
5. **The risk,** together with what the turn has already read, decides:
   allow, ask, or refuse. See "Safety in a home" below.
6. **An earlier answer** by this person for this kind of call settles
   "ask", if remembering is allowed for that risk (open, see "Remembering
   an answer").
7. **Asking:** an approval is saved, with who may answer it. The tool's
   description states whether it needs an approval and its kind (the
   server may make it stricter), so the gateway asks without running it.
   The description also says whether the tool touches admin matters
   (devices, people, roles or server settings), and the server then makes
   the approval an admin matter.
8. **The tool runs,** as the person, with a time limit. See
   [A tool that takes too long](#a-tool-that-takes-too-long).
9. **The result is cut and cleaned,** and the turn is marked if the
   result came from outside the house.
10. **The call is written to the audit log.**

The list of tools the model sees is made for each turn from the same
facts: the speaker, the assistant, its modules, and the highest risk
allowed. Showing a tool and allowing a call are separate steps, so the
gateway checks again when the call comes.

### A tool that takes too long

- **A tool may run for 30 seconds** (decision 2436). After that the
  assistant goes on without it and says so. A tool that is known to be
  slow gives its own limit: 60 seconds to search a mailbox, two minutes to
  send an email.
- **Only the tool itself is timed.** The wait for an approval does not
  count: the turn ends when it is asked.
- **Tools that run next to each other each have their own time.** One that
  hangs takes nothing from the others: their results are kept.
- **A tool that does something may have done it.** The model is told so,
  says that it is not certain, and the history keeps it for the next
  request.
- **It is not tried again in the same turn,** also not when it only looks
  something up. (A reading, to confirm.) The server refuses it, whatever
  the model asks. This holds for Claude Code and Codex too.

### Keeping the list of tools short

A small local model chooses badly from a long list, and every tool
costs words in the prompt.

| Way | Cost in time | For us |
|---|---|---|
| A set of tools chosen before the model is asked, by assistant and module | None | First |
| Sorting what was said to one module's tools, without the model | None | After the first release, with the fast path in [voice](voice.md) |
| Tools that are hidden until the model searches for them | One more round with the model | Later, for tools from outside |
| The model writes a small program that calls the tools | Two or three rounds | Not on a spoken turn |

### Help about Heem itself

- **The tool `heem.help` answers questions about Heem.** Every assistant
  has it. The model picks one topic from a fixed list, so it works in every
  language and needs no search.
- **The texts ship with the server,** in
  `crates/modules/src/help_topics.json`, so they fit its version. They name
  the page and the labels as a person sees them, and what they still have to
  press. Each label is listed with the screen it is on. A test looks for it
  in the code of that screen, checks every page that a text names, and
  refuses a name that is neither.
- **An assistant does not make up a setting.** It is told to name only what
  the text names, and to say that it does not know when no topic fits.
- **An admin and a member can get another answer.** What only an admin can
  do is said so to a member. A guest and an uncertain voice get the answer
  of a guest.
- **A button under the answer opens the page** of the admin panel, with the
  one-time sign-in link. It shows only on a person's own phone or computer,
  and only for a page that the person has. The server sends it as
  `help.page_offered`, and the app shows it once the answer is complete. When
  no answer comes, there is no button. The sign-in link is made at the
  press, for who is signed in then, as everywhere the app opens the panel.
- **The page "Help" of the admin panel** shows the same texts, see
  [the admin panel](../clients/web-admin.md#pages).

### Outside tool servers

Not in the first release, but the harness is built for them.

- **The harness is a client** of outside tool servers, through rmcp,
  the official Rust library, which Codex and Goose also use.
- **Over the network first.** A tool server that is a program on the
  server itself comes later, since it must run in a safe place.
- **An admin installs a tool server,** and sets the risk of its tools.
  Open: whether a household may install outside tool servers at all,
  and whether only an admin may. See the open questions.
- **A sign-in to a tool server is kept in the [vault](../server/vault.md).**
- **The list of tools is fixed by its fingerprint.** When a tool server
  changes a tool, an admin approves it again before it is used.
- **A tool server gets no name of the person speaking,** and no data of
  the household, unless an admin allows it. Home Assistant sends a
  person's identity only to tool servers it trusts.
- **A tool from outside never runs early.**
- **The model is never lent to a tool server.** MCP lets a tool server
  ask the client's model a question; the harness refuses.
- **A question from a tool server** to the person becomes an approval or
  a question of ours.

### Remembering an answer

Other harnesses let a person answer "always allow". Open: whether a
person may have an answer remembered, and for which risks. See the open
questions. The rules below are what is proposed, not decided. For a
household:

- An answer is remembered for one person and one kind of call, never
  for the household.
- An answer is never remembered for the risks money and security.
- Who may answer follows the kind of approval. When a turn mixed two
  speakers, only someone who may approve for both can answer. Hermes
  Agent has this rule.
- An approval that waits is saved, so a restart does not lose it. None
  of the harnesses that were read does this.

### Safety in a home

Ranked from the most serious.

| Risk | What guards against it |
|---|---|
| A voice taken for someone else, a television, or a guest acts with a person's rights, or answers an approval that was not theirs | Strict recognition, guest rights when in doubt where guests are allowed and a refusal where not, and who may answer an approval |
| Text from outside, such as an email or a web page, tells the model to act | A turn that has read something from outside the house is marked, and from then on needs an approval for a tool that sends a message, spends money or touches security |
| Data of the household leaves through an outside tool server | No identity and no data without an admin's permission |
| A tool server changes a tool after it was approved, or lies that a tool only reads | The fingerprint, and never running a tool from outside early |
| A person approves without reading, or answers minutes later for something else | Approvals show what will be done, and can expire |
| A harmful tool server or skill is installed | Only an admin installs (open, see the open questions) |

The marking of a turn that has read from outside the house asks for an
approval more often than decision 78 and its two exceptions allow, and
adds to it. It is added with the email feature in milestone 3, see
[email](../server/email.md) and
[AI providers](../server/ai-providers.md#confirmation).

Making a feedback report does not count as sending a message: the report
stays at home until an admin has reviewed it, so a marked turn needs no
approval for it (decision 2823). See [feedback](../server/feedback.md).

The mark is stored with the conversation entry that holds the text from
outside, in the same save. Every later turn whose context still holds
that entry is marked too, since the model still has the text in front of
it.

Inside a vendor turn (a turn that Claude Code or Codex runs for the
assistant) the vendor runs calls in its own order, so the rule "hold the
risky call until the reads of the batch are in" does not apply there.
The tool server marks the conversation as soon as a call returns content
from outside. Every later call sees the mark, also in later turns of the
same vendor session. Vendor tools keep working for a marked
conversation.

No harness that was read publishes how well its defences work. The ones
that let a second model judge a call are best effort, and are not
relied on here.

## Open questions

- May a person have an answer remembered ("always allow this"), and for
  which risks?
- After the first release: may a household install outside tool
  servers at all, and is it enough that only an admin may?
