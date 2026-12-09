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

8. Reading: threads may merge their own pull requests later, when the
    owner says so. Until then the owner reviews and merges each one.
    [kick-off], [plan]

9. Reading: "updating the page" means that a thread sets the state of
    its own part on the build plan page, ready for review and then
    merged, with a link to its pull request. The page records "merged"
    for each part today. It has no state for "ready for review" and no
    place for a link yet; the first thread that needs them adds them.
    [kick-off]

10. Reading: the credential a device gets at pairing is a secret that the
    server keeps only as a hash, as the pairing design says. Where the
    work package of the server says a device "reconnects with its key",
    this credential is meant. [pairing]

11. Reading: "create an issue for this" means that removing the glass
    trial is tracked as GitHub issue 30 and is not decided further here.
    The issue proposes that the Launcher thread removes the trial after
    it has taken what it needs from the trial's canvas glass.
    [repository]

12. Reading: "the canvas effect looks way better on our own elements"
    means that the owner chose the canvas for the glass on Linux. "If the
    operating system supports blurring behind the window, we should be
    see-through; where it does not, we show our own background" is what
    the design already says, so nothing changed there. [glass], [desktop],
    [clients]

13. Reading: an admin's own assistant is a personal assistant like any
    other. It answers only the admin unless they share it with the
    household, and it is never a guest assistant. Only a household
    assistant can be a guest assistant. [assistants]

14. Reading: "I want to support resizing in the future" means that the
    person can resize the desktop's set-up and chat window later. It is
    not built or tested in S4. [desktop]

15. Reading: "the desktop set-up has no microphone toggle" holds for the
    desktop only. The pane list covers phones and tablets too, and the
    microphone stays on their last pane until their threads decide
    otherwise. [pairing]

16. Reading: a follow-up window that ends with nothing said, in silence
    or after sound that held no words, is logged by summoning with the
    one existing reason "follow_up_timed_out", and is never a false
    wake. No second reason is added. [summoning], [wake word]

17. Reading: decision 1131's "each wake word wakes at most once per
    turn" is kept per assistant: when one assistant has two wake phrases
    and both are said in one turn, the assistant wakes once, since both
    phrases call the same assistant. [wake word]

18. At exactly 520 wide, does a settings group lay its fields in two
    columns or in one? The design says two columns "only while it is 520
    wide or more", so exactly 520 is two columns. The approved page's
    style has `max-width: 520px`, which includes 520, so at exactly 520
    the page shows one column. Built for now: two columns from 520 up, as
    the text says. Drawn on [the settings group
    page](design/visual/components/composed/settings-group.html).
    Suggested answer: the text holds; the page's style is brought in step
    with it, so that one column is shown only below 520.
    (from 6. Visual design, Tokens and components) [components]

19. When does a wrong word typed to confirm a dangerous action show as
    wrong? Built for now: only once as many letters are typed as the word
    has, or more, and it is not the word; a shorter start such as "Re"
    shows nothing. The check uses the typed text as it is. The approved
    page says the error line appears only once a whole wrong word is
    typed, and draws "Reboot" with the error line; it does not say what
    counts as whole.
    Suggested answer: Only once as many letters are typed as the word has,
    or more; a shorter start such as 'Re' shows nothing.
    (from 6. Visual design, Tokens and components) [components]

20. The wake word interface takes sensitivity as the lowest match score
    that wakes, from 0 to 1, so a higher value wakes less often. The
    Speech page shows a sensitivity slider, where a person expects higher
    to wake more easily. How does the slider's value map to the stored
    value?
    Suggested answer: the slider shows sensitivity, so higher wakes more
    easily, and the stored threshold is one minus the slider value.
    (from 2. Next) [wake word]

21. The design counts a wake that the person cancelled as a false wake.
    Summoning has no cancel path yet, so that kind is never reported to
    the false wake log. When is it added?
    Suggested answer: when the summoning design gets its cancel event; the
    false wake log already takes the "cancelled" cause.
    (from 2. Next) [summoning], [wake word]


22. Reading: the character tags and pauses of a clause that gets no sound,
    such as when the voice fails for it, are dropped, like the tags of a
    clause that is never played. "Keep listening" and "end" still take effect
    after the answer. [character-control]

23. Reading: each subject keeps its state in its own tables, which are the
    store; the event log records each change and carries it to devices,
    written in the same transaction. This is the owner's loose answer on
    whether the events table is the only store. [data]

