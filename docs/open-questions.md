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
the owner. The suggested answers below come from the start of the
composed level of the component library. Each waits for approval.

1. Does the composed level of the component library hold these
   components, the parts built from the core ones? There are 37, in this
   order:
   - card: the closed row for one thing, in its large and plain forms
   - sheet: the glass sheet that opens over a screen
   - leave sheet: the Save, Discard or Stay question
   - save bar: the count of unsaved changes with Discard and Save
   - top bar: the glass bar with title, back link and waiting count
   - tab bar: the floating bar of four chosen areas and All
   - all-areas sheet: the lower sheet showing every area
   - side bar: the list of areas or settings destinations
   - list column: the second settings column, with an add button
   - page head: path, title and sentence above a page
   - settings group: a block of setting lines
   - danger section: the section for Reset and Remove
   - notification card: the card that appears at the top right
   - notification list: the hub with three sections of notifications
   - quiet states: the marks for waiting, empty and out of reach
   - call header: assistant name, state line and person chip
   - call controls: Mute, Chat, End and the captions button
   - call fold: the folded call header inside a chat
   - conversation: the chat thread with its bubbles
   - chat bar: the message field with its send button
   - stage column: the glass column beside the figure
   - idle shelf: the tablet's shelf of glance bars
   - set-up pane: one step of the first-run set-up
   - accent picker: choosing or making the accent colours
   - colour wheel: one ring with two handles for two colours
   - device preview: small drawings of the four devices in an accent
   - request timeline: the steps of a request drawn as bars
   - audit log: who changed what, with Undo
   - image gallery: a grid of pictures with an add tile
   - character card: a card showing the whole figure
   - launcher head: the search line with the row of area chips
   - launcher results: the grouped list of actions
   - launcher foot: the bottom bar with the person and key hints
   - action panel: more actions, each with its key
   - clipboard item: the clipboard preview, row and item sheet
   - person picker: people as photos in their rings
   - timeline: the day's stream with the Now mark
   Suggested answer: Yes, this list, built in five batches. First the
   card, sheet and leave sheet, then the top bar, tab bar and quiet
   states, then the save bar, settings group and page head. After that
   the notifications and talking parts, then settings and admin, then
   the desktop launcher. The A2UI catalog cards come last, as a group
   built on the card and the sheet: timer and alarm, checklist, note,
   email, approval prompt, device picker, feedback preview and media
   player. The others in the A2UI catalog are components above. The
   launcher window, the three-column settings layout, the stage, the
   call screen, the Overview and the tablet idle screen are whole
   screens of the next level, not composed components. (from
   6. Visual design) [components]
2. In what order are the composed components reviewed?
   Suggested answer: Narrow to wide. First the card, the sheet, the
   leave sheet, the save bar, the top bar and the tab bar. Then the rest
   in batches, each batch shown to the owner before the next starts.
   (from 6. Visual design) [components]
3. Is the bar that shows the count of unsaved changes, with Discard and
   Save, glass or solid? Does it float inset on wide pages, or sit flush
   at the foot of the page?
   Suggested answer: Solid, with rounded corners, floating inset at
   every width, and above the tab bar on a narrow screen. (from
   6. Visual design) [components]
4. What dims the screen behind a sheet?
   Suggested answer: The page colour mixed in at 55 percent with no
   blur, as the tablet and admin panel mockups do. (from
   6. Visual design) [components]
5. Does every card sheet and form sheet have a close button (an X)?
   Suggested answer: Yes. The leave sheet has Stay instead. (from
   6. Visual design) [components]
6. Where does a sheet open during a call? The phone design says the
   lower part with the figure above, the components design says the
   middle, and the voice page mockup draws it low and not dimmed.
   Suggested answer: Low, with everything dimmed except the figure.
   (from 6. Visual design) [components]
7. Is the large form of a card, shown for 10 seconds, the sheet that a
   touch opens, or is it drawn inside the column?
   Suggested answer: The content of the sheet, drawn in place in the
   column. It is not modal, so nothing is dimmed. (from
   6. Visual design) [components]
8. On the leave sheet, are the buttons in a row or stacked, and which
   title does it have?
   Suggested answer: Stacked, titled “Save your changes?”, and naming
   the changes. (from 6. Visual design) [components]
9. How does a dangerous action ask: with a small “Sure?” mark on the
   spot, as the admin panel mockup draws it, or with a small confirm
   sheet?
   Suggested answer: A confirm sheet with a danger button. (from
   6. Visual design) [components]
