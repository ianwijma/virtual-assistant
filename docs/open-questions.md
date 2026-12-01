# Open questions

Every open question, in one list, sorted from what matters most now to
what can wait. This is the document the owner answers from. Each question
also sits at the end of the design document it belongs to, which is linked
after the question. A question that sits in two design documents is listed
once here.

## How the list is sorted

| Part | What is in it | Who moves it forward |
|---|---|---|
| [To confirm](#to-confirm) | Readings of earlier answers, and answers an agent suggests | The owner. A reading stands unless it is wrong. A suggested answer needs approval |
| [1. Now](#1-now) | Questions that shape the data, the protocol, who may do what, or what the first release contains. A late answer means rework | The owner |
| [2. Next](#2-next) | Questions that shape one part. Each is needed before that part is designed in detail | The owner |
| [3. Later](#3-later) | Details and numbers that can be settled while building | The owner |
| [4. Proposals to review](#4-proposals-to-review) | High-level designs written as proposals | The owner agrees or corrects |
| [5. To research](#5-to-research) | Questions that need investigation, not an opinion | An agent researches, the owner agrees |
| [6. Visual design](#6-visual-design) | Questions about the look and feel | The owner, in a separate thread |

A new question is placed in the part it fits, not at the end.

## The flow

This is how a question moves from open to decided.

1. **The owner answers** one or more questions from this list, by number,
   in any order and as loosely as they like.
2. **The answer is written into the design.** It goes into the design
   document the question belongs to, as part of the design itself.
3. **The question is removed** from this list and from the "Open
   questions" section of that design document.
4. **A line is added to [decisions.md](decisions.md),** naming the design
   document the decision is written into.
5. **Follow-ups are added here.** If the answer raises a new question, it
   is added to this list and to its design document. If the answer had to
   be interpreted, the reading goes under "To confirm".
6. **Nothing is asked in the thread.** The owner is not asked to clarify
   an answer in conversation. Follow-ups go into this list first. The
   lead agent then puts them to the owner through the question input, as
   [AGENTS.md](../AGENTS.md#open-questions) describes.
7. **The change is committed** as one change: the design, this list and
   the decisions log together.

Rules that go with the flow:

- A question is never decided by anyone but the owner.
- Two kinds of item sit under "To confirm". Each is marked "Reading" or
  "Suggested answer".
- A reading is how an earlier answer was understood. It stands as written
  in the design until the owner corrects it. No reply means it is
  accepted.
- A suggested answer is an agent's proposal for an open question. It is
  not written into the design. It is decided only when the owner approves
  it, and nothing is built on it before that. No reply does not mean it
  is accepted. How it is recorded and put to the owner is in
  [AGENTS.md](../AGENTS.md#open-questions).
- A question that needs investigation, not an opinion, stays in the list
  until the research is done and the owner has agreed to the outcome.
- Numbers are for answering by number. They change when the list changes,
  so answer against the current list.

Planning order: the technical details first, then modules. The roadmap
comes after that.

## To confirm

These are readings of earlier answers and answers an agent suggests. A
reading stands as written in the design unless corrected. A suggested
answer waits for the owner's approval. Earlier readings are confirmed by
the owner.

1. Reading: lists and timers work in full while the server cannot be
   reached, in the clients that store data: the desktop client and the
   phone and tablet app. A running timer keeps running on the device, a
   list the device knows is kept on the device, and at the next sync
   independent changes are all kept, while for two changes to the same
   item the first one accepted stands. For that, the layouts of our own
   feature screens ship inside those client builds, and the client keeps
   any newer layout the server sends. The admin panel stores nothing in
   the browser. [a2ui]

2. Reading: a desktop that always listens does so only while the
   computer is unlocked. Where a computer holds several accounts, the
   passcode is asked at each unlock, unless a person chooses to keep
   their account unlocked, which is off by default. [summoning],
   [desktop], [identity]

3. Reading: UniFFI is used for the Kotlin bindings if it works in the
   build. If it does not, the bindings are written by hand over JNI.
   [repository]

4. Reading: an admin can set after how long the database copies made
   before updates are removed, and can switch that removal off. [server],
   [visual admin panel]

5. Reading: the Rust tools are approved as suggested. The owner's
    answer changed only pnpm. [repository]

6. Reading: Bun is the first choice and is used unless a tool we need
    does not work with it. [repository]

7. Reading: "most of it" in Tailwind means that the glass and the few
    styles Tailwind cannot express stay as hand-written CSS.
    [repository]

8. Reading: "discouraged" means the setting for the feedback repository
   sits with the advanced settings and shows a warning before it is
   changed. [feedback]

9. Reading: threads may merge their own pull requests later, when the
    owner says so. Until then the owner reviews and merges each one.
    [kick-off], [plan]

10. Reading: "updating the page" means that a thread sets the state of
    its own part on the build plan page, ready for review and then
    merged, with a link to its pull request. The page records "merged"
    for each part today. It has no state for "ready for review" and no
    place for a link yet; the first thread that needs them adds them.
    [kick-off]

11. Reading: the credential a device gets at pairing is a secret that the
    server keeps only as a hash, as the pairing design says. Where the
    work package of the server says a device "reconnects with its key",
    this credential is meant. [pairing]

12. What do the session messages carry? [protocol]

    Suggested answer: `session.hello` carries the protocol version as a
    major and a minor number, the app's own version, the device's
    credential and its capabilities. The credential travels inside the
    hello, since a browser cannot add a header to a WebSocket. A device
    that is not paired sends no credential. `session.welcome` carries
    the server's protocol version and own version, the household's name,
    and the device and the person the connection belongs to. "Update
    needed" is `session.update_needed` and says which side is behind,
    the app or the server. A change of capabilities during a connection
    is a message of its own, `session.capabilities`. (from 1. Now)

13. What does the capability record look like on the wire? [protocol]

    Suggested answer: a record with one named yes-or-no field for each
    capability of the list. A field that is left out means no, so a new
    capability never breaks an older side. A2UI holds the catalog
    version in place of yes. Character holds how the figure is shown,
    live or still. Whether a device is personal or a household device is
    not a capability: it is set at pairing. (from 1. Now)

14. Which messages does signing in a device use? [pairing], [protocol]

    Suggested answer: the device sends `signin.email`, and the server
    answers `signin.code_sent`, whether the address is known or not. The
    device sends `signin.code` with the address and the six digits, or
    `signin.invite` with an invite code. It then sends `signin.register`
    with the kind of device, its name, its room and its capabilities;
    for a household device this is its announcement. The server answers
    `signin.granted` with the credential, the device and the person, or
    `signin.waiting` while an admin has not approved it, or
    `signin.refused` with the reason: wrong, expired or too many tries.
    (from 1. Now)

15. Which messages does sync use? [data], [protocol]

    Suggested answer: after the welcome the device sends `sync.follow`
    with its position in each log it holds. The server decides which
    logs a device may follow, and sends `sync.events`, the new events of
    one log in order. The device answers `sync.read_to` when it has
    stored them. A change from the outbox travels in `sync.push`. Each
    change carries an id the device made, so that a change sent twice is
    applied once; the log it belongs to; the kind of event as a name,
    such as `list.item_added`; its data as free JSON; and, when it
    changes something that exists, a key that names the thing and the
    version it was based on. The server answers each push with one
    `sync.push_result`: the accepted changes with their sequence
    numbers, and the refused ones with the value and version as they are
    now. The version of a thing is the sequence number of the event that
    last changed it. (from 1. Now)

16. Which messages carry typed text and the reply? [protocol]

    Suggested answer: `voice.typed` carries the text and names the
    assistant. The server sends the text of the conversation as
    `voice.text`: a numbered line, who it is from (heard, typed or the
    assistant), the next piece of text to add, and a mark when the line
    is complete. A streamed reply is one line that grows piece by piece.
    The typed line comes back the same way, so that every device shows
    it. `voice.state` carries the state of the device with the flags
    muted, winding down and a notification arrived, and `voice.closed`
    says the conversation has closed. A conversation has no id of its
    own: a device is in one conversation at a time. A device is not told
    that a tool is called: it sees the reply, and the tool's effect
    through sync. (from 1. Now)

17. What do ids, positions and times look like on the wire? [protocol]

    Suggested answer: the id of a person, a device, an assistant or a
    list is a string the server makes, with no meaning to the client. A
    position in a log and a version are whole numbers. A time is the
    number of milliseconds since 1 January 1970, UTC. (from 1. Now)

18. In what form does a platform fill in storage, network, clock and
    sound for the core? [repository]

    Suggested answer: as Rust interfaces (traits) that the core calls
    and awaits, written with the `async-trait` crate (MIT or
    Apache-2.0), with one small error type for all of them. Storage is a
    store of keys and values with reading, writing several at once and
    listing by the start of a key; a platform backs it with SQLite or
    with memory. Network opens the one connection, which sends and
    receives text and binary messages; finding the server is not part of
    it. The clock gives the time and a time that never runs back, and
    does not wait. Sound in gives a stream of audio frames; sound out
    plays frames, stops at once, and tells how far playback has got when
    asked. (from 1. Now)

19. What are the first shapes of the interfaces between parts?
    [repository]

    Suggested answer: as written in `crates/core/src/ports`, one file
    for each. The event log appends to one log, refuses a change based
    on an old version, and reads from a position. The permission check
    gets who acts (the device, the person and the role), and what is
    asked (an area, a risk and whose it is), and answers allow or deny
    with a reason. A tool has a name, its module, a description and
    parameters for the model, and a risk. The list interface lists the
    lists, adds an item and reads the items. The AI provider streams one
    turn of the model; the conversation runs the tools and asks again.
    Speech to text takes a stream of audio and gives the events of the
    speech design, with the text at an end of turn. Text to speech takes
    clauses and gives audio marked with its clause. The wake word gives
    a score from 0 to 1. The speaker match gets the voiceprints handed
    to it and answers a person or unrecognised. A thread that needs a
    different shape changes it in a small pull request, as for every
    contract. (from 1. Now)

20. What is the pose that the figure view draws? [figure framework]

    Suggested answer: one frame holds a rotation for each bone, named as
    in VRM, the position of the hips, a weight from 0 to 1 for each
    expression, and where the eyes look, when they look at something.
    The type lives in the protocol crate, so that the TypeScript type is
    generated with the others. How a frame crosses from Rust to the view
    is for the figure thread. (from 2. Next)

## 1. Now

None at the moment.

## 2. Next

### Described screens

21. Which base components does the catalog hold at the first release, and
   may an assistant lay them out freely or only in set arrangements?
   [a2ui]
22. How is what a person enters in a composed card checked and sent back to
   the assistant? [a2ui]

### Clients

23. Which of the two ways the glass uses on Linux: CSS `backdrop-filter`,
   or one canvas that draws the blur on the graphics card? The owner
   chooses after the first build task. [desktop], [glass], [clients]
24. Where does the admin panel keep its credential? It is a device of the
   server, but it stores nothing in the browser. [web admin], [protocol]

### Speech

25. What does a binary audio message carry beside the samples: which
   stream it is, and for speech the clause it belongs to? The Voice loop
   thread needs this. [protocol], [voice]

## 3. Later

### Data and settings

26. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]
27. How often is a ping sent, and after how long without an answer does a
   connection count as lost? [protocol]

### Identity and guests


### Voice and the character


### Clients


### Described screens, tokens and the repository

28. Where the translations live, when a second language is added. English
    is the only language at first, so this is not worked out now. The
    strings could sit in one folder at the root with a text direction for
    each language, or in each crate and app that uses them. The owner does
    not want this worked out before a second language is added.
    [repository]
29. Which web address does the project use? heem.com, heem.app, heem.nl
    and heem.dev are taken. A prefix is likely, such as getheem.com.
    [visual identity], [repository]
30. How does the core wait, for a time-out or the next ping, without a
    clock of its own: with a timer the platform provides, or with a tick
    the platform calls? [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct.

None at the moment.

## 5. To research

These need investigation. An agent researches the question and records
what it finds. Where the findings point to a choice, the choice is put to
the owner as a suggested answer. The choice goes into the design when
the owner agrees. The questions below are grouped by area.

This work is done in separate threads, after the planning pull request is
merged. It is not started from the planning thread.

The owner starts the research threads, each in a thread of its own, by
area. Each does its research and raises a pull request. Findings that
need no choice go into the design, and the owner agrees to or corrects
them in that pull request. A choice goes into this list as a suggested
answer, and into the design once the owner approves it. Both happen
before the pull request is merged.

Research is kept as small as possible. It is done online, from
documentation and other projects. A small prototype is made only when a
question cannot be settled otherwise. The aim is a quick first working
product, not a complete study.

### Data and settings

31. Whether audio on the same connection is fast enough, or needs a
    separate audio connection, and whether JSON is fast enough for sync of
    large histories, or a compact sync format is needed. To be measured
    when the first devices exist. [protocol]

### Identity and guests


### Notifications and approvals


### Voice and the character

32. Which model matches a speaker, and is its licence fit for hardware
    that is sold? The design expects voice embeddings with sherpa-onnx.
    The work package "Speaker match" waits for this.
    [speaker identification]
33. Which small model finds the wake word in a stream, after the first
    release, and is its licence fit for hardware that is sold? The first
    release finds the wake word in a transcript, so this is not needed
    before it. The design plans the keyword spotting of sherpa-onnx with
    a model the project trains itself. [wake word]
34. How is a tag lined up with the moment in the speech where it stands,
    so that it is reliable and the voice does not sound cut? The owner
    wants the two to line up for certain. One way he proposes: split the
    spoken text at the tags, so that the text of each part is known, and
    use the length of each part's audio to know when a tag fires. The
    research compares this with other ways, such as timings from the
    voice engine and lining the text up with the audio afterwards. Until
    then decisions 839 and 840 stand: the moment is estimated from the
    tag's place in the text. The owner finds this important and wants
    it researched early, beside the set-up and the contracts. If the
    research finds it too hard, building it is postponed. [reply tags],
    [text to speech]

### Clients

### Described screens, tokens and the repository

35. Does the community `a2ui-express` crate (version 0.3.0, Apache-2.0,
    published 26 November 2026) cover all we need: our own catalogue, the
    checking, and compiling while the model still writes? This is tried
    when the server is built. [a2ui]
36. Do passkeys work with the server's own certificate? They need a secure
   page and a domain name in the browser. The owner does not want this
   worked out now. [repository]
37. What does the renderer cost in time against plain React? This is
    measured when it is built. [a2ui]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

38. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons

39. Which icons are added to the set? Builders missed: a phone (a call),
   code, an eye and a crossed eye (show and hide), a wrench (tools), and
   an arrow pointing left (back). [shape]


### Motion and sound


### Tokens and components

40. Email, note, feedback preview and media player cards
   of A2UI have no design. They need previews approved before anyone
   builds them. What do they look like? [components], [a2ui]
41. Should the tablet's welcome step have the languages and the language
   chip? The admin panel design says the language is chosen on the
   welcome step, but the tablet mockup has none. Drawn on [the set-up
   pane page](design/visual/components/composed/setup-pane.html).
   [components], [visual tablet]
42. Should a bar over text be more solid where glass cannot be blurred?
   Drawn: the usual flat glass, through which the settings under the bar
   show faintly. [components]
43. What does a touch on the person's chip during a call offer? The tablet
   design says a wrong match is only reported. Two ways are drawn: a
   list of the other people and Guest to choose from, or one item “Carry
   on as a guest”. [components]

### Assistant visuals


### The clients

44. How does a person reach the settings of the voice page, which has no
    menu? [visual voice page]
45. What fills the last place of the idle tablet's shelf? The glance bar
   board shows three ways. Drawn on [the idle shelf
   page](design/visual/components/composed/idle-shelf.html). [visual
   tablet]
46. What does the All chip open in the launcher? The launcher head page
   asks whether it is every area, as in the all-areas sheet. Drawn on
   [the launcher head
   page](design/visual/components/composed/launcher-head.html). [visual
   desktop] [components]

### The mockups

[identity]: design/technical/server/identity-and-sharing.md
[assistants]: design/technical/voice/assistants.md
[summoning]: design/technical/voice/summoning.md
[wake word]: design/technical/voice/wake-word.md
[speaker identification]: design/technical/voice/speaker-identification.md
[notifications]: design/technical/server/notifications-and-routing.md
[ai providers]: design/technical/server/ai-providers.md
[modules]: design/technical/modules/README.md
[clients]: design/technical/clients/README.md
[desktop]: design/technical/clients/desktop.md
[mobile]: design/technical/clients/mobile.md
[admin panel]: design/technical/clients/web-admin.md
[web admin]: design/technical/clients/web-admin.md
[voice page]: design/technical/clients/web-voice.md
[feedback]: design/technical/server/feedback.md
[kick-off]: implementation-kickoff.md
[licensing]: design/technical/licensing-and-hardware.md
[email]: design/technical/server/email.md
[clipboard]: design/technical/server/clipboard.md
[lists]: design/technical/server/lists.md
[vault]: design/technical/server/vault.md
[timers]: design/technical/server/timers.md
[data]: design/technical/server/data-and-sync.md
[a2ui]: design/technical/a2ui.md
[server]: design/technical/server/README.md
[networking]: design/technical/server/networking.md
[protocol]: design/technical/server/protocol.md
[pairing]: design/technical/server/pairing.md
[voice]: design/technical/voice/README.md
[reply tags]: design/technical/voice/reply-tags.md
[speech to text]: design/technical/voice/speech-to-text.md
[text to speech]: design/technical/voice/text-to-speech.md
[repository]: design/technical/repository.md
[technical]: design/technical/README.md
[settings]: design/technical/server/settings.md
[wallpapers]: design/technical/server/wallpapers.md
[approvals]: design/technical/server/approvals.md
[glance bars]: design/technical/server/glance-bars.md
[character]: design/technical/voice/character.md
[character control]: design/technical/voice/character-control.md
[figure framework]: design/technical/figure/README.md
[figure data]: design/technical/figure/figure-data.md
[figure animation]: design/technical/figure/animation.md
[figure rendering]: design/technical/figure/rendering.md
[figure standards]: design/technical/figure/standards.md
[household tablet]: design/technical/clients/household-tablet.md
[design tokens]: design/technical/design-tokens.md
[plan]: implementation-plan.md
[visual]: design/visual/README.md
[visual identity]: design/visual/identity.md
[glass]: design/visual/glass.md
[colour]: design/visual/colour.md
[typography]: design/visual/typography.md
[shape]: design/visual/shape-and-spacing.md
[motion]: design/visual/motion.md
[assistant visuals]: design/visual/assistant-visuals.md
[tokens]: design/visual/tokens.md
[components]: design/visual/components.md
[mockups]: design/visual/mockups/README.md
[visual desktop]: design/visual/desktop.md
[visual phone]: design/visual/phone.md
[visual tablet]: design/visual/tablet.md
[visual admin panel]: design/visual/admin-panel.md
[visual voice page]: design/visual/voice-page.md
