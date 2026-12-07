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
   any newer layout the server sends. The admin panel stores no household
   data in the browser. [a2ui]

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

15. Reading: an admin's own assistant is a personal assistant like any
    other. It answers only the admin unless they share it with the
    household, and it is never a guest assistant. Only a household
    assistant can be a guest assistant. [assistants]

16. Reading: "I want to support resizing in the future" means that the
    person can resize the desktop's set-up and chat window later. It is
    not built or tested in S4. [desktop]

17. Reading: "the desktop set-up has no microphone toggle" holds for the
    desktop only. The pane list covers phones and tablets too, and the
    microphone stays on their last pane until their threads decide
    otherwise. [pairing]

18. Reading: a follow-up window that ends with nothing said, in silence
    or after sound that held no words, is logged by summoning with the
    one existing reason "follow_up_timed_out", and is never a false
    wake. No second reason is added. [summoning], [wake word]

19. Reading: decision 1131's "each wake word wakes at most once per
    turn" is kept per assistant: when one assistant has two wake phrases
    and both are said in one turn, the assistant wakes once, since both
    phrases call the same assistant. [wake word]

20. No protocol message lists the existing rooms, so the desktop set-up
    suggests rooms from a local fake list. Which message gives a device
    the rooms?
    Suggested answer: a rooms list in the protocol, in a small pull
    request of its own; S4 keeps the local list until then.
    (from S4 Desktop shell) [pairing]

21. At exactly 520 wide, does a settings group lay its fields in two
    columns or in one? The design says two columns "only while it is 520
    wide or more", so exactly 520 is two columns. The approved page's
    style has `max-width: 520px`, which includes 520, so at exactly 520
    the page shows one column. Built for now: two columns from 520 up, as
    the text says. Drawn on [the settings group
    page](design/visual/components/composed/settings-group.html).
    Suggested answer: the text holds; the page's style is brought in step
    with it, so that one column is shown only below 520.
    (from 6. Visual design, Tokens and components) [components]

22. When does a wrong word typed to confirm a dangerous action show as
    wrong? Built for now: only once as many letters are typed as the word
    has, or more, and it is not the word; a shorter start such as "Re"
    shows nothing. The check uses the typed text as it is. The approved
    page says the error line appears only once a whole wrong word is
    typed, and draws "Reboot" with the error line; it does not say what
    counts as whole.
    Suggested answer: Only once as many letters are typed as the word has,
    or more; a shorter start such as 'Re' shows nothing.
    (from 6. Visual design, Tokens and components) [components]

23. The wake word interface takes sensitivity as the lowest match score
    that wakes, from 0 to 1, so a higher value wakes less often. The
    Speech page shows a sensitivity slider, where a person expects higher
    to wake more easily. How does the slider's value map to the stored
    value?
    Suggested answer: the slider shows sensitivity, so higher wakes more
    easily, and the stored threshold is one minus the slider value.
    (from 2. Next) [wake word]

24. The design counts a wake that the person cancelled as a false wake.
    Summoning has no cancel path yet, so that kind is never reported to
    the false wake log. When is it added?
    Suggested answer: when the summoning design gets its cancel event; the
    false wake log already takes the "cancelled" cause.
    (from 2. Next) [summoning], [wake word]


25. Reading: the character tags and pauses of a clause that gets no sound,
    such as when the voice fails for it, are dropped, like the tags of a
    clause that is never played. "Keep listening" and "end" still take effect
    after the answer. [character-control]

26. For synced records (settings, lists, timers, wallpapers, clipboard),
    is the `events` table the only store, or does each subject also keep a
    current-state table? A: events only, folded into memory at start. B:
    events for sync, plus a current-state table per subject, written in
    the same transaction (the notifications pull request already does
    this). C: own tables only; events carry changes to devices but are not
    the source of truth.
    Suggested answer: B. Due timers, unseen items and quiet-hour holds
    need queries, and folding years of history at every start does not
    scale on a small box.
    (from the storage audit) [data]