10. What layout does the notification card have on every screen?
   Suggested answer: The desktop mockup's layout everywhere: icon, title
   and time on top, one line of text below. (from 6. Visual design)
   [components]
11. Does the floating notification card have buttons on wide screens?
   Suggested answer: No. It has no buttons, and a question is answered
   in the notification centre. (from 6. Visual design) [components]
12. How many notification cards stack at the top right, and what happens
   to the rest?
   Suggested answer: Three at most. The rest go only to the
   Notifications list. (from 6. Visual design) [components]
13. How is a snoozed notification marked: with a chip at the end of the
   row, or with a line of text under it?
   Suggested answer: A line of text under it, with an alarm icon. (from
   6. Visual design) [components]
14. Is the Settled section of Notifications folded at every width, or
   only on a narrow screen?
   Suggested answer: At every width. (from 6. Visual design)
   [components]
15. Is there a top bar on medium and wide screens, and where do the wait
   line, the banner and the count of waiting changes go there?
   Suggested answer: Yes, at the top of the page column. (from
   6. Visual design) [components]
16. Is the title of the top bar centred, with a back link that names the
   level above, as on the phone, or left aligned with “Back”, as in the
   admin panel?
   Suggested answer: The phone form: centred title, back link naming the
   level above. (from 6. Visual design) [components]
17. Should the desktop launcher use the round chat bar with a send
   button?
   Suggested answer: Yes, in its compact form. (from 6. Visual design)
   [visual desktop]
18. Does the stage of the household tablet have the captions button?
   Suggested answer: Yes, since the household has the same controls.
   (from 6. Visual design) [visual tablet]
19. Is Stop the main (primary) button on the timer card in the stage
   column?
   Suggested answer: Yes. (from 6. Visual design) [components]
20. Which buttons does a timer have in each state?
   Suggested answer: Running: Pause, Add 1 minute and Cancel. Ringing:
   Stop as the main button. (from 6. Visual design) [components]
21. Does the stage column have a heading?
   Suggested answer: No. “Say something” is shown as a quiet empty line.
   (from 6. Visual design) [components]
22. Is a table for logs needed at all? Requests and the audit log are
   drawn as rows, and the Summoning and Admin access logs are not drawn.
   Suggested answer: No table for now. (from 6. Visual design) [visual
   admin panel]
23. Does the colour wheel show hex values?
   Suggested answer: No. It shows swatches with names and no hex values,
   in line with “no field to type”. (from 6. Visual design) [components]
24. Are there names under the swatches of the accent picker?
   Suggested answer: Yes. (from 6. Visual design) [components]
25. In the accent picker, is “Follow the household” a radio choice or a
   chip?
   Suggested answer: A radio choice. (from 6. Visual design)
   [components]
26. In the set-up, is a step glass or plain, and does Continue sit
   inside the pane or under it?
   Suggested answer: A glass pane with Continue inside it, and a compact
   form in the admin panel. (from 6. Visual design) [components]
27. Which mark shows that a change is waiting to be sent: a cloud with a
   line through it or a clock, and is it a chip or a line of text?
   Suggested answer: A cloud with a line through it, as a line of text,
   on rows. On a setting page, a warning chip. (from 6. Visual design)
   [components]
28. Are the account switch, the “Not Alex?” menu and the person and
   device pickers of A2UI one component, the person picker?
   Suggested answer: Yes, in two forms: a row of photos, and a menu.
   (from 6. Visual design) [components]
29. The checklist sheet has two “Add an item” actions. Should one be
   dropped?
   Suggested answer: Keep the row, make “Clear ticked” quiet, and drop
   the button. (from 6. Visual design) [components]


## 1. Now

None at the moment.

## 2. Next

None at the moment.

## 3. Later

### Data and settings

30. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]

### Identity and guests

31. What a restricted role for children may do, once it is added.
   [identity]

### Voice and the character

32. Long-term memory after the first release: what is kept, when it is
   forgotten, and how conversations are compacted. [assistants]

### Clients

33. The App Store's terms conflict with the GPL. How is the project's own
   iOS build published? To be worked out before iOS is built. [mobile]

### Described screens, tokens and the repository

34. Where the translations live, when a second language is added. English
   is the only language at first, so this is not worked out now: one
   folder at the root with a text direction for each language, or in each
   crate and app that uses them. [repository]
35. The build order of the parts. There is no roadmap yet; it is decided
   after the technical details are clear. [repository]
36. The layout of the repository as a monorepo of crates and applications,
   with the names of its folders. An agent proposes it when
   implementation starts, since the owner is not a Rust developer and
   wants guidance. [repository]
