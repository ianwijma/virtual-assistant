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
answer waits for the owner's approval.

1. Reading: "approve all as drawn" means that where a written size and the
   approved drawing differ, the drawing stands; applied to the page head's
   compact sizes. (from 6. Visual design) [components]
2. Reading: "The AI model controls the character" is read as: the model
   controls what the character does within a reply, through tags. The
   states that follow from the system, such as listening and thinking,
   and its automatic life, such as blinking, are driven by the system.
   [character control]
3. Reading: "Not every character has the same tags" is read as: a figure
   may have tags of its own beyond the nine of the first list, and may
   leave some of the nine out. [character control], [reply tags]

The items below are answers an agent gave, at the owner's request of 29
November 2026, to the open questions the character work raised; item 20
is a reading. Unlike other suggested answers, the owner asked for them
to be written into the design files at once. Each is marked there "(To
confirm.)" and stands until the owner corrects it. The reason follows
each answer.

4. Suggested answer: the model chooses what the character means to do
   and the system chooses where: a figure can declare movement tags, such
   as pacing, coming closer or looking at what it shows, and the system
   turns each into a place that fits the screen. The model does not know
   the layout, but the owner wants it to control as much of the
   character as it can. A first answer, with no movement tags at all, was
   replaced in review. [character control]
5. Suggested answer: the project's own figures are published under CC
   BY-SA 4.0, with the Blender files in the repository. It is the usual
   licence for art, and Creative Commons lists it as compatible one way
   with GPLv3. [character control]
6. Suggested answer: a tag such as laugh does not make the voice laugh
   in the first release; it may later, where the voice can. The default
   local voices cannot, and only Cartesia's streaming connection takes
   such a tag. [character control]
7. Suggested answer: in the first release a tag's time in its clause is
   estimated from its place in the text, for every voice; timings from
   the voice come later. It works with every voice and needs nothing from
   it. It replaces the earlier text that a tag takes effect when the
   clause after it starts to play, and answers the research question of
   how a tag is lined up with the moment in the speech. [reply tags],
   [character control], [character]
8. Suggested answer: no local voice gives timings through sherpa-onnx
   today. Piper's own engine gives phoneme timings as an experiment and
   Kokoro's Python pipeline gives word times; the first release needs
   neither, and Piper's alignments are tried first later. Tags are
   estimated and the mouth follows loudness. [character control],
   [text to speech]
9. Suggested answer: the voice page draws the character with the shared
   renderer, compiled to WebAssembly on WebGPU or WebGL2, and three-vrm is
   the fallback. One renderer keeps the character the same everywhere,
   and the admin panel is Rust in WebAssembly already. Speed is measured
   when the page is built. [character control], [voice page]
10. Suggested answer: a small view of the character is a portrait of the
   figure apart from the room, not the figure far away in the room: a
   still picture in a list, and drawn live where it stands in for the
   figure. A figure far away in the room could not fill a small frame.
   Decision 747 allows it to be framed on the face. [assistant visuals]
11. Suggested answer: with reduced motion the character fades out and in
   at its new place, at most 100 ms each, and its face still moves. This
   is the short fade that reduced motion already allows.
   [assistant visuals]
12. Suggested answer: the project's own characters share one look, as
   one family: the plain look as built, with the family's face and
   proportions. An imported character keeps its own. The three figures
   are built together, so they already share it. [assistant visuals]
13. Suggested answer: the mouth moves when the character talks, by the
   loudness of the voice at first. A character that talks with a still
   mouth looks wrong, and loudness works with every voice.
   [assistant visuals]
14. Suggested answer: the first release draws the figures in one look, as
   built; a switch between looks, such as a filter that makes it flat,
   comes after the first release. No art style is chosen, so the first
   release shows the plain look, and a switch is an option of the
   renderer that can come later. [assistant visuals]
15. Suggested answer: the figure is built in the project, in Blender: an
   agent builds it through Blender's Python interface and the owner
   checks it; no artist is paid for the first release. This is the
   quickest way to one simple figure. [assistant visuals]
