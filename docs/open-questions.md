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
5. In the package "Models and notices": when does the download of the
   speech models start? Options: (a) on the speech step's Continue, and
   the step waits until it is done; (b) in the background as soon as
   set-up starts, and the speech step shows progress and waits only if
   it is not done; (c) after set-up ends, shown on the Speech page.
   Suggested answer: (b). The download is about 200 MB and takes time;
   the earlier steps hide it. Needs a preview.
   (from the package "Models and notices") [web admin]
6. In the package "Models and notices": what happens when the download
   fails or there is no network? Options: (a) an error with Retry, and
   set-up cannot finish without the models; (b) an error with Retry and
   "Skip for now", set-up finishes, and the Speech page offers the
   download later.
   Suggested answer: (b). A box must not be stuck in set-up because of a
   mirror. Needs a preview.
   (from the package "Models and notices") [web admin]
7. In the package "Models and notices": where does the model catalogue
   live? Options: (a) Rust code in `crates/voice/src/catalogue.rs`, and
   xtask depends on heem-voice; (b) a data file
   (`crates/voice/models.toml`) read by the server (`include_str!`) and
   by xtask.
   Suggested answer: (b). xtask then does not build sherpa-onnx and
   espeak-ng.
   (from the package "Models and notices") [licensing and hardware]
8. In the package "Models and notices": where are the models downloaded
   from? Options: (a) upstream: k2-fsa GitHub releases and Hugging Face
   `rhasspy/piper-voices`, with a pinned SHA-256; (b) our own copies in
   a GitHub release of this repository.
   Suggested answer: (a) for now. No hosting is needed and the checksums
   guard against changes. Decision 918 says the server patches Piper
   files on load, so the checksum is of the downloaded file.
   (from the package "Models and notices") [licensing and hardware]
9. In the package "Models and notices": which models are downloaded at
   set-up? Options: (a) Moonshine tiny en int8, silero VAD, Piper
   ljspeech medium and 3D-Speaker CAM++ (decision 923); (b) the same
   plus Kokoro.
   Suggested answer: (a). It is what the server loads today; Kokoro
   stays a later choice.
   (from the package "Models and notices") [licensing and hardware]
10. In the package "Models and notices": which variants are downloaded:
    Moonshine tiny or base, and Piper ljspeech medium or high?
    Suggested answer: Moonshine tiny int8 and Piper ljspeech medium, as
    the code and tests use today and as "Set-up starts small" says.
    (from the package "Models and notices") [licensing and hardware]
11. In the package "Models and notices": where is About in each app?
    Options: (a) web-admin: a side-bar entry "About"; client: Settings
    -> About; (b) web-admin: under Settings; client: Settings -> About;
    (c) a link in the footer of each app.
    Suggested answer: (a). Needs a preview, most of all for web-admin.
    (from the package "Models and notices") [licensing and hardware]
    [web admin]
12. In the package "Models and notices": what is the layout of the
    Licences screen? Options: (a) one list grouped by kind, and a row
    opens the full text on a second panel; (b) the groups as tabs; (c)
    one long page with every text expanded.
    Suggested answer: (a). It is a short list on a phone and has the
    same drill-in as the voice selector. Needs a preview.
    (from the package "Models and notices") [licensing and hardware]
13. In the package "Models and notices": how is attribution shown in the
    set-up speech pane? Options: (a) one row per model with its name,
    licence, "by <publisher>" with a link, and size; (b) one line under
    the lead text, such as "Downloads Moonshine (MIT) and Piper ljspeech
    (public domain)", with a "Details" link.
    Suggested answer: (a), with the size and the progress in the same
    row. Needs a preview.
    (from the package "Models and notices") [web admin]
14. In the package "Models and notices": which crates and packages does
    the Licences screen list? Options: (a) per app, only the crates
    linked into that app's binary and the npm packages bundled into its
    front end; (b) one list for the whole workspace in every app.
    Suggested answer: (a). It is what each app ships; build tools are
    not listed.
    (from the package "Models and notices") [licensing and hardware]
15. In the package "Models and notices": is the generated licence list
    committed or made at build time only? Options: (a) made at build
    time and git-ignored, with typecheck and Storybook using a small
    fixture; (b) committed, and CI checks that it is current.
    Suggested answer: (a). Decision 740 says "generated at build time",
    and it keeps a large file out of git.
    (from the package "Models and notices") [licensing and hardware]
16. In the package "Models and notices": what is "the model step in
    `.github/workflows`"? Options: (a) a CI job that downloads the
    catalogue files, checks the checksums and runs the ignored model
    tests; (b) a release step that bundles the models (this contradicts
    decision 863); (c) a scheduled job that only checks that the
    upstream addresses still give the pinned files.
    Suggested answer: (a), also on a weekly schedule, so that a moved
    upstream file is seen early.
    (from the package "Models and notices") [licensing and hardware]
17. In the package "Models and notices": which models does the client's
    Licences screen list? Options: (a) only those the client itself runs
    or ships; (b) also the server's models, since the product uses them.
    Suggested answer: (a). The admin panel, served by the server, lists
    the server's models.
    (from the package "Models and notices") [licensing and hardware]
18. In the package "Models and notices": does the release also ship a
    plain-text third-party notice next to the server? Options: (a) no,
    the admin panel's Licences screen is enough; (b) yes,
    `THIRD-PARTY.txt` from the same xtask output.
    Suggested answer: (b). It is cheap and covers the binary when no
    panel runs.
    (from the package "Models and notices") [licensing and hardware]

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
    The two referral link pull requests wait for it.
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
    with no line number on a checking mistake? This is tried with a real
    model when the cards are built. [a2ui]
37. Does `@a2ui/react` draw a surface whose components come from two
    catalogues, the basic one and ours? The crate marks each component
    with its catalogue. This is tried when the renderer is built. [a2ui]
38. Do passkeys work with the server's own certificate? They need a secure
    page and a domain name in the browser. The owner does not want this
    worked out now. [repository]
39. What does the renderer cost in time against plain React? This is
    measured when it is built. [a2ui]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

40. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound

41. How does a sheet close: which duration and which easing? The approved
    sheet page says it shrinks back into what opened it, and with reduced
    motion only fades, but gives no duration or easing for closing. The
    motion page lists Slow (420 ms) for a sheet and says sheets end with
    the light overshoot, without saying if closing is meant. Built for
    now: the Slow duration with the standard easing, no overshoot,
    shrinking back into its origin; only a fade with reduced motion.
    Drawn on [the sheet page](design/visual/components/composed/sheet.html).
    [components], [motion]

### Tokens and components

42. Should a bar over text be more solid where glass cannot be blurred?
    Drawn: the usual flat glass, through which the settings under the bar
    show faintly. Note: the tab bar page says without blur the bar is
    "flat, almost solid glass", but its style sets a solid ground. Built
    for now: the solid ground, as drawn. Which holds? Drawn on [the tab
    bar page](design/visual/components/composed/tab-bar.html).
    [components]

### Assistant visuals


### The clients

43. How does a person reach the settings of the voice page, which has no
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
