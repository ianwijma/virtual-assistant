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
   computer is unlocked (decided, decisions 1469 and 1544). Where a
   computer holds several accounts, the
   passcode is asked at each unlock, unless a person chooses to keep
   their account unlocked, which is off by default. [summoning],
   [desktop], [identity]

3. Reading: an admin can set after how long the database copies made
   before updates are removed, and can switch that removal off. [server],
   [visual admin panel]

4. Reading: the Rust tools are approved as suggested. The owner's
    answer changed only pnpm. [repository]

5. Reading: Bun is the first choice and is used unless a tool we need
    does not work with it. [repository]

6. Reading: "most of it" in Tailwind means that the glass and the few
    styles Tailwind cannot express stay as hand-written CSS.
    [repository]

7. Reading: threads may merge their own pull requests later, when the
    owner says so. Until then the owner reviews and merges each one.
    [kick-off], [plan]

8. Reading: "updating the page" means that a thread sets the state of
    its own part on the build plan page, ready for review and then
    merged, with a link to its pull request. The page records "merged"
    for each part today. It has no state for "ready for review" and no
    place for a link yet; the first thread that needs them adds them.
    [kick-off]

9. Reading: the credential a device gets at pairing is a secret that the
    server keeps only as a hash, as the pairing design says. Where the
    work package of the server says a device "reconnects with its key",
    this credential is meant. [pairing]

10. Reading: "create an issue for this" means that removing the glass
    trial is tracked as GitHub issue 30 and is not decided further here.
    The issue proposes that the Launcher thread removes the trial after
    it has taken what it needs from the trial's canvas glass.
    [repository]

11. Reading: "the canvas effect looks way better on our own elements"
    means that the owner chose the canvas for the glass on Linux. "If the
    operating system supports blurring behind the window, we should be
    see-through; where it does not, we show our own background" is what
    the design already says, so nothing changed there. [glass], [desktop],
    [clients]

12. Reading: "I want to support resizing in the future" means that the
    person can resize the desktop's set-up and chat window later. It is
    not built or tested in S4. [desktop]

13. Reading: "the desktop set-up has no microphone toggle" holds for the
    desktop only. The pane list covers phones and tablets too, and the
    microphone stays on their last pane until their threads decide
    otherwise. [pairing]

14. Reading: a follow-up window that ends with nothing said, in silence
    or after sound that held no words, is logged by summoning with the
    one existing reason "follow_up_timed_out", and is never a false
    wake. No second reason is added. [summoning], [wake word]

15. Reading: decision 1131's "each wake word wakes at most once per
    turn" is kept per assistant: when one assistant has two wake phrases
    and both are said in one turn, the assistant wakes once, since both
    phrases call the same assistant. [wake word]

16. At exactly 520 wide, does a settings group lay its fields in two
    columns or in one? The design says two columns "only while it is 520
    wide or more", so exactly 520 is two columns. The approved page's
    style has `max-width: 520px`, which includes 520, so at exactly 520
    the page shows one column. Built for now: two columns from 520 up, as
    the text says. Drawn on [the settings group
    page](design/visual/components/composed/settings-group.html).
    Suggested answer: the text holds; the page's style is brought in step
    with it, so that one column is shown only below 520.
    (from 6. Visual design, Tokens and components) [components]

17. When does a wrong word typed to confirm a dangerous action show as
    wrong? Built for now: only once as many letters are typed as the word
    has, or more, and it is not the word; a shorter start such as "Re"
    shows nothing. The check uses the typed text as it is. The approved
    page says the error line appears only once a whole wrong word is
    typed, and draws "Reboot" with the error line; it does not say what
    counts as whole.
    Suggested answer: Only once as many letters are typed as the word has,
    or more; a shorter start such as 'Re' shows nothing.
    (from 6. Visual design, Tokens and components) [components]

18. The wake word interface takes sensitivity as the lowest match score
    that wakes, from 0 to 1, so a higher value wakes less often. The
    Speech page shows a sensitivity slider, where a person expects higher
    to wake more easily. How does the slider's value map to the stored
    value?
    Suggested answer: the slider shows sensitivity, so higher wakes more
    easily, and the stored threshold is one minus the slider value.
    (from 2. Next) [wake word]