16. Suggested answer: importing a character comes after the first
   release. Decision 704 allows it, and it is not needed for a first
   working product. [assistant visuals]
17. Suggested answer: VRM 1.0 and VRM 0.x can be imported, 0.x converted
   on import; plain glTF cannot. Many models are in 0.x, and plain glTF
   has no bone names or expressions. [assistant visuals]
18. Suggested answer: the figure is a VRM 1.0 model, made in Blender and
   drawn by our own renderer. VRM gives the bones, expressions, gaze and
   mouth shapes the tags need, and Blender exports it with a free add-on.
   Parts a person does not have, such as ears or a tail, are extra bones
   with ordinary animations in the same file; VRM's own animation files
   do not carry them, which was checked on the exported bee. It replaces
   "not chosen" for the technique in the character's technical design.
   [assistant visuals], [character]
19. Suggested answer: while home cannot be reached the character looks
   as usual, does not listen, and shows a small "home not reachable"
   reaction when opened. This keeps the app as quiet as possible, and the
   figure is kept on the device. [visual phone]
20. Reading: the scripts in `figures/` only make the models, and
   rendering and posing are done in Rust or, where Rust cannot draw
   inside a platform's app, by another front end. This is read as: if
   another engine draws, the pose still comes from the Rust core, which
   hands it the bones and the face's weights each frame. The character
   then behaves the same on every client, whatever draws it.
   [figure standards]

The items below are readings of the owner's answer of 30 November 2026
that the three figures are finished as built. Each is written into its
design file, marked there "(To confirm.)", and stands until the owner
corrects it.

21. Reading: the bee's "own colours" kind keeps the fixed colours it is
   built with, now that a character has no colours to set (decisions 728
   and 746). [assistant visuals]
22. Reading: springs own the feelers, gills and tails: clips and drivers
   move only the first bone of each such chain, as built. A spring that
   no clip fights swings freely. [figure standards]
23. Reading: the budget is one skinned mesh, and one more for
   see-through parts such as wings, as built. [figure rendering]
24. Reading: as built, all three figures walk on their legs; hovering,
   for the bee, and flying, for the butterfly, are tags of their own.
   Whether they fly from place to place is left for later.
   [figure animation]
25. Reading: reduced motion stays as the framework proposes: gestures,
   wing beats and swinging parts move slower and smaller, walking is a
   fade, and there is no idle wandering. [figure framework]
26. Reading: no artist is asked for before the first release; the
   figures can be improved later, by an artist or not.
   [assistant visuals]

The items below come from the owner's answers of 30 November 2026 on
where the figure work and the visual components disagreed.

27. Reading: "face view allowed" (decision 747) does not change the
   approved components yet. The folded call's header and the list rows
   that draw the whole figure small stay as drawn until the components
   thread takes this up; whether they change to the face view is a
   question for that thread (item 81). [assistant visuals], [components]
28. Reading: "we are not allowed to show a second one" (decision 748) is
   read as: a card always shows an icon and never draws the character,
   also where the character is not visible; the small view framed on the
   face is drawn by the client, outside any card. The A2UI catalog has
   no Character component. A list row on a screen with no character on
   it keeps its still portrait. The approved cards drawn with the
   character are redrawn with an icon in the components thread (item
   81). [a2ui], [character], [components], [figure framework]
29. Suggested answer: when a card appears where the character stands,
   the character stands still, and the card is placed so that it never
   covers the character's head, as decisions 357 and 358 say. The
   character walks only when something other than a card, such as a
   sheet or a change of layout, leaves it out of view. The figure
   framework's proposal that it walks to a free place when a card covers
   it is changed to match. Decisions 357 and 358 are the owner's; the
   proposal is not. (from 2. Next) [character], [character control],
   [figure animation]

## 1. Now

None at the moment.

## 2. Next

