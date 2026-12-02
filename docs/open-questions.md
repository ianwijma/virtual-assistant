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

12. Reading: "create an issue for this" means that removing the glass
    trial is tracked as GitHub issue 30 and is not decided further here.
    The issue proposes that the Launcher thread removes the trial after
    it has taken what it needs from the trial's canvas glass.
    [repository]

13. Reading: "the canvas effect looks way better on our own elements"
    means that the owner chose the canvas for the glass on Linux. "If the
    operating system supports blurring behind the window, we should be
    see-through; where it does not, we show our own background" is what
    the design already says, so nothing changed there. [glass], [desktop],
    [clients]

14. Reading: "ignore three" means that "Everywhere" is not added as a
    choice of its own. A person chooses where a timer or an alarm rings,
    on this device or on another, as the design already said. [timers],
    [visual lists and timers]

15. Reading: "our own harness" is read as: our own loop, tools, gateway
    and memory for every provider, with Claude Code and Codex kept as
    backends that run their own loop, since a subscription cannot be used
    any other way. [harness]

16. Reading: a ChatGPT plan is used through the Codex tool, as decision
    717 says for every vendor's tool, and OpenAI's "Sign in with
    ChatGPT" is not used for now. The admin panel states Codex's own
    warning, that its sign-in is not meant for commercial services, where
    the sign-in is made, as it does for Claude. [ai providers], [harness
    research]

17. A tool that waits minutes for an approval: does the turn stay open
    until the answer, or does the assistant say that it has asked, end
    the turn, and take the answer up as a new turn when it comes?
    Suggested answer: the assistant says that it has asked and ends the
    turn; the answer starts a new turn. (from 2. Next) [harness core],
    [approvals]

18. Answering early: neither LiveKit nor Pipecat runs a tool before the
    turn is confirmed. Does our rule stay, that tools that only read may
    run early? And is the result still used when the person recognised at
    the end of the turn is not the person assumed at the early end?
    Suggested answer: the rule stays; a prepared turn is thrown away when
    the person differs. (from 2. Next) [harness core], [speech to text]

19. Is `genai` kept for OpenRouter and Ollama, now that the harness keeps
    its own loop (decision 847)? Suggested answer: kept, behind
    `AiProvider`. It is replaced only if the Ollama provider package
    shows that it cannot set the window size, keep the model loaded, or
    handle tool calls without an id. (from 2. Next) [harness backends],
    [ai providers]

20. Claude Code and Codex run their own loop, which does not fit
    `AiProvider`, an interface for one request. Is their backend a new
    interface beside `AiProvider`, or is `AiProvider` changed? Suggested
    answer: a new interface beside it, added by the package "Claude Code
    and Codex" in a small pull request of its own. (from 2. Next)
    [harness backends]

21. Where does the harness live in the code: is it the code the packages
    already build (the conversation in the server, the gateway in the
    modules crate, the vendor tools in the AI crate), grown in place, or
    a crate of its own? Suggested answer: grown in place; no crate and no
    package of its own before the first working product. (from 2. Next)
    [harness]

22. Is a screen always written as the input of one of our tools, so that
    a wrong screen comes back as that tool's error and the words for
    speech stay apart from it? With a vendor's loop this is the only way
    to send it back in the same turn. Suggested answer: yes, for every
    provider. (from 2. Next) [harness backends], [harness voice], [a2ui]

23. Is there a fast path that answers simple commands without the AI
    model? It is the only measure that brings "set a timer for five
    minutes" under one second with any provider. Its price: those
    commands are understood by fixed patterns, in each language.
    Suggested answer: not in the first release. Once the voice loop runs,
    commands are measured against the speed targets, and the fast path
    comes after the first release if they miss them. (from 2. Next)
    [harness voice]

24. On a screen the character shows that it is thinking. What else covers
    the wait in the first release, also where no figure is shown: a
    thinking sound, a short spoken word, or nothing? With a subscription
    the first word comes after 0.67 to 1.2 seconds, and a turn with a
    tool takes 2 to 5 seconds. Suggested answer: nothing more in the
    first release; a thinking sound is added if use shows that the wait
    is felt. (from 2. Next) [harness voice]

25. A person can continue an old conversation from its kept text, and
    summarising comes after the first release. When that text no longer
    fits the model's window, what is sent? Suggested answer: the newest
    turns that fit, word for word; the oldest are left out, and nothing
    is summarised in the first release. (from 2. Next) [harness memory]

26. The numbers for interrupting: how much speech interrupts, and how
    long a silence lets the answer go on. Suggested answer: settled while
    building, in the package "Voice loop", starting from about half a
    second of speech. (from 3. Later) [harness core]