37. Which of the listed crates that could be published are published
   after the first release, and how publishing works then: the name, the
   account that owns it on crates.io, who keeps it up, and what it costs
   the project. [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct. None of those is waiting.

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

38. Which database the server uses, and how search stays fast over years
   of history. The owner leans towards PostgreSQL, for being open source
   and for its extensions such as time series, unless there is a strong
   case for SQLite. Also whether following several logs is simple enough,
   checked together with the choice. [server], [data], [clipboard]
39. How the server program replaces itself and restarts safely, and how it
   is rolled back when a new version fails to start. [server]
40. How a vendor's command-line tool is installed and signed in to from
   the admin panel, including inside a container. [ai providers]
41. How the vault encrypts its secrets, so that control of the running
   server does not expose them, and where that key is kept. Kept small;
   if it slows the work, the first release relies on disk encryption.
   [vault]
42. Whether audio on the device's connection is fast enough, and whether
   JSON is fast enough for syncing large histories. To be measured when
   the first devices exist. [protocol]

### Identity and guests

43. Whether finding the server by mDNS works reliably from the Android and
   iOS apps, and on home networks that separate Wi-Fi clients.
   [pairing]

### Notifications and approvals

44. How notifications reach a phone when the app is closed. To compare:
   what works on Android without Google's push service, what iOS allows,
   and simply accepting Google's and Apple's push services with a small
   relay if one is needed. Include what happens when the connection is
   lost. [mobile]
45. Signing in with Google or Microsoft for email, after the first
   release: who registers the application with each company, and what
   Google's review of applications that read mail involves. [email]
46. Whether a notification can open the email in the person's own email
   application, on a phone and on a desktop. [email]

### Voice and the character

47. Which wake word detector to use, and whether a detection is confirmed
   by transcribing the same audio. Wake words are typed in freely, so the
   detector must accept any word. Finding the wake word in the transcript
   is the fallback, though transcripts can get the word wrong. Also:
   whether training a device per person, from several places in the room,
   improves detection. [wake word]
48. Which small local speech-to-text model and small local voice are the
   defaults, which better ones are suggested in set-up, and which of them
   have licences that allow selling hardware. [speech to text],
   [text to speech], [licensing]
49. Echo: how a device ignores its own voice while it speaks and still
   hears another voice, so that "stop" works. [voice]
50. How a desktop that listens always knows that it is being spoken to,
   and not a colleague or a call. [summoning]
51. How a reply tag is lined up with the moment in the speech where it
   stands. [reply tags]
52. Whether the nine expression tags are enough to animate the simple
   figure, or whether the character needs more, such as a look in a
   direction, a gesture or a walk. Behaviours such as a drum roll or a
   light bulb may instead follow from what happens, and not from a tag.
   Done with the thread on the character. [reply tags]

### Clients

53. How notifications, clipboard access, global hotkeys and window control
   work across Linux desktops on X11 and Wayland. The limits on Wayland
   are a known risk. It includes two things that Wayland keeps from an
   ordinary window: placing the stack of notification cards at the top
   right, and knowing which screen holds the pointer. [desktop]
54. How our own Wayland code reaches the window that Slint makes, to ask
   for the blur behind it, and whether it can be made to work in the
   renderers that have the blur. [desktop]
55. Whether the desktop of the owner's machine, from before COSMIC,
   supports the blur protocol at all. [desktop]
56. Whether an iPad can read the light in the room, as the dark setting
   needs. Without it, an iPad uses the hours. [household tablet]
57. Whether the shared Rust core can be compiled for the browser, so that
   a later voice page reuses the core and the components, as the admin
   panel already does with Rust and Leptos. Nothing has been checked. The
   alternative is a small page that only relays audio. [voice page]
58. How copied HTML is drawn with its formatting, safely, on each
   platform: a sandboxed frame in a browser, and whatever the Rust
   desktop client and the phone apps can use. [clipboard]
59. How the admin panel and the voice page get HTTPS that a browser
   trusts, for a non-technical person. To compare: certificates through
   Tailscale, a proxy domain per installation that the project provides,
   the person's own certificates, accepting the browser's warning at
   first, the server's own certificate authority, and any other way
   found. The proxy domain depends on the project's web address, which is
   not chosen. An AI assistant could also walk a person through the
   set-up. [networking]

### Described screens, tokens and the repository

60. How each AI provider produces A2UI screens, including through a
   command-line tool. [ai providers], [a2ui]
61. Whether any Rust implementation of A2UI exists, and whether the A2UI
   project would accept or list one. [a2ui]
62. Whether A2UI suits screens our own code defines locally, and what it
   costs in latency. [a2ui]
63. Whether Inter, JetBrains Mono and the Phosphor icon set come in a form
   that each of the four toolkits can bundle without conversion that
   their licences forbid. [design tokens]
64. Which licence our own icons, logo and sounds carry, and how the logo,
   as a mark of the product, sits with the GPLv3. [licensing]
65. Which of the services the system suggests have a referral programme,
   and on what terms. [licensing]
66. Can the development virtual machine run an Android emulator with sound
   and virtual machines inside it? Both need virtualisation inside a
   virtual machine. The Rust toolchain is not installed on it yet either.
   [repository]
67. Creating a crate against reusing one: per need, which existing crates
   are used, where a contribution to one is needed, and where our own
   crate is the only way. For each candidate, whether it is abandoned:
   recent commits, and issues or pull requests left open for a long
   time without a reply from a maintainer. [repository]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name

68. Which web address does the project use? heem.com, heem.app, heem.nl
   and heem.dev are taken. A prefix is likely, such as getheem.com. [visual identity], [repository]

### The glass

69. Can the launcher find out how bright the windows behind it are? This
   is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound


### Tokens and components

70. In the side bar of a personal device, the four areas a person pins
   are marked with a pencil, but no mockup draws it. How does editing
   them work there? [components]
71. Email, note, device picker, feedback preview and media player cards
   of A2UI have no design. They need previews approved before anyone
   builds them. What do they look like? [components], [a2ui]
72. In the image gallery, how is a picture removed or put in another
   order, how does the progress of an upload show, and what does an
   empty gallery show? [components]
73. In the accent picker, which words does the link for choosing your
   own colours use: “Make your own” or “Pick the two colours yourself”?
   [components]
74. Should the tablet's welcome step have the languages and the language
   chip? The admin panel design says the language is chosen on the
   welcome step, but the tablet mockup has none. [components], [visual
   tablet]
75. How does the advanced mode of the chat history mark that an
   assistant composed a screen? It is not drawn. [components]
76. How are these shown in Notifications: a refused change, with the
   person's own value against the value that stands, and the marks for
   “needs an answer” and “expired” on the card? None is drawn.
   [components]

### Assistant visuals

77. Where the character is shown small, such as in a list row or in
   the header of the folded call, is that the character far away, or a
   picture of it apart from the room? [assistant visuals]
78. How does the character show that the microphone is muted? The owner
   does not want it to change colour. Ideas: a pose, such as looking
   around, or the figure going darker as if the lights went off.
   [assistant visuals]
79. With reduced motion, how does the character get from one place to
   another without walking? [assistant visuals]
80. How much power does a three-dimensional figure use on an old tablet
   that is on all day? No figures were found. [assistant visuals]
81. In which style are the full figures drawn, when they are redesigned
   later? Five styles are on the figure style board. [assistant visuals]
82. Does a figure have a mouth that moves when it talks, and arms? Both
   are ideas for the thread on the figures. [assistant visuals]
83. Is the figure of the first release a rendered three-dimensional one,
   or the flat one for now? [assistant visuals]
84. Who draws the figures, and how many are there in the first release?
   [assistant visuals]
85. How does a person give their own assistant a look: by choosing from
   a set of figures, by adjusting parts such as colour and clothing, or
   by supplying their own drawing? [assistant visuals]
86. How playful is the default household assistant: cute, friendly, or
   calm? [assistant visuals]
87. May a person bring their own figure, such as a character they like
   from elsewhere? The project cannot ship characters that belong to
   others. [assistant visuals]
88. From the research: which of the three routes above do the first
   figures take? [assistant visuals]

### The clients

89. How does the character look while home cannot be reached? This is
   for the thread on the character. [visual phone]
90. How does a person reach the settings of the voice page, which has no
   menu? [visual voice page]
91. What fills the last place of the idle tablet's shelf? The glance bar
   board shows three ways. [visual tablet]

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
[voice page]: design/technical/clients/web-voice.md
[feedback]: design/technical/server/feedback.md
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
[licensing]: design/technical/licensing-and-hardware.md
[repository]: design/technical/repository.md
[technical]: design/technical/README.md
[settings]: design/technical/server/settings.md
[wallpapers]: design/technical/server/wallpapers.md
[approvals]: design/technical/server/approvals.md
[glance bars]: design/technical/server/glance-bars.md
[character]: design/technical/voice/character.md
[household tablet]: design/technical/clients/household-tablet.md
[design tokens]: design/technical/design-tokens.md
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