24. The follow-up timers package (snooze, the running timer as a "being
    worked on" item) has no recorded
    "Owns" and "Done when" in the work packages. What are they?
    Suggested answer: Owns the folders of the Timers and reminders
    package (`crates/core/src/timers`, `apps/server/src/timers`,
    `crates/modules/src/timers`); the screens are Shared screens: lists
    and timers'. Done when: in a test against the real server, a test
    client snoozes a ringing alarm and a due reminder and each returns
    at the chosen time, a running timer reaches the test client as a
    "being worked on" item in Notifications, and acknowledging one ring
    settles the others. The sync itself is Timer and list messages'
    (decision 1196).
    (from 3. Later) [timers]

25. Reading: platforms other than the self-hosted servers, YouTube and
    Spotify come to the media player after the first release, not in
    it. The rest of the media player answer is decisions 1207 and 1208.
    [a2ui], [packages]

26. Reading: a device that is not yet registered may read the rooms
    list (`rooms.list`, decision 1206) only once its code or invite is
    accepted, so a stranger on the network does not see the household's
    room names. Any signed-in device may read it too. [pairing],
    [packages]

The next 12 are due in the Admin backend thread.

27. The Owns line of the Admin backend package covers only `admin.rs`,
    `admin/` and the dispatch, but the handlers need small functions
    inside merged modules (assistants, identity, pairing, vault, the
    settings keys in `crates/core`, the modules gateway, providers). May
    the thread add them there, or must all SQL live in `admin/`?
    Suggested answer: allow small additions in those modules, each inside
    the pull request of the chunk that needs it; the `lib.rs` and
    bootstrap lines go in the wiring pull request. Writing raw SQL
    against other modules' tables from `admin/` would break "a module
    keeps its own tables". Blocks B1, B2, B3, B5 and B6.
    (from 2. Next, Admin backend) [admin panel], [packages]

28. Where do the messages of the Admin backend live? The package puts
    them all in `admin.rs`, but it calls `setup.speech`, which is missing
    from `setup.rs`, and the redeem message `signin.link` is a sign-in
    message. Are all in `admin.rs` with their dotted names, or
    `setup.speech` in `setup.rs` and `signin.link` and `signin.code_*` in
    `signin.rs` (the file of the S2 thread)?
    Suggested answer: all structs in `admin.rs`, the dotted names by area
    kept; no edits to the protocol files of S2. Blocks chunk A, which can
    start on the suggestion.
    (from 2. Next, Admin backend) [admin panel], [packages]

29. The package says an admin sets a device's room and kind, but the
    design says a device's kind cannot change. What is "kind" here?
    Suggested answer: the kind stays fixed and the design wins. Drop
    `devices.set_kind`; the device page only shows the kind. Blocks only
    `devices.set_kind`.
    (from 2. Next, Admin backend) [identity], [admin panel]

30. Which providers does the provider list hold, and what are their
    states? The docs define none.
    Suggested answer: the list holds the supported providers (OpenRouter
    and Ollama). The state is `not_set_up` (it needs a key and none is in
    the vault), `ready` (a key is stored, or none is needed) or `failing`
    (the last test failed, kept in memory). A test is a one-token chat
    call to the chosen model. Blocks only the providers part of B2.
    (from 2. Next, Admin backend) [ai providers], [admin panel]

31. Which names and shape do the speech settings have? None are fixed
    in the settings design.
    Suggested answer: `speech_provider`, `speech_language` and
    `speech_voice` (household); `wake_sensitivity` (household and device;
    a JSON number from 0 to 1); `interruption_timing` (household; JSON
    `{pause_after_ms, reset_after_ms, resume_after_ms}`). Nothing blocks:
    the thread builds on the suggestion.
    (from 2. Next, Admin backend) [settings]

32. The package asks for "a test of each" speech setting. What is tested
    besides the voice?
    Suggested answer: the voice test speaks a fixed sentence and returns
    the audio. The transcription test transcribes a bundled short clip.
    Wake sensitivity has no server test, as it needs the device's
    microphone. Nothing blocks.
    (from 2. Next, Admin backend) [settings]

33. Is a module switched on or off for the whole household (a new
    `module_switches` table, and the gateway skips an off module for every
    assistant), or per assistant (the existing `assistant_modules`)? May a
    member see the list?
    Suggested answer: a household-wide switch, admin only. The
    per-assistant choice stays in the assistant. Blocks only the modules
    part of B3.
    (from 2. Next, Admin backend) [modules], [admin panel]

34. The quick link that opens the admin panel signed in: how long is it
    valid, is it one use, and does the browser become a registered device
    (through `signin.register`) or only get a session? Where is the panel
    address taken from?
    Suggested answer: one use, valid 2 minutes. Redeeming it acts like an
    accepted code, and then the browser registers as a personal device as
    on a normal sign-in. The address is the server's own address that the
    device connected to. Blocks only the quick link of B6.
    (from 2. Next, Admin backend) [mobile], [admin panel]

35. How does a person's photo travel, and what are its limits: bytes in a
    protocol message, an HTTP route, or the "Figure files to devices"
    mechanism? Which size and types?
    Suggested answer: base64 in `people.set_photo` and `people.photo`;
    JPEG, PNG or WebP; at most 2 MB; the file in the data folder and a
    row in `person_photos`. Nothing blocks.
    (from 2. Next, Admin backend) [identity]

36. Are rooms a `rooms` table (a room can exist with no device), or the
    distinct `devices.room` names?
    Suggested answer: the distinct names from `devices.room` for now; a
    table when a room gets its own settings. Nothing blocks.
    (from 2. Next, Admin backend) [pairing]

37. How long is a code that an admin issues, or that a device asks for,
    valid? Does a new code replace a pending emailed one for the same
    address?
    Suggested answer: the same 10-minute validity and the same replace
    rule as emailed codes. Nothing blocks.
    (from 2. Next, Admin backend) [identity]

38. Feedback: are removing one attachment, or all logs, before sending in
    scope? The service has them, but the package lists only list,
    preview and send.
    Suggested answer: add `feedback.remove_attachment` and
    `feedback.remove_logs` and their undo in B4; it is cheap, as the
    service exists. Nothing blocks.
    (from 2. Next, Admin backend) [feedback]

## 1. Now

None at the moment.

## 2. Next

### Described screens

39. Which base components does the catalog hold at the first release, and
   may an assistant lay them out freely or only in set arrangements?
   [a2ui]
40. How is what a person enters in a composed card checked and sent back to
   the assistant? [a2ui]

### Clients

41. The advanced line of a conversation shows "Tools: ..." (decision 675),
   while a device is not told that a tool is called (decision 883). Which
   holds: is the line dropped, or does the server tell a device which
   tools ran, for a person who has the advanced mode on? [protocol]
42. Which component is the assistant's card on top of the Overview? The
   phone design and the components page show it, but no component is
   named for it. The screens package draws it with a notification row for
   now. [mobile] [components]
   Feedback (owner, 2026-12-09): keep the notification row for now; a
   component thread designs the card.

### Speech

43. While the device speaks, "stop" needs a stricter match, and text
   that matches the reply being spoken is ignored (decision 723). How
   strict is that match, and which package builds it? The Echo
   cancelling package built only the canceller in
   `crates/voice/src/echo`; the match works on recognised text, which is
   the voice loop's part. [voice]

### The harness

## 3. Later

### Data and settings

44. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]
45. How often is a ping sent, and after how long without an answer does a
   connection count as lost? [protocol]
