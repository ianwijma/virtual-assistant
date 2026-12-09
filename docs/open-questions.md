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

27. Approval reminders: where is the count of answers kept, and what
    happens to it after a restart? Either in memory only, so a restart
    starts counting again from the approvals still waiting in
    conversations that have not stopped. Or in a new table of its own, one
    row per conversation.
    Suggested answer: in memory only. A reminder is sent and forgotten, a
    conversation lives about 2 minutes, and the core already says "memory
    only".
    (from 3. Later) [approvals]

28. Approval reminders: which settings are stored, and are they on or off
    at first? Either two settings, "after answers" and "on silence"
    (`approval_reminder_after_answers`, `approval_reminder_on_silence`),
    each a person's own on/off switch, on at first. Or the same two,
    off at first. Or one setting `approval_reminders` holding both
    switches.
    Suggested answer: two settings, on at first. It matches the two
    separate options in the settings design and the default in the core.
    (from 3. Later) [settings], [approvals]

29. Approval reminders: what words does a reminder use? Either a fixed
    sentence, "Hey, I'm still waiting for approval or denial of this
    request." and, for a question, "Hey, I'm still waiting for your answer
    to my question." Or the model writes it, in one extra request without
    tools. Or a fixed sentence that names the request.
    Suggested answer: the fixed sentence. The design gives this example,
    and it costs no model call every 30 seconds.
    (from 3. Later) [approvals]

30. Approval reminders: is a reminder kept in the conversation's history?
    Either no: it is shown on the device only, not saved, and does not keep
    the conversation alive. Or yes: saved as an assistant entry, without
    moving the time of last activity.
    Suggested answer: no. Saving it would restart the 2 minutes of memory
    each time, so reminding would never stop, and it breaks the order of
    person and assistant turns.
    (from 3. Later) [approvals], [harness core]

31. Approval reminders: where does the reminder after silence show? Either
    added to the assistant's last line on the device. Or as a new assistant
    line. Or as a new kind of message, which needs a separate protocol pull
    request first.
    Suggested answer: added to the last line. It needs no protocol change,
    and it does not clash with the next line number while a reminder is not
    saved (question 30). A preview is made if the owner wants to see it.
    (from 3. Later) [approvals]

32. Approval reminders: which device gets the reminder after silence?
    Either the device of the person's latest turn in that conversation, or
    the device the approval was asked on.
    Suggested answer: the device of the latest turn. Reminders go while the
    person keeps talking, and the conversation follows the person, not one
    device.
    (from 3. Later) [approvals]

33. Approval reminders: when does counting start? Either from the end of
    the turn that asked: that answer is not counted, the reminder comes at
    the end of the third answer after it, and silence is counted from that
    end too. Or the answer of the asking turn counts as the first.
    Suggested answer: from the end of the asking turn. "Every third
    answer" reads as answers after the asking.
    (from 3. Later) [approvals]

34. Approval reminders: which waiting items does a reminder cover? Either
    the approvals and questions asked in this conversation that the person
    in it may answer (personal and household always, admin only when the
    person is an admin). Or every waiting approval of the conversation, of
    any kind. Or only yes/no approvals, not questions.
    Suggested answer: the ones the person may answer. An admin approval in
    a member's conversation goes to the admins, and reminding a member who
    cannot answer it is noise.
    (from 3. Later) [approvals]

35. "How long a conversation is remembered": how is a person's value for a
    device stored? Either as the existing device value: on a personal
    device the owner is the person, so it is already their value for that
    device, and on a household device only an admin sets a device value.
    Or a new table with one row per person, device and setting, with a new
    kind of owner in the core, so a person can set it per household device
    too. Or a table of its own in the conversation part, with the number of
    seconds.
    Suggested answer: the existing device value. It needs no schema change
    and fits "Where a value lives", and a person on a household device is
    only recognised for one conversation anyway.
    (from 3. Later) [settings], [assistants]

36. "How long a conversation is remembered": what is the key called and
    in what unit? Either `conversation_memory_seconds`, a whole number of
    seconds. Or `conversation_memory_minutes`, a whole number of minutes
    (1 to 60). Or `conversation_memory`, a number of milliseconds.
    Suggested answer: seconds. They allow short test values and match how
    other durations are written, such as "8 seconds" and "30 seconds".
    (from 3. Later) [settings]

37. "How long a conversation is remembered": which value wins when several
    are set? Either device, then person, then household, for everyone, like
    the main notification action; on a household device an admin's device
    value then beats a recognised person's own value. Or on a personal
    device: device, person, household, and on a household device: person,
    device, household, which needs the device's access from the identity
    tables. Or person, device, household, the general rule. Guests always
    get device, then household.
    Suggested answer: device, person, household for everyone. It is the
    literal order in the design for a personal device and the smallest
    change; the second option only matters if admins set household-device
    values.
    (from 3. Later) [settings], [assistants]