19. The design counts a wake that the person cancelled as a false wake.
    Summoning has no cancel path yet, so that kind is never recorded as
    a false wake in the summoning log. When is it added?
    Suggested answer: when the summoning design gets its cancel event; the
    summoning log then records it as a false wake.
    (from 2. Next) [summoning], [wake word]


20. Reading: the character tags and pauses of a clause that gets no sound,
    such as when the voice fails for it, are dropped, like the tags of a
    clause that is never played. "Keep listening" and "end" still take effect
    after the answer. [character-control]

21. Reading: each subject keeps its state in its own tables, which are the
    store; the event log records each change and carries it to devices,
    written in the same transaction. This is the owner's loose answer on
    whether the events table is the only store. [data]

22. Reading: platforms other than the self-hosted servers, YouTube, Plex
    and Spotify come to the media player after the first release, not in
    it. The rest of the media player answer is decisions 1207,
    1208 and 1522 to 1526.
    [a2ui], [packages]

23. Reading: a device that is not yet registered may read the rooms
    list (`rooms.list`, decision 1206) only once its code or invite is
    accepted, so a stranger on the network does not see the household's
    room names. Any signed-in device may read it too. [pairing],
    [packages]

24. Reading: a false wake counts at the time the summoner logs it (the
    `decided_at` of the summoning log row, when the wake is classified as
    false, a few seconds after the wake itself), not at the time of the
    wake. A wake at 23:59:58 that is classified at 00:00:04 counts for the
    next day. [wake word]

25. Reading: stored request timelines are deleted after 30 days. The
    owner chose a limit by age (decision 1326) and did not name the
    number of days. [voice]

Admin pages: a member's own things (readings):

26. Reading: a feature page in the admin panel is mainly for
    configuration and for admin tasks, such as creating and managing
    wallpaper galleries. Content that belongs to people is not managed
    there; that happens through the clients. A feature page may show such
    content read-only, so an admin can see what people are doing.
    Feedback (owner, 2026-12-12): "I think a feature page is not needed
    to be read by the end user. By a normal member."
    Reading: feature pages are for admins only. A normal member does not
    need to read them, so a member sees no feature pages (decision 1539).
    Whether an admin's feature page shows people's content read-only is
    still to confirm.
    [admin panel]

Admin pages: people and devices (suggested answers and readings):

27. Reading: the admin panel has no screen for a code from a signed-in
    device; the owner describes only codes an admin generates. Whether a
    client app shows a code from a signed-in device is a question for the
    client packages. The people and devices package proves
    `signin.code_for_device` in its end-to-end test only.
    Feedback (owner, 2026-12-12): "A code is single use only. So once
    signed in, it's not needed anymore. So we don't need to show it
    anywhere"
    Feedback (owner, 2026-12-12): "We only show the code to ones still
    active to be claimed, so we don't show it after it's claimed"
    Feedback (owner, 2026-12-12): "in the admin panel, you are able to
    generate a device code, right? Then it's visible on the generator
    because I don't know how else you hand it out, right? Then you give
    it to a device or to a person for their device. They register their
    device, the code is used, and then it's never shown again because it
    is used."
    (from 2. Next) [web admin], [pairing]

Desktop listening setting (suggested answers):

28. What does the listening page show on a desktop without the
    GlobalShortcuts portal (COSMIC, Sway, older GNOME), where the person
    binds a command in the desktop's own settings? It is not drawn. For
    now the page shows the "could not be registered" banner.
    Suggested answer: the Push-to-talk group shows the command
    `heem-client --toggle-microphone` with a Copy button and the line
    "Add this command as a shortcut in your desktop's keyboard settings.
    Each press turns the microphone on or off."
    (from 6. Visual design, The clients) [visual desktop], [desktop]

Typed turns and reply tags (reading):

29. On a typed turn, is `[[listen]]` offered and acted on?
    Reading: a tag is used only where the figure and the device support
    it; `[[listen]]` on a typed turn is offered only when the device can
    listen, and is otherwise not offered.
    (from GitHub issue 418, point 2) [reply tags]

A layout that cannot be drawn (reading):

29a. Reading: a device does not keep or announce a server-sent layout
    whose shape is not valid A2UI, and when a kept layout fails to draw,
    the screen falls back to the bundled layout.
    (from A2UI renderer and bundled layouts, review round 1) [a2ui]