30. Which base components does the catalog hold at the first release, and
   may an assistant lay them out freely or only in set arrangements?
   [a2ui]
31. How is what a person enters in a composed card checked and sent back to
   the assistant? [a2ui]
32. Which tablet is the reference "old tablet" for the figure's budget
   and frame rates? The proposal assumes an Android tablet of about 2016
   with an OpenGL ES 3.0 graphics chip. If the owner has one, it is the
   one to measure on. [figure framework]

## 3. Later

### Data and settings

33. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]

### Identity and guests

34. What a restricted role for children may do, once it is added.
   [identity]

### Voice and the character

35. Long-term memory after the first release: what is kept, when it is
   forgotten, and how conversations are compacted. [assistants]

### Clients

36. The App Store's terms conflict with the GPL. How is the project's own
   iOS build published? To be worked out before iOS is built. [mobile]

### Described screens, tokens and the repository

37. Where the translations live, when a second language is added. English
   is the only language at first, so this is not worked out now: one
   folder at the root with a text direction for each language, or in each
   crate and app that uses them. [repository]
38. The build order of the parts. There is no roadmap yet; it is decided
   after the technical details are clear. [repository]
39. The layout of the repository as a monorepo of crates and applications,
   with the names of its folders. An agent proposes it when
   implementation starts, since the owner is not a Rust developer and
   wants guidance. [repository]
