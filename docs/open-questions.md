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

1. When more than one assistant is assigned to a desktop device, which
   one does the desktop show? Today it shows only the oldest assigned one
   (`apps/client/src/screens/useSession.ts:69`).
   Reading: the desktop supports several assigned assistants the same
   way the phone does, instead of showing only one. The phone's way is
   in [the phone design](design/visual/phone.md) (with several
   assistants, the name in the top bar opens a menu of them) and
   [the talking screens](design/visual/talking-screens.md). Building it
   is work for the desktop thread, not this pull request.
   (from the M2 joined screens run) [desktop]
2. What does decision 727 mean by "until then GNOME shows the system's
   notifications"? On GNOME the app also needs to be the notification
   service.
   Reading: with our GNOME extension enabled, the app is the notification
   service on GNOME too. The extension hands the name
   `org.freedesktop.Notifications` to the app. Before GNOME 49, GNOME
   Shell releases the name. From GNOME 49 a separate GNOME helper process
   owns it, which the extension cannot release, so the extension ends that
   process, and starts it again when the extension is disabled. On GNOME
   42 too a separate GNOME helper may own the name (review finding), so
   the extension hands over whatever owns it.
   Reading: the extension supports a wide range of GNOME versions, older
   ones included, because the owner uses an older GNOME; the build for
   GNOME before 45 is tested in a real older shell, not only
   syntax-checked.
   (from 2. Next) [desktop]
3. In the package "Claude Code and Codex": what can an admin do with an
   installed tool besides install, sign in and update? (The owner decided
   that updating to the new fixed version is built in this package, and
   said nothing about signing out and removing.)
   Reading: sign out and remove come later, in small pull requests of
   their own.
   [admin panel] [ai providers]
4. In the package "Claude Code and Codex": how is a test of Claude Code
   or Codex made, as they have no key and a chat call would use the
   person's subscription? (Decision 1809 says "set up" means installed
   and signed in, and says nothing about the test.)
   Reading: for Claude Code and Codex the test is the tool's own check
   (installed version and signed in), not a chat call.
   (from decision 1809) [ai providers]