Work that no package builds (suggested answers):

30. Which package builds the voice enrolment screens, and when? The
    server takes `enrolment.submit` and `enrolment.delete`, but no
    package builds the screens where a person records the wake words,
    reads the five sentences or deletes their voice, and the screens are
    not drawn.
    Suggested answer: a design package "Design: voice enrolment screens"
    in stage 4, then a new building package "Voice enrolment screens" in
    stage 5, for the desktop app and the phone app. It needs Voice wired
    in the server, Desktop voice and Android voice service.
    (from 1. Now) [speaker identification]

31. Which package builds the device side of the clipboard, and when? The
    Clipboard package keeps the history and shows it in the launcher, but
    no package lists watching the clipboard on X11, on Wayland through
    the data-control protocol or on GNOME through our extension, nor the
    Android side: sharing to Heem, the "Send clipboard" button, and
    writing an item from another device to the phone's clipboard.
    Suggested answer: add these as bullets to the Clipboard package in
    stage 5. The GNOME extension's part is a small pull request in Linux
    glue's folder. Clipboard then also needs Linux glue and Android voice
    service.
    (from 1. Now) [clipboard]

32. Which package makes the launcher start applications, and when? The
    desktop design says the launcher starts applications and keeps their
    index on the desktop. The Launcher package builds search, actions and
    timers, but no index of the installed applications.
    Suggested answer: a new package "Launcher: applications" in stage 5:
    an index of the installed applications from their desktop entries on
    Linux, kept in the device store, found and started from the launcher.
    It needs Launcher and Device store.
    (from 1. Now) [desktop]

33. Which package builds "Report a bug" and "Suggest a feature" in the
    apps, and when? The Feedback package leaves the app's part to each
    client package, but no client package lists it. The protocol has no
    message with which an app files a report, and the screen is not
    drawn.
    Suggested answer: a new package "Report a bug from the apps" in stage
    5: a device message that files a report with the app's version,
    platform, device type and recent log lines, and the screen in the
    settings of the desktop and phone apps, drawn first. It needs
    Feedback, Notifications wired in the server and Shared screens on the
    phone.
    (from 1. Now) [feedback]

34. Which package builds resetting a device and signing out on the
    clients, and when? The design puts them in a section for dangerous
    actions at the end of the settings, on every client. A reset clears
    the device and returns it to its first-run screen. The server already
    removes a person's own device (`devices.revoke`), but no client
    package builds the section.
    Suggested answer: a new package "Reset and sign out on the clients"
    in stage 5, for the desktop app and the phone app, with the danger
    section component and `devices.revoke`. It needs Shared screens in
    the desktop app, Shared screens on the phone and Device store. The
    voice page gets it with its own package.
    (from 1. Now) [settings]

35. Which package tells an admin that an update is ready, with Accept and
    "Skip this version"? Updates and backups checks for a release and
    updates once an admin accepts, but does not list the notice.
    Suggested answer: add a bullet to Updates and backups: a notification
    to every admin, through Notifications and routing, with the actions
    Accept and "Skip this version"; skipping sets the ignored version.
    (from 1. Now) [server]

36. Which package shows the ElevenLabs referral link, marked as a
    referral link next to it? Cloud speech builds ElevenLabs, but no
    package lists the link or its mark.
    Suggested answer: add a bullet to Cloud speech: where the Speech page
    and the set-up suggest ElevenLabs, the link is the referral link with
    its mark, in a small pull request in the admin panel's Speech page.
    (from 1. Now) [licensing]

## 1. Now

37. Which package builds several accounts on one desktop, with the
    account switch and the passcode, and when? The design has them
    (decisions 50, 94 and 540), and only the person picker component is
    built. Options: (a) a new package "Desktop accounts" in stage 5,
    before the first release; (b) after the first release, with one
    account per computer until then. [desktop]
38. Which package adds the "push-to-talk pressed / released" voice
    message, and when? The fake inventory names no package for it.
    Options: (a) a new package in stage 5, before the first release: the
    message in the protocol, the server listening without the wake word
    and ending the request at release, and the desktop sending it; (b)
    after the first release, with the wake word still needed until then.
    [desktop]