40. Which of the listed crates that could be published are published
   after the first release, and how publishing works then: the name, the
   account that owns it on crates.io, who keeps it up, and what it costs
   the project. [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct.

41. Agree to the proposal for character control: the figure's manifest,
   importing a figure, what the model is told, the timing of tags, the
   mouth, how the model's tags and the system's behaviour are layered,
   the format and the renderer. Items 7, 8, 9, 11, 13, 14, 16, 17 and 18
   under "To confirm" settle parts of it. [character control]
42. Agree to the proposal for the figure framework: the two crates of the
   core, what each client gives and gets, the fallbacks, accessibility,
   the tests and the order of the build; the figure's bones, the naming
   of extra bones, drivers for the parts before authored part tracks,
   the face by shapes, options by texture, the package and
   the check tool; the layers, the finer channels, the computed movement
   and the behaviour layer, with eight clips a figure; the renderer
   within WebGL2's limits, a picture the size of the figure, see-through
   wings, the frame rates and the new budget. It refines the proposal for
   character control above, and changes item 18 under "To confirm":
   the parts are moved by drivers first, not by animations in the file.
   [figure framework], [figure data], [figure animation],
   [figure rendering]
43. Agree to the proposal for the figure's standards: poses and clips as
   VRM Animation for the humanoid and the face, with the parts as glTF
   animations inside the `.vrm`; the face of each state in its clip;
   what moves from the manifest to the standards, and the axes stated in
   the file's terms; our own renderer on wgpu, with Filament instead of
   Bevy as the fallback, fed the pose by the Rust core. It changes the
   fallback in the proposal for character control.
   [figure standards], [character control]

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

44. Which database the server uses, and how search stays fast over years
   of history. The owner leans towards PostgreSQL, for being open source
   and for its extensions such as time series, unless there is a strong
   case for SQLite. Also whether following several logs is simple enough,
   checked together with the choice. [server], [data], [clipboard]
45. How the server program replaces itself and restarts safely, and how it
   is rolled back when a new version fails to start. [server]
46. How a vendor's command-line tool is installed and signed in to from
   the admin panel, including inside a container. [ai providers]
47. How the vault encrypts its secrets, so that control of the running
   server does not expose them, and where that key is kept. Kept small;
   if it slows the work, the first release relies on disk encryption.
   [vault]
48. Whether audio on the device's connection is fast enough, and whether
   JSON is fast enough for syncing large histories. To be measured when
   the first devices exist. [protocol]

### Identity and guests

49. Whether finding the server by mDNS works reliably from the Android and
   iOS apps, and on home networks that separate Wi-Fi clients.
   [pairing]

### Notifications and approvals

50. How notifications reach a phone when the app is closed. To compare:
   what works on Android without Google's push service, what iOS allows,
   and simply accepting Google's and Apple's push services with a small
   relay if one is needed. Include what happens when the connection is
   lost. [mobile]
51. Signing in with Google or Microsoft for email, after the first
   release: who registers the application with each company, and what
   Google's review of applications that read mail involves. [email]
52. Whether a notification can open the email in the person's own email
   application, on a phone and on a desktop. [email]

### Voice and the character

53. Which wake word detector to use, and whether a detection is confirmed
   by transcribing the same audio. Wake words are typed in freely, so the
   detector must accept any word. Finding the wake word in the transcript
   is the fallback, though transcripts can get the word wrong. Also:
   whether training a device per person, from several places in the room,
   improves detection. [wake word]
54. Which small local speech-to-text model and small local voice are the
   defaults, which better ones are suggested in set-up, and which of them
   have licences that allow selling hardware. [speech to text],
   [text to speech], [licensing]
55. Echo: how a device ignores its own voice while it speaks and still
   hears another voice, so that "stop" works. [voice]
56. How a desktop that listens always knows that it is being spoken to,
   and not a colleague or a call. [summoning]
57. Does our own wgpu renderer draw a skinned, morphing figure inside
   the Compose app on the reference old tablet through OpenGL ES 3.0,
   survive the app going to the background and back, and stay under
   8 ms a frame? And does Slint show it with a correct transparent edge
   on Linux? Two small experiments answer it; if OpenGL ES fails, the
   same is tried with Filament. [figure standards]
58. Can glass blur the character's figure on each client, and at what
   cost? On Android that needs a `TextureView` rather than a
   `SurfaceView`; on Linux, Slint blurring a texture from wgpu; in a
   browser, glass over a canvas. [figure rendering]

### Clients

59. How notifications, clipboard access, global hotkeys and window control
   work across Linux desktops on X11 and Wayland. The limits on Wayland
   are a known risk. It includes two things that Wayland keeps from an
   ordinary window: placing the stack of notification cards at the top
   right, and knowing which screen holds the pointer. [desktop]
60. How our own Wayland code reaches the window that Slint makes, to ask
   for the blur behind it, and whether it can be made to work in the
   renderers that have the blur. [desktop]
61. Whether the desktop of the owner's machine, from before COSMIC,
   supports the blur protocol at all. [desktop]
62. Whether an iPad can read the light in the room, as the dark setting
   needs. Without it, an iPad uses the hours. [household tablet]
63. Whether the shared Rust core can be compiled for the browser, so that
   a later voice page reuses the core and the components, as the admin
   panel already does with Rust and Leptos. Nothing has been checked. The
   alternative is a small page that only relays audio. [voice page]
64. How copied HTML is drawn with its formatting, safely, on each
   platform: a sandboxed frame in a browser, and whatever the Rust
   desktop client and the phone apps can use. Until it is answered the
   preview shows the markup as plain text with one line that says so,
   and nothing in it can act. Drawn on [the clipboard item
   page](design/visual/components/composed/clipboard-item.html).
   [clipboard]
65. How the admin panel and the voice page get HTTPS that a browser
   trusts, for a non-technical person. To compare: certificates through
   Tailscale, a proxy domain per installation that the project provides,
   the person's own certificates, accepting the browser's warning at
   first, the server's own certificate authority, and any other way
   found. The proxy domain depends on the project's web address, which is
   not chosen. An AI assistant could also walk a person through the
   set-up. [networking]

### Described screens, tokens and the repository

66. How each AI provider produces A2UI screens, including through a
   command-line tool. [ai providers], [a2ui]
67. Whether any Rust implementation of A2UI exists, and whether the A2UI
   project would accept or list one. [a2ui]
68. Whether A2UI suits screens our own code defines locally, and what it
   costs in latency. [a2ui]
69. Whether Inter, JetBrains Mono and the Phosphor icon set come in a form
   that each of the four toolkits can bundle without conversion that
   their licences forbid. [design tokens]
70. Which licence our own icons, logo and sounds carry, and how the logo,
   as a mark of the product, sits with the GPLv3. [licensing]
71. Which of the services the system suggests have a referral programme,
   and on what terms. [licensing]
72. Can the development virtual machine run an Android emulator with sound
   and virtual machines inside it? Both need virtualisation inside a
   virtual machine. The Rust toolchain is not installed on it yet either.
   [repository]
73. Creating a crate against reusing one: per need, which existing crates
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

74. Which web address does the project use? heem.com, heem.app, heem.nl
   and heem.dev are taken. A prefix is likely, such as getheem.com. [visual identity], [repository]

### The glass

75. Can the launcher find out how bright the windows behind it are? This
   is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons

76. Which icons are added to the set? Builders missed: a phone (a call),
   code, an eye and a crossed eye (show and hide), a wrench (tools), and
   an arrow pointing left (back). [shape]


### Motion and sound


### Tokens and components

77. Email, note, feedback preview and media player cards
   of A2UI have no design. They need previews approved before anyone
   builds them. What do they look like? [components], [a2ui]
78. Should the tablet's welcome step have the languages and the language
   chip? The admin panel design says the language is chosen on the
   welcome step, but the tablet mockup has none. Drawn on [the set-up
   pane page](design/visual/components/composed/setup-pane.html).
   [components], [visual tablet]
79. Should a bar over text be more solid where glass cannot be blurred?
   Drawn: the usual flat glass, through which the settings under the bar
   show faintly. [components]
80. What does a touch on the person's chip during a call offer? The tablet
   design says a wrong match is only reported. Two ways are drawn: a
   list of the other people and Guest to choose from, or one item “Carry
   on as a guest”. [components]
81. How are the approved components that draw the character brought in
   line with decisions 747 and 748? A card shows an icon, never the
   character, so the card page and the rows of the launcher results
   that draw the assistant's figure are redrawn. The folded call's header and the list rows
   draw the whole figure small: do they change to the face view that
   decision 747 allows? And does "one character on a screen" hold in the
   admin panel, whose page of an assistant shows the list of assistants
   with their figures small beside the character card? This is work for
   the components thread. [components], [assistant visuals]

### Assistant visuals

82. How does the character show that the microphone is muted? The owner
   does not want it to change colour. Ideas: a pose, such as looking
   around, or the figure going darker as if the lights went off.
   [assistant visuals]
83. How much power does a three-dimensional figure use on an old tablet
   that is on all day? No figures were found. It can only be measured on
   a real tablet, once the figure is built. [assistant visuals]
84. Which of the three figures is the default household assistant: the
   bee, the axolotl or the butterfly? [assistant visuals]
85. An assistant has no colour of its own. Where the interface used that
   colour, what does it use: a colour taken from the figure's chosen
   kind, colour or pattern, or the interface's own accent? The places
   that used it, among them approved components and mockups that still
   draw a character's colours, are listed in the design file. Redrawing
   them is work for the components thread. [assistant visuals]
86. What does a touch on the character's figure do: nothing, a small
   reaction, or does it start a conversation? [figure framework]

### The clients

87. How does a person reach the settings of the voice page, which has no
   menu? [visual voice page]
88. What fills the last place of the idle tablet's shelf? The glance bar
   board shows three ways. Drawn on [the idle shelf
   page](design/visual/components/composed/idle-shelf.html). [visual
   tablet]
89. What does the All chip open in the launcher? The launcher head page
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
[character control]: design/technical/voice/character-control.md
[figure framework]: design/technical/figure/README.md
[figure data]: design/technical/figure/figure-data.md
[figure animation]: design/technical/figure/animation.md
[figure rendering]: design/technical/figure/rendering.md
[figure standards]: design/technical/figure/standards.md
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