38. "How long a conversation is remembered": what range is allowed, and
    what happens to a value outside it? Either 1 to 3600 seconds, where
    more than 3600 is read as 3600, and zero, negative or unreadable is
    ignored (the next scope or the 2-minute default applies); saving is not
    checked. Or the same range, but saving refuses an out-of-range value,
    which needs a check per setting that does not exist yet. Or 30 to 3600
    seconds, held to both ends when read.
    Suggested answer: 1 to 3600, held when read. Saving has no check per
    setting today, and this keeps the change inside the conversation part.
    (from 3. Later) [settings]

39. "How long a conversation is remembered": where do the key and its
    order of scopes live? Either in the shared core settings (the name and
    the order), in a small pull request merged first, so clients that work
    from their saved copy agree with the server. Or only in the server's
    conversation part, with no shared-interface pull request.
    Suggested answer: in the shared core settings if question 37 is the
    first or second option, because a special order belongs next to the
    other two special keys; only in the server if it is the third.
    (from 3. Later) [settings]

40. "How long a conversation is remembered": when does a changed value take
    effect? Either at once: the server reads the tables on each turn and on
    each "has stopped" check, so also a conversation already running uses
    it. Or only for conversations started after the change. Or reloaded
    into memory every minute, like the notification settings.
    Suggested answer: at once. It is the simplest, and it fits "the memory
    runs out" being judged at the moment of the next request.
    (from 3. Later) [settings], [assistants]

41. "How long a conversation is remembered": does a settings screen (the
    admin panel household value, the personal settings page) belong to
    this work? Either no: backend only, and the screen is noted as
    follow-up work for the client and admin settings packages or as an
    issue. Or yes: a field on the admin panel's Speech or General page in
    the same issue.
    Suggested answer: no. "Backend first", and the design names no page
    for this setting.
    (from 3. Later) [settings], [packages]

## 1. Now

None at the moment.

## 2. Next

### Described screens

42. Which base components does the catalog hold at the first release, and
   may an assistant lay them out freely or only in set arrangements?
   [a2ui]
43. How is what a person enters in a composed card checked and sent back to
   the assistant? [a2ui]

### Clients

44. The advanced line of a conversation shows "Tools: ..." (decision 675),
   while a device is not told that a tool is called (decision 883). Which
   holds: is the line dropped, or does the server tell a device which
   tools ran, for a person who has the advanced mode on? [protocol]
45. Which component is the assistant's card on top of the Overview? The
   phone design and the components page show it, but no component is
   named for it. The screens package draws it with a notification row for
   now. [mobile] [components]
   Feedback (owner, 2026-12-09): keep the notification row for now; a
   component thread designs the card.

### Speech

46. While the device speaks, "stop" needs a stricter match, and text
   that matches the reply being spoken is ignored (decision 723). How
   strict is that match, and which package builds it? The Echo
   cancelling package built only the canceller in
   `crates/voice/src/echo`; the match works on recognised text, which is
   the voice loop's part. [voice]

### The harness

## 3. Later

### Data and settings

47. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]
48. How often is a ping sent, and after how long without an answer does a
   connection count as lost? [protocol]
49. Where does an archived conversation show, and how long after it is
   archived is it deleted? [assistants], [talking screens]

### Identity and guests


### Voice and the character

50. Which default strictness replaces the interim one after a test in a
   real room? Until then it is 0.6. Set during the build, after that test. [speaker identification]
51. How long before a conversation closes does the character start
   winding down? The design says "shortly before". For now the server
   takes the time as a setting with no default. [summoning]
52. How long are the rows of the summoning log kept, and is speech
   without a wake word on an idle device stored at all? Every event is
   now one row, and nothing is deleted. [summoning]
53. Who sets the time after which a conversation on a personal device
   closes? The design says the close time is set by an admin, since
   household devices are managed by admins (summoning.md:143). Personal
   devices now close too, and the text does not say who sets their time.
   For now a personal device uses the same time as a household device.
   [summoning]

### The harness and memory

54. After the first release: may an assistant search a person's past
   conversations, and is a short summary of each kept for that? The text
   itself is kept already. [harness memory]
55. After the first release: does "remember this for me" go to memory
   instead of a list entry, and are the entries kept that way before then
   moved into memory? [harness memory]
56. Is there a memory of the household, who may add to it, and may guests
   hear it? [harness memory]
57. Does an assistant say when it uses something it remembered, such as
   "you told me last week"? Is there a switch to turn memory off for a
   person? [harness memory]
58. After the first release: may a household install outside tool
   servers at all, and is it enough that only an admin may? [harness
   tools]
59. May a person have an answer remembered ("always allow this"), and for
   which risks? [harness tools]
60. After the first release: may a household add skills, and who may: an
   admin only, or a person for their own assistant? [harness skills]
61. Skills with scripts: are they wanted at all, given that they need a
   closed place to run and an admin's approval for each? [harness
   skills]
62. After the first release: is a fast model put in front of a slow one,
   so that a subscription can be used for speech without waiting for it?
   This would change decision 80, since an assistant would use two
   providers. [harness voice]
63. Is there a limit to what one person, or one piece of background work,
   may use of the AI in a day, and who sets it? [harness voice]

### Clients


### Described screens, tokens and the repository