5. In the package "Cloud speech": what does the ElevenLabs link show
   until the owner has a referral address? The owner (19 December 2026,
   dictated): "No, leave it for now. Just have it linked to the websites
   for now until we update the actual referral links."
   Reading: until the owner gives a referral address, the link goes to
   the plain ElevenLabs website, `https://elevenlabs.io`. As that address
   is not a referral link, the words "Referral link" are not shown next
   to it; they show as soon as the address is a referral address. With
   the plain address the two pull requests (#565, #566) may be merged.
   (from 3. Later) [licensing] [admin panel]
6. Push-to-talk: what does pressing do while the reply plays? The owner
   chose "Stops when you speak: the reply plays on until you really say
   something, then it stops" (decision 1982).
   Reading: while the key is held, the reply stops for good at the first
   recognised words, without the 2 seconds of speech of decision 1100,
   which stay for speech without the key. With a recogniser that gives no
   text while someone speaks, that is the first short pause or the
   release. A tap, or a hold with no words, leaves the reply playing to
   its end. Words said from the press on belong to the request, also
   those said before the reply stopped. The reply's own sound does not
   count as words. (from decision 1982) [summoning]
7. Push-to-talk: what does pressing do while the assistant is still
   thinking? The owner approved that the new request replaces the one
   being worked on (decision 1983).
   Reading: the request being worked on is replaced only once words are
   said in the hold. A tap while thinking changes nothing.
   (from decision 1983) [summoning]
8. Push-to-talk: what does pressing do during a call started with a
   button (`call.start`)?
   Reading: the press is ignored, since a call listens without a wake
   word until End. The call still answers at each pause.
   (from the review of #613) [summoning]

### Cards an assistant composes

9. An assistant may use all of A2UI's basic catalogue (decision 2046).
   What then protects against untrusted content?
   Reading: the rule under "Untrusted content" still holds. Text always
   shows as plain characters, never as markdown. The server refuses a
   card with `Image`, `Video`, `AudioPlayer` or `openUrl` as long as
   content from outside is in the history the model is given, which is
   normally the rest of the conversation. A new conversation starts
   clean. Finding music in a media source counts as content from outside
   too. The media player card and the email card stay allowed: an
   assistant gives them only an id, never an address. For a YouTube item,
   Heem itself makes the address of YouTube's player from the video's id.
   (from decision 2046) [a2ui]
10. How does "Open in mail" on the desktop use the default mail opener
    (decision 2050)?
    Reading: the desktop looks up the system's default handler for mail.
    An application is asked to open that exact message by its
    Message-ID, through a `mid:` link; when the handler is a browser, the
    message is opened in Gmail by a search on its Message-ID. When nothing can open it, one
    line says so. (from decision 2050) [email]
11. Where does a sender's address that is too long for its line start
    (decision 2059)?
    Reading: at its end, as the domain that counts stands there. An edge
    where the line goes on is faded. Otherwise a long address could look
    like that of a bank until it is scrolled. (from decision 2059)
    [components]

### Reset and sign out on the clients

12. How does Sign out differ from Reset on the desktop and the phone?
    Options: (a) Sign out removes the device at the server and clears
    everything of the person and the household, but keeps this computer's
    own choices: listening mode, push-to-talk keys and microphone. It
    needs home. Reset clears those too and also works without home;
    (b) both clear the same, and only Reset works without home; (c) Reset
    only, with no Sign out on the clients.
    Suggested answer: (a), because it matches the admin panel's sign-out
    (decision 1086) and the rule for dangerous actions, and gives each
    action a reason to exist. The phone has none of those three choices,
    so there the only difference is working without home.
    (from 2. Next) [settings]
13. What does Reset do when the server answers with an error, instead of
    being out of reach? Options: (a) clear anyway, as when home is out of
    reach; (b) stop, show the error and offer "Clear anyway".
    Suggested answer: (a), because the person has typed the word, and a
    device that cannot be reset is worse than a record an admin can
    remove.
    (from 2. Next) [settings]
14. Where does the dangerous section go in the settings of the desktop
    and the phone, and what does it say? Options: (a) a last group
    "Dangerous actions" after About, with both rows; (b) at the foot of
    the About page. Suggested words for both:
    "Reset this app": "Erases its settings and sets it up again." Opened:
    "This app forgets who you are, its settings and everything it keeps
    on this device. Changes still waiting to be sent are lost. It
    restarts and asks to be set up again. If home cannot be reached, an
    admin removes the device from the list." Word: Reset.
    "Sign out": "Removes you from this device." Opened: "This device is
    removed from your household and forgets everything of yours. Changes
    still waiting to be sent are lost. It restarts and asks you to sign
    in again." Word: Sign out.
    Suggested answer: (a) with these words, because the design asks for a
    section of its own at the end of the settings.
    (from 2. Next) [settings]
15. How does the household tablet know that an admin is there? Options:
    (a) a quiet row "For an admin" at the end of its settings asks for an
    admin's emailed code, as for leaving kiosk mode. Only then does the
    dangerous section show. The same confirmation lets the server accept
    this tablet's own removal, for 5 minutes, on that connection and for
    itself only. It is built with issue #531; (b) no code: the section
    shows to everyone and the typed word is the only guard, against
    decision 1626; (c) no section on the tablet, and an admin resets it
    from the admin panel, which changes decision 1626.
    Suggested answer: (a), because it is the only way to recognise an
    admin at a tablet that the design records. It adds server work to a
    package described as front-end only.
    (from 2. Next) [household tablet]
16. Can the tablet be reset while home cannot be reached? No code can be
    checked then. Options: (a) no, and the row says that home cannot be
    reached; (b) yes, by anyone who types the word; (c) yes, if an admin
    confirmed earlier in the same run.
    Suggested answer: (a), because otherwise anyone could clear the
    tablet by switching off the Wi-Fi. It narrows "if home cannot be
    reached, the record stays" for the tablet: there nothing is cleared.
    (from 2. Next) [household tablet]
17. Is the marker for an unfinished reset a file rather than a database
    table? Options: (a) a file, `pending_reset.json`, next to
    `server.json`; (b) a table in the device store.
    Suggested answer: (a), because a marker inside the database is lost
    at the moment the database is deleted, which is when it is needed.
    (from 2. Next) [settings]
18. Does the household tablet get Sign out as well as Reset? Options:
    (a) Reset only; (b) both.
    Suggested answer: (a), because nobody is signed in on a household
    tablet, and decision 1626 names only the reset. The package says "the
    same section", so this needs a yes.
    (from 2. Next) [household tablet]

## 1. Now

## 2. Next

### Summoning

1. For the Summoning / Voice loop thread: build how a wake-word or typed
   conversation goes on and ends (decisions 1498 to 1504). The code still
   closes them after 30 seconds and still has the winding-down state, the
   close-time setting and the two-minute memory. Button calls
   (`call.start`) are built in package Call messages and stay open until
   End. [summoning]

### Described screens

### Clients

2. The Timers admin page is not designed. A page built on a reading
   stays in pull request #168 as a read-only placeholder (decision 1459):
   household alarms and running timers are shown, nothing is written.
   Changing alarms waits for the approved design. That design
   shows names and counts only (decision 1673), unlike the placeholder.
   Feedback (owner, 2026-12-09): design it before implementing, using
   existing components and existing views as examples. The page is
   reworked after the design is approved. This is design work for a
   design thread the owner starts.
   [timers] [admin panel]
3. The Lists admin page is not designed. A page built on a reading
   stays in pull request #168 as a read-only placeholder (decision 1459):
   household lists only (private lists are not shown), nothing is
   written. Renaming a list or removing an entry waits for the approved
   design. That design shows names and counts only (decision 1673).
   Feedback (owner, 2026-12-09): design it before implementing, using
   existing components and existing views as examples. The page is
   reworked after the design is approved. This is design work for a
   design thread the owner starts.
   [lists]
4. The Email admin page is not designed. A page built on a reading
   stays in pull request #168 as a placeholder: the household's sending
   mail account, read-only, and how long new emails of the household's
   accounts are kept: 1 day, 1 week (the default), 1 month or 3 months.
   Feedback (owner, 2026-12-09): design it before implementing, using
   existing components and existing views as examples. The page is
   reworked after the design is approved. This is design work for a
   design thread the owner starts.
   [email]
5. The household model for background work (decision 1710) has no
   control on an admin page yet. The server keeps it and has the admin
   messages to set, clear and read it. This is design work for a design
   thread the owner starts.
   [email] [admin panel]
6. The Clipboard admin page is not designed. A page built on a reading
   stays in pull request #168 as a placeholder: household defaults only.
   The history limit is forever (the default), 1 month or 1 year. The size
   limit is 50 MB. No one's history is shown.
   Feedback (owner, 2026-12-09): design it before implementing, using
   existing components and existing views as examples. The page is
   reworked after the design is approved. This is design work for a
   design thread the owner starts.
   [clipboard]
7. Which component is the assistant's card on top of the Overview? The
   phone design and the components page show it, but no component is
   named for it. The screens package draws it with a notification row for
   now. [mobile] [components]
   Feedback (owner, 2026-12-09): keep the notification row for now; a
   component thread designs the card.
8. The Admin panel tile sits in the All sheet, which only the narrow
   layout has. A phone in landscape or a tablet (600 or wider) has no
   way to open the admin panel from the app. Where does the link go in
   the wide layout? [mobile]

### Speech

### The harness

## 3. Later

### Data and settings

9. Sealed data and a password manager, after the first release: data
    only a person's own devices can read, with a recovery sheet and a
    recovery copy. The earlier answers on this are decisions 122 to 139.
    [vault]
10. Where does an archived conversation show, and how long after it is
    archived is it deleted? [assistants], [talking screens]

### Identity and guests


### Voice and the character

11. Which default strictness replaces the interim one after a test in a
    real room? Until then it is 0.6. Set during the build, after that test. [speaker identification]
12. Which default wake word sensitivity replaces the interim one after a
    test in a real room? Until then it is 0.8. Set during the build, after
    that test. [wake word]
13. How do the interruption numbers (2000 ms, 500 ms and 4000 ms) relate
    to the silence timings of each assistant (250 ms and 600 ms, set per
    assistant)? [admin panel], [assistants]
14. In the package "Cloud speech": which address is the ElevenLabs
    referral link, and where is it kept? No document gives the address.
    Feedback (19 December 2026): the owner has no referral address yet.
    The two pull requests (#565, #566) link to the plain ElevenLabs
    website until the owner gives the address.
    [licensing]

### The harness and memory

15. After the first release: may an assistant search a person's past
    conversations, and is a short summary of each kept for that? The text
    itself is kept already. [harness memory]
16. After the first release: does "remember this for me" go to memory
    instead of a list entry, and are the entries kept that way before then
    moved into memory? [harness memory]
17. Is there a memory of the household, who may add to it, and may guests
    hear it? [harness memory]
18. Does an assistant say when it uses something it remembered, such as
    "you told me last week"? Is there a switch to turn memory off for a
    person? [harness memory]
19. After the first release: may a household install outside tool
    servers at all, and is it enough that only an admin may? [harness
    tools]
20. May a person have an answer remembered ("always allow this"), and for
    which risks? [harness tools]
21. After the first release: may a household add skills, and who may: an
    admin only, or a person for their own assistant? [harness skills]
22. Skills with scripts: are they wanted at all, given that they need a
    closed place to run and an admin's approval for each? [harness
    skills]
23. After the first release: is a fast model put in front of a slow one,
    so that a subscription can be used for speech without waiting for it?
    This would change decision 80, since an assistant would use two
    providers. [harness voice]
24. Is there a limit to what one person, or one piece of background work,
    may use of the AI in a day, and who sets it? [harness voice]
25. What happens when a spoken vendor turn (a turn that Claude Code or
    Codex runs for the assistant) is cut short? Our store keeps only
    what was heard; the vendor keeps the whole answer. Options: (a)
    nothing in part 8 of "Claude Code and Codex"; (b) the next turn's
    input starts with a note of what was heard.
    Suggested answer: (a) now, (b) when spoken vendor turns are built.
    Waits for spoken vendor turns. [harness backends], [harness voice]
26. How does the outside-read mark (decision 983, milestone 3) work
    inside a vendor turn? The vendor runs calls in its own order, so our
    rule "hold the risky call until the reads of the batch are in"
    cannot be copied. Options: (a) the tool server marks the
    conversation after a call whose result comes from outside, and later
    calls see the mark; (b) a marked conversation is not served through
    a vendor tool.
    Suggested answer: (a), built with the email feature. Waits for the
    email feature (milestone 3). [harness tools]

### Clients

27. Which of the three container routes brings Spotify to the media
    player after the first release: Soloist, the desktop client, or
    go-librespot? The user adds the client; Heem ships only its own
    side. See [media sources](design/technical/media-sources.md#spotify).
    [a2ui]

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

32. Which small model finds the wake word in a stream, after the first
    release, and is its licence fit for hardware that is sold? The first
    release finds the wake word in a transcript, so this is not needed
    before it. The design plans the keyword spotting of sherpa-onnx with
    a model the project trains itself. The research also checks the
    licence of the published model's weights against the rule that the
    weights decide (decision 920): if it is fit, the project may not
    need to train its own. [wake word]

### The harness

33. How a local model on a small box fares with our own loop, and whether
    Ollama keeps the start of a prompt ready between requests. Measured
    in the package "Ollama provider". [harness backends]
34. Which share of what a household says the fast path can handle. Home
    Assistant publishes no number. Only needed if the fast path is
    wanted. [harness voice]
35. How fast a small box reads the kept memories at the start of a
    conversation, and whether searching by words is enough in Dutch.
    [harness memory]

### Described screens, tokens and the repository

36. Can a model repair a screen well enough from one mistake per round,
    with no line number on a checking mistake? The cards are built, and
    were tried with recorded replies only. It is still to be tried with a
    real model. The table `request_timeline_screens` then gives the
    number of rounds. [a2ui]
37. Do passkeys work with the server's own certificate? They need a secure
    page and a domain name in the browser. The owner does not want this
    worked out now. [repository]
38. What does the renderer cost in time against plain React? It is built,
    and this is not measured yet. [a2ui]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

39. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound

40. How does a sheet close: which duration and which easing? The approved
    sheet page says it shrinks back into what opened it, and with reduced
    motion only fades, but gives no duration or easing for closing. The
    motion page lists Slow (420 ms) for a sheet and says sheets end with
    the light overshoot, without saying if closing is meant. Built for
    now: the Slow duration with the standard easing, no overshoot,
    shrinking back into its origin; only a fade with reduced motion.
    Drawn on [the sheet page](design/visual/components/composed/sheet.html).
    [components], [motion]

### Tokens and components

41. Should a bar over text be more solid where glass cannot be blurred?
    Drawn: the usual flat glass, through which the settings under the bar
    show faintly. Note: the tab bar page says without blur the bar is
    "flat, almost solid glass", but its style sets a solid ground. Built
    for now: the solid ground, as drawn. Which holds? Drawn on [the tab
    bar page](design/visual/components/composed/tab-bar.html).
    [components]

### Assistant visuals


### The clients

42. How does a person reach the settings of the voice page, which has no
    menu? [visual voice page]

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
[visual voice enrolment]: design/visual/voice-enrolment.md
[talking screens]: design/visual/talking-screens.md
[harness]: design/technical/harness/README.md
[harness core]: design/technical/harness/core.md
[harness backends]: design/technical/harness/backends.md
[harness tools]: design/technical/harness/tools.md
[harness skills]: design/technical/harness/skills.md
[harness memory]: design/technical/harness/memory.md
[harness voice]: design/technical/harness/voice.md
[harness research]: design/technical/harness/research.md