46. Where does an archived conversation show, and how long after it is
   archived is it deleted? [assistants], [talking screens]

### Identity and guests


### Voice and the character

47. Which default strictness replaces the interim one after a test in a
   real room? Until then it is 0.6. Set during the build, after that test. [speaker identification]
48. How long before a conversation closes does the character start
   winding down? The design says "shortly before". For now the server
   takes the time as a setting with no default. [summoning]
49. How long are the rows of the summoning log kept, and is speech
   without a wake word on an idle device stored at all? Every event is
   now one row, and nothing is deleted. [summoning]
50. Who sets the time after which a conversation on a personal device
   closes? The design says the close time is set by an admin, since
   household devices are managed by admins (summoning.md:143). Personal
   devices now close too, and the text does not say who sets their time.
   For now a personal device uses the same time as a household device.
   [summoning]

### The harness and memory

51. After the first release: may an assistant search a person's past
   conversations, and is a short summary of each kept for that? The text
   itself is kept already. [harness memory]
52. After the first release: does "remember this for me" go to memory
   instead of a list entry, and are the entries kept that way before then
   moved into memory? [harness memory]
53. Is there a memory of the household, who may add to it, and may guests
   hear it? [harness memory]
54. Does an assistant say when it uses something it remembered, such as
   "you told me last week"? Is there a switch to turn memory off for a
   person? [harness memory]
55. After the first release: may a household install outside tool
   servers at all, and is it enough that only an admin may? [harness
   tools]
56. May a person have an answer remembered ("always allow this"), and for
   which risks? [harness tools]
57. After the first release: may a household add skills, and who may: an
   admin only, or a person for their own assistant? [harness skills]
58. Skills with scripts: are they wanted at all, given that they need a
   closed place to run and an admin's approval for each? [harness
   skills]
59. After the first release: is a fast model put in front of a slow one,
   so that a subscription can be used for speech without waiting for it?
   This would change decision 80, since an assistant would use two
   providers. [harness voice]
60. Is there a limit to what one person, or one piece of background work,
   may use of the AI in a day, and who sets it? [harness voice]

### Clients


### Described screens, tokens and the repository

61. Where the translations live, when a second language is added. English
    is the only language at first, so this is not worked out now. The
    strings could sit in one folder at the root with a text direction for
    each language, or in each crate and app that uses them. The owner does
    not want this worked out before a second language is added.
    [repository]
62. Which web address does the project use? heem.com, heem.app, heem.nl
    and heem.dev are taken. A prefix is likely, such as getheem.com.
    [visual identity], [repository]