27. The notifications pull request stores notifications in five tables of
    their own, while the sync design says a person's notification lives in
    their log. Which holds? A: both, with tables for the hub's state and
    an event in the person's log so devices sync. B: tables only; devices
    get notifications by their own messages. C: events only; the tables
    go.
    Suggested answer: A, as in 26 B; the sync design is changed to say so.
    (from the storage audit) [data], [notifications]

28. Where are an assistant's wake phrases, voice and character stored? A:
    on the assistant, in an `assistant_wake_phrases` table and columns on
    `assistants`. B: as household settings keyed by assistant, through
    Settings.
    Suggested answer: A. The design says wake words are "on the assistant"
    and the character is "kept with the assistant".
    (from the storage audit) [wake word], [assistants], [character]

29. Do voice recordings and voiceprints go in the database as blobs, or as
    files in the data folder with a row each? A: blobs in tables, one file
    to back up and deletes in one transaction. B: files plus rows.
    Suggested answer: A. They are small (seconds of audio, one embedding),
    and a person deleting their own (decision 104) is simpler in one
    transaction.
    (from the storage audit) [speaker identification]

30. Is the wake word's false wake count kept only in memory? A: yes; the
    count is worked out from the summoning log (reason `false_wake`) and
    the in-memory log goes. B: it gets a table of its own.
    Suggested answer: A. The design says the summoning log stays the
    stored record.
    (from the storage audit) [wake word]

31. Are sign-in codes kept over a restart? A: all in memory, lost on
    restart (today). B: email codes in memory, codes an admin issues in a
    `sign_in_codes` table. C: all in a table.
    Suggested answer: B. An email code lives 10 minutes; a code an admin
    issues may be handed out on paper and must survive a reboot.
    (from the storage audit) [identity]

32. Which package owns the device-side SQLite store, so the saved copy,
    the outbox and the positions survive a restart? A: a new package that
    owns a storage module in `apps/client/src-tauri`. B: part of the
    follow-up of Storage and sync, in `crates/core` behind the `Storage`
    port, for native builds only.
    Suggested answer: A. The browser keeps its tab storage, and only the
    Tauri clients need SQLite.
    (from the storage audit) [repository]

33. How does the server know its database copies and an ignored version?
    A: a `database_copies` table plus a setting for the ignored version.
    B: read the data folder each time; the ignored version as a setting.
    Suggested answer: B for the copies, since the files are the truth and
    survive a restore of the database itself; a setting for the ignored
    version.
    (from the storage audit) [server]

34. Where does Tailscale keep its node state (keys, login)? A: in its own
    state folder inside the data folder, a file like the vendor tools. B:
    in the vault.
    Suggested answer: A. It is the library's own format; the vault holds
    only the auth key used once.
    (from the storage audit) [networking]

35. Is the 2-minute conversation memory of an assistant kept over a
    restart? A: no; after a restart the next request starts fresh. B: yes;
    it is rebuilt from the stored entries within the window.
    Suggested answer: A. Rebuilding can come after the release; the
    entries are stored anyway.
    (from the storage audit) [assistants]

36. Add the rule "Stored means a database table" to the kick-off rules and
    to the instructions for agents. The state a server or client keeps
    goes in a table the package names, and survives a restart. Only state
    that is sent and forgotten may stay in memory, and the package says
    "kept in memory, forgotten on restart". Secrets go in the vault, large
    files in the data folder with their record in a table. A package that
    keeps state adds its own migration file.
    Suggested answer: add it.
    (from the storage audit) [kick-off]

37. Add five follow-up packages to the work packages before M2: F1 Voices
    kept, F2 Assistant voice and character fields, F3 Voice parts wired
    with their stores, F4 Request timelines kept, F5 Device store. Each
    not-started package also names its tables.
    Suggested answer: add them as proposed in the storage audit.
    (from the storage audit) [packages], [plan]

## 1. Now

None at the moment.

## 2. Next