39. Where are the household's accent and a device's accent chosen, and
    which package builds it? Only a person's Accent page is built; the
    settings already hold `accent_name` for the household and a device
    (decision 1250). Options: (a) both in the admin panel, the
    household's on a household page and a device's on the device's page,
    in a new package "Admin pages: accents" in stage 5; (b) the
    household's in the admin panel and a device's in that device's own
    settings; (c) after the first release. [admin panel]
40. Which package puts the empty, waiting and out-of-reach states into
    the screens, and when? The Quiet states component is built and a few
    screens use parts of it, but no package's "Done when" checks them,
    and no app shows the "Home cannot be reached" banner. Options: (a)
    each screen package adds them to its own "Done when" from now on, and
    the joined packages check them; (b) a new package "Quiet states in
    the apps" in stage 5; (c) after the first release, as hardening.
    [clients]
41. Which package plays the notification sound and the listening tone,
    makes the phone vibrate, and builds the switches for sounds and
    vibration on each device, and when? The three sounds are in
    `packages/assets`, but nothing plays them. How a ringing timer
    reaches the person is question 70. Options: (a) a new package "Sounds
    and vibration" in stage 5; (b) bullets in Desktop voice, Android
    voice service and the notification packages; (c) after the first
    release, with the screen alone until then. [motion]

## 2. Next

### Summoning

42. For the Summoning / Voice loop thread: build how a wake-word or typed
   conversation goes on and ends (decisions 1498 to 1504). The code still
   closes them after 30 seconds and still has the winding-down state, the
   close-time setting and the two-minute memory. Button calls
   (`call.start`) are built in package Call messages and stay open until
   End. [summoning]
43. What are the key and the admin page of the setting for the long
   silence that ends a conversation? [summoning]

### Described screens

44. Which base components does the catalog hold at the first release, and
   may an assistant lay them out freely or only in set arrangements?
   [a2ui]
45. How is what a person enters in a composed card checked and sent back to
   the assistant? [a2ui]

### Clients

46. The advanced line of a conversation shows "Tools: ..." (decision 675),
   while a device is not told that a tool is called (decision 883). Which
   holds: is the line dropped, or does the server tell a device which
   tools ran, for a person who has the advanced mode on? [protocol]
47. The Timers admin page is not designed. A page built on a reading
   stays in pull request #168 as a read-only placeholder (decision 1459):
   household alarms and running timers are shown, nothing is written.
   Changing alarms waits for the approved design.
   Feedback (owner, 2026-12-09): design it before implementing, using
   existing components and existing views as examples. The page is
   reworked after the design is approved. This is design work for a
   design thread the owner starts.
   [timers] [admin panel]
48. The Lists admin page is not designed. A page built on a reading
   stays in pull request #168 as a read-only placeholder (decision 1459):
   household lists only (private lists are not shown), nothing is
   written. Renaming a list or removing an entry waits for the approved
   design.
   Feedback (owner, 2026-12-09): design it before implementing, using
   existing components and existing views as examples. The page is
   reworked after the design is approved. This is design work for a
   design thread the owner starts.
   [lists]
49. The Email admin page is not designed. A page built on a reading
   stays in pull request #168 as a placeholder: the household's sending
   mail account, read-only, and how long new emails of the household's
   accounts are kept: 1 day, 1 week (the default), 1 month or 3 months.
   Feedback (owner, 2026-12-09): design it before implementing, using
   existing components and existing views as examples. The page is
   reworked after the design is approved. This is design work for a
   design thread the owner starts.
   [email]
50. The Clipboard admin page is not designed. A page built on a reading
   stays in pull request #168 as a placeholder: household defaults only.
   The history limit is forever (the default), 1 month or 1 year. Copies
   from a password manager are synced: off. The size limit is 50 MB. No
   one's history is shown.
   Feedback (owner, 2026-12-09): design it before implementing, using
   existing components and existing views as examples. The page is
   reworked after the design is approved. This is design work for a
   design thread the owner starts.
   [clipboard]
51. Does an admin change another person's notification routing, or only
   view it? The work package "Admin pages: features" says view and
   change, and the Routing page is built that way. The owner later said
   that notifications for other people should not be configured in the
   admin panel. Until answered, the page stays as built.
   [notifications]
52. What does the read-only view of people's content on a feature page
   leave out? The owner's example: a birthday gift list that the admin
   should not see. Belongs to the design of the timers, lists, email and
   clipboard pages. [web admin] [lists]