63. How does the core wait, for a time-out or the next ping, without a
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

64. Whether audio on the same connection is fast enough, or needs a
    separate audio connection, and whether JSON is fast enough for sync of
    large histories, or a compact sync format is needed. To be measured
    when the first devices exist. [protocol]

### Identity and guests


### Notifications and approvals


### Voice and the character

65. Which small model finds the wake word in a stream, after the first
    release, and is its licence fit for hardware that is sold? The first
    release finds the wake word in a transcript, so this is not needed
    before it. The design plans the keyword spotting of sherpa-onnx with
    a model the project trains itself. The research also checks the
    licence of the published model's weights against the rule that the
    weights decide (decision 920): if it is fit, the project may not
    need to train its own. [wake word]

### The harness

66. How a local model on a small box fares with our own loop, and whether
    Ollama keeps the start of a prompt ready between requests. Measured
    in the package "Ollama provider". [harness backends]
67. Which share of what a household says the fast path can handle. Home
    Assistant publishes no number. Only needed if the fast path is
    wanted. [harness voice]
68. How fast a small box reads the kept memories at the start of a
    conversation, and whether searching by words is enough in Dutch.
    [harness memory]

### Clients

69. How does music reach the media player of the composed cards from
    self-hosted media servers (Plex, Jellyfin, and open-source
    self-hostable music servers), from YouTube and from Spotify? Which
    can be integrated, through which interface, and do each one's terms
    and licence allow GPLv3 and hardware that is sold? Done in the
    package "Research: media sources"; its recommendation is built by
    "Media sources" in the first release (decision 1208). [a2ui]

### Described screens, tokens and the repository

70. Can a model repair a screen well enough from one mistake per round,
    with no line number on a checking mistake? This is tried with a real
    model when the cards are built. [a2ui]
71. Does `@a2ui/react` draw a surface whose components come from two
    catalogues, the basic one and ours? The crate marks each component
    with its catalogue. This is tried when the renderer is built. [a2ui]
72. Do passkeys work with the server's own certificate? They need a secure
   page and a domain name in the browser. The owner does not want this
   worked out now. [repository]
73. What does the renderer cost in time against plain React? This is
    measured when it is built. [a2ui]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

74. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons

75. Which icons are added to the set? Builders missed: a phone (a call),
   code, an eye and a crossed eye (show and hide), a wrench (tools), an
   arrow pointing left (back), and a side bar (to show and hide it).
   [shape]


### Motion and sound

76. How does a sheet close: which duration and which easing? The approved
   sheet page says it shrinks back into what opened it, and with reduced
   motion only fades, but gives no duration or easing for closing. The
   motion page lists Slow (420 ms) for a sheet and says sheets end with
   the light overshoot, without saying if closing is meant. Built for
   now: the Slow duration with the standard easing, no overshoot,
   shrinking back into its origin; only a fade with reduced motion.
   Drawn on [the sheet page](design/visual/components/composed/sheet.html).
   [components], [motion]

### Tokens and components

77. Should the tablet's welcome step have the languages and the language
   chip? The admin panel design says the language is chosen on the
   welcome step, but the tablet mockup has none. Drawn on [the set-up
   pane page](design/visual/components/composed/setup-pane.html).
   [components], [visual tablet]
78. Should a bar over text be more solid where glass cannot be blurred?
   Drawn: the usual flat glass, through which the settings under the bar
   show faintly. Note: the tab bar page says without blur the bar is
   "flat, almost solid glass", but its style sets a solid ground. Built
   for now: the solid ground, as drawn. Which holds? Drawn on [the tab
   bar page](design/visual/components/composed/tab-bar.html).
   [components]
79. Who gives the media player its items, and does a video ever have a
   next one? [components], [a2ui]
80. Do spaces at the start or end of the typed word count? The approved
   danger section page decides capitals (they do not count) but draws no
   spaces. Built for now: the typed text is used as it is, so " Reset"
   does not make the button work. Drawn on [the danger section
   page](design/visual/components/composed/danger-section.html).
   [components]

### Assistant visuals


### The clients

81. How does a person reach the settings of the voice page, which has no
    menu? [visual voice page]
82. What fills the last place of the idle tablet's shelf? The glance bar
   board shows three ways. Drawn on [the idle shelf
   page](design/visual/components/composed/idle-shelf.html). [visual
   tablet]
83. What does the All chip open in the launcher? The launcher head page
   asks whether it is every area, as in the all-areas sheet. Drawn on
   [the launcher head
   page](design/visual/components/composed/launcher-head.html). [visual
   desktop] [components]
84. How does a person get from the idle screen of a household tablet to
   its areas, such as the Overview? [visual tablet]
85. Which four areas does a household tablet have at first? The tablet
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