### Described screens

38. Which base components does the catalog hold at the first release, and
   may an assistant lay them out freely or only in set arrangements?
   [a2ui]
39. How is what a person enters in a composed card checked and sent back to
   the assistant? [a2ui]

### Clients

40. The advanced line of a conversation shows "Tools: ..." (decision 675),
   while a device is not told that a tool is called (decision 883). Which
   holds: is the line dropped, or does the server tell a device which
   tools ran, for a person who has the advanced mode on? [protocol]

### Speech

41. While the device speaks, "stop" needs a stricter match, and text
   that matches the reply being spoken is ignored (decision 723). How
   strict is that match, and which package builds it? The Echo
   cancelling package built only the canceller in
   `crates/voice/src/echo`; the match works on recognised text, which is
   the voice loop's part. [voice]

### The server

### The harness

## 3. Later

### Data and settings

42. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]
43. How often is a ping sent, and after how long without an answer does a
   connection count as lost? [protocol]
44. Where does an archived conversation show, and how long after it is
   archived is it deleted? [assistants], [talking screens]

### Identity and guests


### Voice and the character

45. Which default strictness replaces the interim one after a test in a
   real room? Until then it is 0.6. Set during the build, after that test. [speaker identification]
46. How long before a conversation closes does the character start
   winding down? The design says "shortly before". For now the server
   takes the time as a setting with no default. [summoning]
47. How long are the rows of the summoning log kept, and is speech
   without a wake word on an idle device stored at all? Every event is
   now one row, and nothing is deleted. [summoning]
48. Who sets the time after which a conversation on a personal device
   closes? The design says the close time is set by an admin, since
   household devices are managed by admins (summoning.md:143). Personal
   devices now close too, and the text does not say who sets their time.
   For now a personal device uses the same time as a household device.
   [summoning]

### The harness and memory

49. After the first release: may an assistant search a person's past
   conversations, and is a short summary of each kept for that? The text
   itself is kept already. [harness memory]
50. After the first release: does "remember this for me" go to memory
   instead of a list entry, and are the entries kept that way before then
   moved into memory? [harness memory]
51. Is there a memory of the household, who may add to it, and may guests
   hear it? [harness memory]
52. Does an assistant say when it uses something it remembered, such as
   "you told me last week"? Is there a switch to turn memory off for a
   person? [harness memory]
53. After the first release: may a household install outside tool
   servers at all, and is it enough that only an admin may? [harness
   tools]
54. May a person have an answer remembered ("always allow this"), and for
   which risks? [harness tools]
55. After the first release: may a household add skills, and who may: an
   admin only, or a person for their own assistant? [harness skills]
56. Skills with scripts: are they wanted at all, given that they need a
   closed place to run and an admin's approval for each? [harness
   skills]
57. After the first release: is a fast model put in front of a slow one,
   so that a subscription can be used for speech without waiting for it?
   This would change decision 80, since an assistant would use two
   providers. [harness voice]
58. Is there a limit to what one person, or one piece of background work,
   may use of the AI in a day, and who sets it? [harness voice]

### Clients


### Described screens, tokens and the repository

59. Where the translations live, when a second language is added. English
    is the only language at first, so this is not worked out now. The
    strings could sit in one folder at the root with a text direction for
    each language, or in each crate and app that uses them. The owner does
    not want this worked out before a second language is added.
    [repository]
60. Which web address does the project use? heem.com, heem.app, heem.nl
    and heem.dev are taken. A prefix is likely, such as getheem.com.
    [visual identity], [repository]
61. How does the core wait, for a time-out or the next ping, without a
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

62. Whether audio on the same connection is fast enough, or needs a
    separate audio connection, and whether JSON is fast enough for sync of
    large histories, or a compact sync format is needed. To be measured
    when the first devices exist. [protocol]

### Identity and guests


### Notifications and approvals


### Voice and the character