53. Which component is the assistant's card on top of the Overview? The
   phone design and the components page show it, but no component is
   named for it. The screens package draws it with a notification row for
   now. [mobile] [components]
   Feedback (owner, 2026-12-09): keep the notification row for now; a
   component thread designs the card.

### Speech

### The harness

## 3. Later

### Data and settings

54. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]
55. Where does an archived conversation show, and how long after it is
   archived is it deleted? [assistants], [talking screens]

### Identity and guests


### Voice and the character

56. Which default strictness replaces the interim one after a test in a
   real room? Until then it is 0.6. Set during the build, after that test. [speaker identification]
57. Which default wake word sensitivity replaces the interim one after a
   test in a real room? Until then it is 0.8. Set during the build, after
   that test. [wake word]
58. How long are the rows of the summoning log, the access-log entries
   and the settings audit entries kept, and is speech without a wake
   word on an idle device stored at all? Every event is now one row, and
   nothing is deleted. The access log and the settings audit log are
   decided together with this. [summoning], [identity], [settings]
59. Where do the interruption numbers that [settings] says only an admin
   changes (2000 ms, 500 ms and 4000 ms) go later, and how do they relate
   to the silence timings of each assistant (250 ms and 600 ms, set per
   assistant)? They are not on the Speech page for now, and keep their
   defaults. [admin panel], [assistants]

### The harness and memory

60. After the first release: may an assistant search a person's past
   conversations, and is a short summary of each kept for that? The text
   itself is kept already. [harness memory]
61. After the first release: does "remember this for me" go to memory
   instead of a list entry, and are the entries kept that way before then
   moved into memory? [harness memory]
62. Is there a memory of the household, who may add to it, and may guests
   hear it? [harness memory]
63. Does an assistant say when it uses something it remembered, such as
   "you told me last week"? Is there a switch to turn memory off for a
   person? [harness memory]
64. After the first release: may a household install outside tool
   servers at all, and is it enough that only an admin may? [harness
   tools]
65. May a person have an answer remembered ("always allow this"), and for
   which risks? [harness tools]
66. After the first release: may a household add skills, and who may: an
   admin only, or a person for their own assistant? [harness skills]
67. Skills with scripts: are they wanted at all, given that they need a
   closed place to run and an admin's approval for each? [harness
   skills]
68. After the first release: is a fast model put in front of a slow one,
   so that a subscription can be used for speech without waiting for it?
   This would change decision 80, since an assistant would use two
   providers. [harness voice]
69. Is there a limit to what one person, or one piece of background work,
   may use of the AI in a day, and who sets it? [harness voice]

### Clients

70. How does a timer that the desktop app rings from its own copy reach
   the person? The app emits a `heem-timers:ringing` event, and nothing
   shows or plays it yet. The design has the alarm sound, repeated while
   it rings, and a ringing timer first in the lists and timers area, but
   not what happens when that area is not open or the window is hidden.
   Options: (a) the page plays the alarm sound on repeat and opens the
   lists and timers area with the ringing timer first, built by the lists
   and timers screens package; (b) an OS notification with the alarm
   sound, through a notification plugin; (c) both. For the lists and
   timers screens thread, which settles it; the pull requests of "Timer
   and list messages" do not wait for it. [timers], [desktop]