27. May an admin remove what is remembered for another person? And for a
    child, once that role exists: is memory on, and may a parent see it?
    Suggested answer: an admin can read memories, as all data, and that
    is logged; only the person changes or removes them. Memory for a
    child waits for the children's role. (from 3. Later) [harness memory]

28. Is memory one for a person across all assistants, or one for each
    assistant? Suggested answer: one for a person, shared by all their
    assistants, since a person manages their memories in one place in the
    app. (from 3. Later) [harness memory]

29. Whether a prepared turn can be thrown away in a running Claude Code,
    and whether a spare process hides the restart when it cannot.
    Suggested answer: tried inside the package "Claude Code and Codex";
    until then a Claude Code backend starts at the real end of the turn.
    (from 5. To research) [harness backends]

## 1. Now

None at the moment.

## 2. Next

### Described screens

30. Which base components does the catalog hold at the first release, and
   may an assistant lay them out freely or only in set arrangements?
   [a2ui]
31. How is what a person enters in a composed card checked and sent back to
   the assistant? [a2ui]

### Clients

32. Where does the admin panel keep its credential? It is a device of the
   server, but it stores nothing in the browser. [web admin], [protocol]
33. The advanced line of a conversation shows "Tools: ..." (decision 675),
   while a device is not told that a tool is called (decision 883). Which
   holds: is the line dropped, or does the server tell a device which
   tools ran, for a person who has the advanced mode on? [protocol]

### Speech

34. What does a binary audio message carry beside the samples: which
   stream it is, and for speech the clause it belongs to? The Voice loop
   thread needs this. [protocol], [voice]
35. How is a clause cut when it is longer than a local voice takes at a
   time? Kokoro is reported to take at most 510 tokens. The Speech parts
   thread needs this. [text to speech]

### The harness

36. A turn that has read something from outside the house, such as an
   email, is marked, and from then on a tool that sends a message, spends
   money or touches security needs an approval. This asks more often than
   decision 78 and its two exceptions allow for now. Is it added with the
   email feature in milestone 3? [harness tools]

## 3. Later

### Data and settings

37. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]
38. How often is a ping sent, and after how long without an answer does a
   connection count as lost? [protocol]
39. Where does an archived conversation show, and how long after it is
   archived is it deleted? [assistants], [talking screens]

### Identity and guests


### Voice and the character

40. How strict is the speaker match by default? A stricter match lets
   fewer guests through as a member and leaves more members
   unrecognised, most of all in noise. The speaker research measured
   both ends on recorded clips; a number is set after a test in a real
   room, during the build of "Speaker match". [speaker identification]
41. Which sentences does a person read when enrolling, and in which
   language? The measurement used read English. Settled during the
   build of "Speaker match". [speaker identification]

### The harness and memory

42. After the first release: may an assistant search a person's past
   conversations, and is a short summary of each kept for that? The text
   itself is kept already. [harness memory]
43. After the first release: does "remember this for me" go to memory
   instead of a list entry, and are the entries kept that way before then
   moved into memory? [harness memory], [lists]
44. Is there a memory of the household, who may add to it, and may guests
   hear it? [harness memory]
45. Does an assistant say when it uses something it remembered, such as
   "you told me last week"? Is there a switch to turn memory off for a
   person? [harness memory]
46. After the first release: may a household install outside tool
   servers at all, and is it enough that only an admin may? [harness
   tools]
47. May a person have an answer remembered ("always allow this"), and for
   which risks? [harness tools], [approvals]
48. After the first release: may a household add skills, and who may: an
   admin only, or a person for their own assistant? [harness skills]
49. Skills with scripts: are they wanted at all, given that they need a
   closed place to run and an admin's approval for each? [harness
   skills]
50. After the first release: is a fast model put in front of a slow one,
   so that a subscription can be used for speech without waiting for it?
   [harness voice]
51. Is there a limit to what one person, or one piece of background work,
   may use of the AI in a day, and who sets it? [harness voice]

### Clients


### Described screens, tokens and the repository

52. Where the translations live, when a second language is added. English
    is the only language at first, so this is not worked out now. The
    strings could sit in one folder at the root with a text direction for
    each language, or in each crate and app that uses them. The owner does
    not want this worked out before a second language is added.
    [repository]
53. Which web address does the project use? heem.com, heem.app, heem.nl
    and heem.dev are taken. A prefix is likely, such as getheem.com.
    [visual identity], [repository]