63. Which small model finds the wake word in a stream, after the first
    release, and is its licence fit for hardware that is sold? The first
    release finds the wake word in a transcript, so this is not needed
    before it. The design plans the keyword spotting of sherpa-onnx with
    a model the project trains itself. The research also checks the
    licence of the published model's weights against the rule that the
    weights decide (decision 920): if it is fit, the project may not
    need to train its own. [wake word]

### The harness

64. How a local model on a small box fares with our own loop, and whether
    Ollama keeps the start of a prompt ready between requests. Measured
    in the package "Ollama provider". [harness backends]
65. Which share of what a household says the fast path can handle. Home
    Assistant publishes no number. Only needed if the fast path is
    wanted. [harness voice]
66. How fast a small box reads the kept memories at the start of a
    conversation, and whether searching by words is enough in Dutch.
    [harness memory]

### Clients

### Described screens, tokens and the repository

67. Can a model repair a screen well enough from one mistake per round,
    with no line number on a checking mistake? This is tried with a real
    model when the cards are built. [a2ui]
68. Does `@a2ui/react` draw a surface whose components come from two
    catalogues, the basic one and ours? The crate marks each component
    with its catalogue. This is tried when the renderer is built. [a2ui]
69. Do passkeys work with the server's own certificate? They need a secure
   page and a domain name in the browser. The owner does not want this
   worked out now. [repository]
70. What does the renderer cost in time against plain React? This is
    measured when it is built. [a2ui]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

71. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons

72. Which icons are added to the set? Builders missed: a phone (a call),
   code, an eye and a crossed eye (show and hide), a wrench (tools), an
   arrow pointing left (back), and a side bar (to show and hide it).
   [shape]


### Motion and sound

73. How does a sheet close: which duration and which easing? The approved
   sheet page says it shrinks back into what opened it, and with reduced
   motion only fades, but gives no duration or easing for closing. The
   motion page lists Slow (420 ms) for a sheet and says sheets end with
   the light overshoot, without saying if closing is meant. Built for
   now: the Slow duration with the standard easing, no overshoot,
   shrinking back into its origin; only a fade with reduced motion.
   Drawn on [the sheet page](design/visual/components/composed/sheet.html).
   [components], [motion]

### Tokens and components

74. Should the tablet's welcome step have the languages and the language
   chip? The admin panel design says the language is chosen on the
   welcome step, but the tablet mockup has none. Drawn on [the set-up
   pane page](design/visual/components/composed/setup-pane.html).
   [components], [visual tablet]
75. Should a bar over text be more solid where glass cannot be blurred?
   Drawn: the usual flat glass, through which the settings under the bar
   show faintly. Note: the tab bar page says without blur the bar is
   "flat, almost solid glass", but its style sets a solid ground. Built
   for now: the solid ground, as drawn. Which holds? Drawn on [the tab
   bar page](design/visual/components/composed/tab-bar.html).
   [components]
76. Who gives the media player its items, and does a video ever have a
   next one? [components], [a2ui]
77. Do spaces at the start or end of the typed word count? The approved
   danger section page decides capitals (they do not count) but draws no
   spaces. Built for now: the typed text is used as it is, so " Reset"
   does not make the button work. Drawn on [the danger section
   page](design/visual/components/composed/danger-section.html).
   [components]

### Assistant visuals


### The clients

78. How does a person reach the settings of the voice page, which has no
    menu? [visual voice page]
79. What fills the last place of the idle tablet's shelf? The glance bar
   board shows three ways. Drawn on [the idle shelf
   page](design/visual/components/composed/idle-shelf.html). [visual
   tablet]
80. What does the All chip open in the launcher? The launcher head page
   asks whether it is every area, as in the all-areas sheet. Drawn on
   [the launcher head
   page](design/visual/components/composed/launcher-head.html). [visual
   desktop] [components]
81. How does a person get from the idle screen of a household tablet to
   its areas, such as the Overview? [visual tablet]
82. Which four areas does a household tablet have at first? The tablet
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
[packages]: implementation-packages.md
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