64. Where the translations live, when a second language is added. English
    is the only language at first, so this is not worked out now. The
    strings could sit in one folder at the root with a text direction for
    each language, or in each crate and app that uses them. The owner does
    not want this worked out before a second language is added.
    [repository]
65. Which web address does the project use? heem.com, heem.app, heem.nl
    and heem.dev are taken. A prefix is likely, such as getheem.com.
    [visual identity], [repository]
66. How does the core wait, for a time-out or the next ping, without a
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

67. Whether audio on the same connection is fast enough, or needs a
    separate audio connection, and whether JSON is fast enough for sync of
    large histories, or a compact sync format is needed. To be measured
    when the first devices exist. [protocol]

### Identity and guests


### Notifications and approvals


### Voice and the character

68. Which small model finds the wake word in a stream, after the first
    release, and is its licence fit for hardware that is sold? The first
    release finds the wake word in a transcript, so this is not needed
    before it. The design plans the keyword spotting of sherpa-onnx with
    a model the project trains itself. The research also checks the
    licence of the published model's weights against the rule that the
    weights decide (decision 920): if it is fit, the project may not
    need to train its own. [wake word]

### The harness

69. How a local model on a small box fares with our own loop, and whether
    Ollama keeps the start of a prompt ready between requests. Measured
    in the package "Ollama provider". [harness backends]
70. Which share of what a household says the fast path can handle. Home
    Assistant publishes no number. Only needed if the fast path is
    wanted. [harness voice]
71. How fast a small box reads the kept memories at the start of a
    conversation, and whether searching by words is enough in Dutch.
    [harness memory]

### Clients

72. How does music reach the media player of the composed cards from
    self-hosted media servers (Plex, Jellyfin, and open-source
    self-hostable music servers), from YouTube and from Spotify? Which
    can be integrated, through which interface, and do each one's terms
    and licence allow GPLv3 and hardware that is sold? Done in the
    package "Research: media sources"; its recommendation is built by
    "Media sources" in the first release (decision 1208). [a2ui]

### Described screens, tokens and the repository

73. Can a model repair a screen well enough from one mistake per round,
    with no line number on a checking mistake? This is tried with a real
    model when the cards are built. [a2ui]
74. Does `@a2ui/react` draw a surface whose components come from two
    catalogues, the basic one and ours? The crate marks each component
    with its catalogue. This is tried when the renderer is built. [a2ui]
75. Do passkeys work with the server's own certificate? They need a secure
   page and a domain name in the browser. The owner does not want this
   worked out now. [repository]
76. What does the renderer cost in time against plain React? This is
    measured when it is built. [a2ui]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

77. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons

78. Which icons are added to the set? Builders missed: a phone (a call),
   code, an eye and a crossed eye (show and hide), a wrench (tools), an
   arrow pointing left (back), and a side bar (to show and hide it).
   [shape]


### Motion and sound

79. How does a sheet close: which duration and which easing? The approved
   sheet page says it shrinks back into what opened it, and with reduced
   motion only fades, but gives no duration or easing for closing. The
   motion page lists Slow (420 ms) for a sheet and says sheets end with
   the light overshoot, without saying if closing is meant. Built for
   now: the Slow duration with the standard easing, no overshoot,
   shrinking back into its origin; only a fade with reduced motion.
   Drawn on [the sheet page](design/visual/components/composed/sheet.html).
   [components], [motion]

### Tokens and components

80. Should the tablet's welcome step have the languages and the language
   chip? The admin panel design says the language is chosen on the
   welcome step, but the tablet mockup has none. Drawn on [the set-up
   pane page](design/visual/components/composed/setup-pane.html).
   [components], [visual tablet]
81. Should a bar over text be more solid where glass cannot be blurred?
   Drawn: the usual flat glass, through which the settings under the bar
   show faintly. Note: the tab bar page says without blur the bar is
   "flat, almost solid glass", but its style sets a solid ground. Built
   for now: the solid ground, as drawn. Which holds? Drawn on [the tab
   bar page](design/visual/components/composed/tab-bar.html).
   [components]
82. Who gives the media player its items, and does a video ever have a
   next one? [components], [a2ui]
83. Do spaces at the start or end of the typed word count? The approved
   danger section page decides capitals (they do not count) but draws no
   spaces. Built for now: the typed text is used as it is, so " Reset"
   does not make the button work. Drawn on [the danger section
   page](design/visual/components/composed/danger-section.html).
   [components]

### Assistant visuals


### The clients

84. How does a person reach the settings of the voice page, which has no
    menu? [visual voice page]
85. What fills the last place of the idle tablet's shelf? The glance bar
   board shows three ways. Drawn on [the idle shelf
   page](design/visual/components/composed/idle-shelf.html). [visual
   tablet]
86. What does the All chip open in the launcher? The launcher head page
   asks whether it is every area, as in the all-areas sheet. Drawn on
   [the launcher head
   page](design/visual/components/composed/launcher-head.html). [visual
   desktop] [components]
87. How does a person get from the idle screen of a household tablet to
   its areas, such as the Overview? [visual tablet]
88. Which four areas does a household tablet have at first? The tablet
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