71. Which of the three container routes brings Spotify to the media
   player after the first release: Soloist, the desktop client, or
   go-librespot? The user adds the client; Heem ships only its own
   side. See [media sources](design/technical/media-sources.md#spotify).
   [a2ui]

### Described screens, tokens and the repository

72. Where the translations live, when a second language is added. English
    is the only language at first, so this is not worked out now. The
    strings could sit in one folder at the root with a text direction for
    each language, or in each crate and app that uses them. The owner does
    not want this worked out before a second language is added.
    [repository]
73. Which web address does the project use? heem.com, heem.app, heem.nl
    and heem.dev are taken. A prefix is likely, such as getheem.com.
    [visual identity], [repository]
74. How does the core wait, for a time-out or the next ping, without a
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

75. Whether audio on the same connection is fast enough, or needs a
    separate audio connection, and whether JSON is fast enough for sync of
    large histories, or a compact sync format is needed. To be measured
    when the first devices exist. [protocol]

### Identity and guests


### Notifications and approvals


### Voice and the character

76. Which small model finds the wake word in a stream, after the first
    release, and is its licence fit for hardware that is sold? The first
    release finds the wake word in a transcript, so this is not needed
    before it. The design plans the keyword spotting of sherpa-onnx with
    a model the project trains itself. The research also checks the
    licence of the published model's weights against the rule that the
    weights decide (decision 920): if it is fit, the project may not
    need to train its own. [wake word]

### The harness

77. How a local model on a small box fares with our own loop, and whether
    Ollama keeps the start of a prompt ready between requests. Measured
    in the package "Ollama provider". [harness backends]
78. Which share of what a household says the fast path can handle. Home
    Assistant publishes no number. Only needed if the fast path is
    wanted. [harness voice]
79. How fast a small box reads the kept memories at the start of a
    conversation, and whether searching by words is enough in Dutch.
    [harness memory]

### Described screens, tokens and the repository

80. Can a model repair a screen well enough from one mistake per round,
    with no line number on a checking mistake? This is tried with a real
    model when the cards are built. [a2ui]
81. Does `@a2ui/react` draw a surface whose components come from two
    catalogues, the basic one and ours? The crate marks each component
    with its catalogue. This is tried when the renderer is built. [a2ui]
82. Do passkeys work with the server's own certificate? They need a secure
   page and a domain name in the browser. The owner does not want this
   worked out now. [repository]
83. What does the renderer cost in time against plain React? This is
    measured when it is built. [a2ui]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

84. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons

85. Which icons are added to the set? Builders missed: a phone (a call),
   code, an eye and a crossed eye (show and hide), a wrench (tools), an
   arrow pointing left (back), and a side bar (to show and hide it).
   [shape]


### Motion and sound

86. How does a sheet close: which duration and which easing? The approved
   sheet page says it shrinks back into what opened it, and with reduced
   motion only fades, but gives no duration or easing for closing. The
   motion page lists Slow (420 ms) for a sheet and says sheets end with
   the light overshoot, without saying if closing is meant. Built for
   now: the Slow duration with the standard easing, no overshoot,
   shrinking back into its origin; only a fade with reduced motion.
   Drawn on [the sheet page](design/visual/components/composed/sheet.html).
   [components], [motion]

### Tokens and components

87. Should the tablet's welcome step have the languages and the language
   chip? The admin panel design says the language is chosen on the
   welcome step, but the tablet mockup has none. Drawn on [the set-up
   pane page](design/visual/components/composed/setup-pane.html).
   [components], [visual tablet]
88. Should a bar over text be more solid where glass cannot be blurred?
   Drawn: the usual flat glass, through which the settings under the bar
   show faintly. Note: the tab bar page says without blur the bar is
   "flat, almost solid glass", but its style sets a solid ground. Built
   for now: the solid ground, as drawn. Which holds? Drawn on [the tab
   bar page](design/visual/components/composed/tab-bar.html).
   [components]
89. Who gives the media player its items, and does a video ever have a
   next one? [components], [a2ui]
90. Do spaces at the start or end of the typed word count? The approved
   danger section page decides capitals (they do not count) but draws no
   spaces. Built for now: the typed text is used as it is, so " Reset"
   does not make the button work. Drawn on [the danger section
   page](design/visual/components/composed/danger-section.html).
   [components]

### Assistant visuals


### The clients

91. How does a person reach the settings of the voice page, which has no
    menu? [visual voice page]
92. What fills the last place of the idle tablet's shelf? The glance bar
   board shows three ways. Drawn on [the idle shelf
   page](design/visual/components/composed/idle-shelf.html). [visual
   tablet]
93. How does a person get from the idle screen of a household tablet to
   its areas, such as the Overview? [visual tablet]
94. Which four areas does a household tablet have at first? The tablet
   mockup pins Juno, Lists, Timeline and Chat, and the admin mockup shows
   another four: Overview, Timers, Lists and Assistant. [visual tablet]
95. What does a household tablet show when a recognised person's chip
   is up and a later voice in the same conversation is refused? The
   server forgets the chip, but no message tells the tablet, so the chip
   stays and a touch on it does nothing. [speaker identification]
   [visual tablet]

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