54. How does the core wait, for a time-out or the next ping, without a
    clock of its own: with a timer the platform provides, or with a tick
    the platform calls? [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct.

55. The harness: what it consists of, in seven files. The core, the
   backends, tools, skills, memory, and voice and background work, with an
   overview that says what is built first, later and not at all.
   [harness], [harness core], [harness backends], [harness tools],
   [harness skills], [harness memory], [harness voice]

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

56. Whether audio on the same connection is fast enough, or needs a
    separate audio connection, and whether JSON is fast enough for sync of
    large histories, or a compact sync format is needed. To be measured
    when the first devices exist. [protocol]

### Identity and guests


### Notifications and approvals


### Voice and the character

57. Which small model finds the wake word in a stream, after the first
    release, and is its licence fit for hardware that is sold? The first
    release finds the wake word in a transcript, so this is not needed
    before it. The design plans the keyword spotting of sherpa-onnx with
    a model the project trains itself. The research also checks the
    licence of the published model's weights against the rule that the
    weights decide (decision 920): if it is fit, the project may not
    need to train its own. [wake word]

### The harness

58. How a local model on a small box fares with our own loop, and whether
    Ollama keeps the start of a prompt ready between requests. Measured
    in the package "Ollama provider". [harness backends]
59. Which share of what a household says the fast path can handle. Home
    Assistant publishes no number. Only needed if the fast path is
    wanted. [harness voice]
60. How fast a small box reads the kept memories at the start of a
    conversation, and whether searching by words is enough in Dutch.
    [harness memory]

### Clients

### Described screens, tokens and the repository

61. Can a model repair a screen well enough from one mistake per round,
    with no line number on a checking mistake? This is tried with a real
    model when the cards are built. [a2ui]
62. Does `@a2ui/react` draw a surface whose components come from two
    catalogues, the basic one and ours? The crate marks each component
    with its catalogue. This is tried when the renderer is built. [a2ui]
63. Do passkeys work with the server's own certificate? They need a secure
   page and a domain name in the browser. The owner does not want this
   worked out now. [repository]
64. What does the renderer cost in time against plain React? This is
    measured when it is built. [a2ui]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

65. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons

66. Which icons are added to the set? Builders missed: a phone (a call),
   code, an eye and a crossed eye (show and hide), a wrench (tools), an
   arrow pointing left (back), and a side bar (to show and hide it).
   [shape]


### Motion and sound


### Tokens and components

67. Should the tablet's welcome step have the languages and the language
   chip? The admin panel design says the language is chosen on the
   welcome step, but the tablet mockup has none. Drawn on [the set-up
   pane page](design/visual/components/composed/setup-pane.html).
   [components], [visual tablet]
68. Should a bar over text be more solid where glass cannot be blurred?
   Drawn: the usual flat glass, through which the settings under the bar
   show faintly. [components]
69. Who gives the media player its items, and does a video ever have a
   next one? [components], [a2ui]

### Assistant visuals


### The clients

70. How does a person reach the settings of the voice page, which has no
    menu? [visual voice page]
71. What fills the last place of the idle tablet's shelf? The glance bar
   board shows three ways. Drawn on [the idle shelf
   page](design/visual/components/composed/idle-shelf.html). [visual
   tablet]
72. What does the All chip open in the launcher? The launcher head page
   asks whether it is every area, as in the all-areas sheet. Drawn on
   [the launcher head
   page](design/visual/components/composed/launcher-head.html). [visual
   desktop] [components]
73. How does a person get from the idle screen of a household tablet to
   its areas, such as the Overview? [visual tablet]
74. Which four areas does a household tablet have at first? The tablet
   mockup pins Juno, Lists, Timeline and Chat, and the admin mockup shows
   another four: Overview, Timers, Lists and Assistant. [visual tablet]

### The mockups

[identity]: design/technical/server/identity-and-sharing.md
[assistants]: design/technical/voice/assistants.md
[summoning]: design/technical/voice/summoning.md
[wake word]: design/technical/voice/wake-word.md
[speaker identification]: design/technical/voice/speaker-identification.md
[notifications]: design/technical/server/notifications-and-routing.md
[ai providers]: design/technical/server/ai-providers.md
[modules]: design/technical/modules/README.md
[bridge]: design/technical/clients/bridge.md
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
[repository]: design/technical/repository.md
[technical]: design/technical/README.md
[text to speech]: design/technical/voice/text-to-speech.md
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
[visual lists and timers]: design/visual/lists-and-timers.md
[visual admin panel]: design/visual/admin-panel.md
[visual voice page]: design/visual/voice-page.md
[talking screens]: design/visual/talking-screens.md
[harness]: design/technical/harness/README.md
[harness core]: design/technical/harness/core.md
[harness backends]: design/technical/harness/backends.md
[harness tools]: design/technical/harness/tools.md
[harness skills]: design/technical/harness/skills.md
[harness memory]: design/technical/harness/memory.md
[harness voice]: design/technical/harness/voice.md
[harness research]: design/technical/harness/research.md
