# Open questions

Every open question, in one list, sorted from what matters most now to
what can wait. This is the document the owner answers from. Each question
also sits at the end of the design document it belongs to, which is linked
after the question. A question that sits in two design documents is listed
once here.

## How the list is sorted

| Part | What is in it | Who moves it forward |
|---|---|---|
| [To confirm](#to-confirm) | Readings of earlier answers | The owner, only if a reading is wrong |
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
6. **Nothing is asked in conversation.** The owner is not asked to clarify
   an answer. They find follow-ups in this list the next time they answer.
7. **The change is committed** as one change: the design, this list and
   the decisions log together.

Rules that go with the flow:

- A question is never decided by anyone but the owner.
- A reading under "To confirm" stands as written in the design until the
  owner corrects it. No reply means it is accepted.
- A question that needs investigation, not an opinion, stays in the list
  until the research is done and the owner has agreed to the outcome.
- Numbers are for answering by number. They change when the list changes,
  so answer against the current list.

Planning order: the technical details first, then modules. The roadmap
comes after that.

## To confirm

These are readings of earlier answers. Each stands as written in the design
unless corrected. Earlier readings are confirmed by the owner. None is
waiting.

## 1. Now

None at the moment.

## 2. Next

### Clients

The research behind these is in
[UI toolkits for each client](reference/ui-toolkits.md),
[GPUI, and A2UI on it](reference/gpui.md),
[a JavaScript front end](reference/javascript-front-end.md),
[Tauri 2 as the shell](reference/tauri.md) and
[the Rust core in a browser](reference/core-in-the-browser.md).

1. Which toolkit draws the desktop client: Slint, GPUI, or whichever
   does better when the first build task is made on both? GPUI through its
   community fork gpui-ce now has the blur inside a window and our own
   GPU-drawn content, and it blurs the real desktop and suits described
   screens. It is a fork kept up by about two people, before version 1.0.
   Slint is stable and under GPLv3, and needs our own code for the blur of
   the desktop, for placing the launcher and for global shortcuts.
   [desktop], [clients]
2. Does the toolkit that is not chosen replace iced as the fallback
   for the desktop? iced has no blur and no screen reader. [desktop]
3. Do the phone and tablet app stay on native screens over the Rust
   core? No Rust toolkit can draw the phone app within the design today.
   Slint is the nearest, and has no screen reader on a phone yet. Flutter
   is the proven other way, with its UI in Dart. [mobile], [clients]
4. Is the state of each screen kept in the Rust core, so that the
   native side of the phone app only draws? This is the architecture of
   Crux. It makes more of the app Rust, and one core then serves the phones
   and the browser. [mobile], [clients]
5. Is the admin panel a TypeScript front end that talks straight to
   the server, with no Rust in the browser? The owner leans to this if
   the other clients move to a TypeScript UI. The admin panel is served
   by the server and is only used while the server is reachable, so it
   does not need the core's local storage and sync. The other ways are
   Leptos, as decided now, and a TypeScript front end over the Rust
   core compiled to WebAssembly, which a browser client that works
   without the server would need. It needs the message types generated
   from Rust into TypeScript. [admin panel], [clients]
6. Is a nested described screen added to the first build task of the
   desktop client, beside the list of 100,000 items? Slint has no
   component that can contain itself, and the one A2UI renderer for
   Slint that exists cuts a screen off at seven levels. [desktop], [a2ui]
7. Is the UI layer one web UI in TypeScript over the Rust core, the
   same for the desktop, the phones, the admin panel and the voice page,
   in place of Slint or GPUI, native screens and Leptos? It is one UI in
   place of four, and the browser is the most mature place to draw a VRM
   figure. It costs more memory, and the look is drawn by a browser
   engine that differs per platform. See
   [a JavaScript front end](reference/javascript-front-end.md).
   [clients]
8. Is React Native ruled out as the one framework? It has no
   maintained way onto the Linux desktop, its macOS and web ports lag,
   and a 3D figure and glass over it are immature there. It would leave
   a second UI for Linux and the web. [clients]
9. If the UI is a web UI, what holds it on the Linux desktop:
   Electron with its own Chromium, Tauri on the system's WebKitGTK, or a
   launcher kept in Rust with only the other windows as web? WebKitGTK
   blurs on the processor, is blank on recent NVIDIA cards and can draw
   WebGL slowly. Electron avoids that, but has no layer-shell and no
   way to blur the desktop behind the launcher without patching
   Chromium, and we carry its security updates on hardware that is
   sold. The alpha Tauri runtime with its own Chromium runs through
   XWayland only, which makes the window itself worse. [desktop], [clients]
10. Which is the lowest version of Android the app supports, now that
   a household tablet is at most about four years old? Android 12 came
   out in 2021. With it as the lowest, the blur works on every tablet,
   the flat tint for Android 11 and earlier is no longer needed, and
   the system web view is still updated. It also decides whether the
   voice page still has to serve a tablet too old for the app. [mobile],
   [household tablet], [glass]
11. Is the first build task also made as a web UI before the choice:
   the launcher in a shell on Linux, and the talking screen with the
   figure and the glass on a tablet? No measurement of a list, a blur
   or a figure on a tablet was found for any JavaScript route. [desktop], [mobile]
12. In which framework is the one component library written, if the
   UI is a web UI: React, Solid, Svelte, or web components with Lit? One
   library then serves every product, and every product must use the
   same framework. Official A2UI renderers exist for React, Lit and
   Angular. React has the most ready-made parts; Solid and Svelte redraw
   a row faster; web components work inside any framework. [clients]
13. Is the core written from the first commit so that it can also run
   in a browser? That means it does no input or output itself: storage,
   network, clock and sound are interfaces that each platform fills in,
   there is one message interface for every UI, and CI builds the core
   for the browser. It costs some care now and keeps a browser client
   on the same core possible after the first release. See
   [the Rust core in a browser](reference/core-in-the-browser.md). [clients], [repository]
14. Is the voice service on Android designed as its own piece in
   Kotlin over the Rust core, apart from the shell that draws the
   screens? Listening with the screen off, kiosk mode, push without
   Google, sound routing and the light sensor are Kotlin of our own in
   Tauri and in Capacitor alike, and the core needs an entry point that
   works without the screens. See
   [Tauri 2 as the shell](reference/tauri.md). [mobile], [household tablet]
15. If Tauri is the shell on Linux, is it accepted that the glass and
   the figure have weaker forms there, switched by a setting? The blur
   runs on the processor, a transparent window with blur is unreliable
   on NVIDIA cards and becomes the flat tint, and the figure can be
   drawn slowly without the app knowing. The owner's own machine has an
   older WebKitGTK that looks frozen. See
   [Tauri 2 as the shell](reference/tauri.md). [desktop], [glass]

### Described screens, tokens and the repository

16. Which version of A2UI do we build against? Version 1.0 is the stable
   one. The official Android renderer is an alpha that draws version
   0.9.1 only, with 1.0 "coming soon". The official iOS renderer draws
   1.0. [a2ui]

## 3. Later

### Data and settings

17. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]

### Identity and guests

18. What a restricted role for children may do, once it is added.
   [identity]

### Voice and the character

19. Long-term memory after the first release: what is kept, when it is
   forgotten, and how conversations are compacted. [assistants]

### Clients

20. The App Store's terms conflict with the GPL. How is the project's own
   iOS build published? To be worked out before iOS is built. [mobile]

### Described screens, tokens and the repository

21. Where the translations live, when a second language is added. English
   is the only language at first, so this is not worked out now: one
   folder at the root with a text direction for each language, or in each
   crate and app that uses them. [repository]
22. The build order of the parts. There is no roadmap yet; it is decided
   after the technical details are clear. [repository]
23. The layout of the repository as a monorepo of crates and applications,
   with the names of its folders. An agent proposes it when
   implementation starts, since the owner is not a Rust developer and
   wants guidance. With a TypeScript UI it becomes two workspaces
   side by side: Cargo for `crates/` and the Rust apps, and pnpm for
   `packages/` (components, screens, the TypeScript side of the bridge,
   tokens as CSS) and the TypeScript apps. `crates/ui` then goes away,
   the desktop and phone apps can be one Tauri project, and the message
   types are generated from Rust into TypeScript. [repository]
24. Which of the listed crates that could be published are published
   after the first release, and how publishing works then: the name, the
   account that owns it on crates.io, who keeps it up, and what it costs
   the project. [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct. None of those is waiting.

## 5. To research

These need investigation. An agent does the work
and writes the outcome into the design; the owner then agrees or
corrects it. They are grouped by area.

This work is done in separate threads, after the planning pull request is
merged. It is not started from the planning thread.

The owner starts the research threads, each in a thread of its own, by
area. Each does its research, raises a pull request that updates the
design, and puts anything that needs the owner's answer into this list.

Research is kept as small as possible. It is done online, from
documentation and other projects. A small prototype is made only when a
question cannot be settled otherwise. The aim is a quick first working
product, not a complete study.

### Data and settings

25. Which database the server uses, and how search stays fast over years
   of history. The owner leans towards PostgreSQL, for being open source
   and for its extensions such as time series, unless there is a strong
   case for SQLite. Also whether following several logs is simple enough,
   checked together with the choice. [server], [data], [clipboard]
26. How the server program replaces itself and restarts safely, and how it
   is rolled back when a new version fails to start. [server]
27. How a vendor's command-line tool is installed and signed in to from
   the admin panel, including inside a container. [ai providers]
28. How the vault encrypts its secrets, so that control of the running
   server does not expose them, and where that key is kept. Kept small;
   if it slows the work, the first release relies on disk encryption.
   [vault]
29. Whether audio on the device's connection is fast enough, and whether
   JSON is fast enough for syncing large histories. To be measured when
   the first devices exist. [protocol]

### Identity and guests

30. Whether finding the server by mDNS works reliably from the Android and
   iOS apps, and on home networks that separate Wi-Fi clients.
   [pairing]

### Notifications and approvals

31. How notifications reach a phone when the app is closed. To compare:
   what works on Android without Google's push service, what iOS allows,
   and simply accepting Google's and Apple's push services with a small
   relay if one is needed. Include what happens when the connection is
   lost. [mobile]
32. Signing in with Google or Microsoft for email, after the first
   release: who registers the application with each company, and what
   Google's review of applications that read mail involves. [email]
33. Whether a notification can open the email in the person's own email
   application, on a phone and on a desktop. [email]

### Voice and the character

34. Which wake word detector to use, and whether a detection is confirmed
   by transcribing the same audio. Wake words are typed in freely, so the
   detector must accept any word. Finding the wake word in the transcript
   is the fallback, though transcripts can get the word wrong. Also:
   whether training a device per person, from several places in the room,
   improves detection. Found on 29 November 2026: the ready-made models
   of openWakeWord are under a non-commercial licence, so they cannot
   ship in hardware that is sold. [wake word]
35. Which small local speech-to-text model and small local voice are the
   defaults, which better ones are suggested in set-up, and which of them
   have licences that allow selling hardware. [speech to text],
   [text to speech], [licensing]
36. Echo: how a device ignores its own voice while it speaks and still
   hears another voice, so that "stop" works. [voice]
37. How a desktop that listens always knows that it is being spoken to,
   and not a colleague or a call. [summoning]
38. How a reply tag is lined up with the moment in the speech where it
   stands. [reply tags]
39. Whether the nine expression tags are enough to animate the simple
   figure, or whether the character needs more, such as a look in a
   direction, a gesture or a walk. Behaviours such as a drum roll or a
   light bulb may instead follow from what happens, and not from a tag.
   Done with the thread on the character. [reply tags]

### Clients

40. How notifications, clipboard access, global hotkeys and window control
   work across Linux desktops on X11 and Wayland. The limits on Wayland
   are a known risk. It includes two things that Wayland keeps from an
   ordinary window: placing the stack of notification cards at the top
   right, and knowing which screen holds the pointer. [desktop]
41. How our own Wayland code reaches the window that Slint makes, to ask
   for the blur behind it, and whether it can be made to work in the
   renderers that have the blur. [desktop]
42. Whether the desktop of the owner's machine, from before COSMIC,
   supports the blur protocol at all. [desktop]
43. Whether an iPad can read the light in the room, as the dark setting
   needs. Without it, an iPad uses the hours. [household tablet]
44. Whether the shared Rust core can be compiled for the browser, so that
   a later voice page reuses the core and the components, as the admin
   panel already does with Rust and Leptos. Researched on 29 November 2026: the tools exist and
   storage works through SQLite in the browser; it was not built. See
   [UI toolkits for each client](reference/ui-toolkits.md). The
   alternative is a small page that only relays audio. [voice page]
45. How copied HTML is drawn with its formatting, safely, on each
   platform: a sandboxed frame in a browser, and whatever the Rust
   desktop client and the phone apps can use. [clipboard]
46. How the admin panel and the voice page get HTTPS that a browser
   trusts, for a non-technical person. To compare: certificates through
   Tailscale, a proxy domain per installation that the project provides,
   the person's own certificates, accepting the browser's warning at
   first, the server's own certificate authority, and any other way
   found. The proxy domain depends on the project's web address, which is
   not chosen. An AI assistant could also walk a person through the
   set-up. [networking]
47. How glass is drawn over the character on Android. The blur
   library for Compose cannot blur one kind of GPU surface, and the other
   kind is not confirmed. [mobile]
48. Whether the official A2UI web components work inside a
   Leptos page. [admin panel], [a2ui]

### Described screens, tokens and the repository

49. How each AI provider produces A2UI screens, including through a
   command-line tool. [ai providers], [a2ui]
50. Whether we build our Rust renderer on an existing A2UI core library,
   and whether the A2UI project would list a renderer under GPLv3.
   Researched: community Rust libraries exist, none official, and the
   project lists renderers "typically" under Apache 2.0 or MIT. See
   [GPUI, and A2UI on it](reference/gpui.md). [a2ui]
51. Whether A2UI suits screens our own code defines locally, and what it
   costs in latency. [a2ui]
52. Whether Inter, JetBrains Mono and the Phosphor icon set come in a form
   that each of the four toolkits can bundle without conversion that
   their licences forbid. [design tokens]
53. Which licence our own icons, logo and sounds carry, and how the logo,
   as a mark of the product, sits with the GPLv3. [licensing]
54. Which of the services the system suggests have a referral programme,
   and on what terms. [licensing]
55. Can the development virtual machine run an Android emulator with sound
   and virtual machines inside it? Both need virtualisation inside a
   virtual machine. The Rust toolchain is not installed on it yet either.
   [repository]
56. Creating a crate against reusing one: per need, which existing crates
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

57. Which web address does the project use? heem.com, heem.app, heem.nl
   and heem.dev are taken. A prefix is likely, such as getheem.com. [visual identity], [repository]

### The glass

58. Can the launcher find out how bright the windows behind it are? This
   is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound


### Tokens and components


### Assistant visuals

59. Where the character is shown small, such as in a list row or in
   the header of the folded call, is that the character far away, or a
   picture of it apart from the room? [assistant visuals]
60. How does the character show that the microphone is muted? The owner
   does not want it to change colour. Ideas: a pose, such as looking
   around, or the figure going darker as if the lights went off.
   [assistant visuals]
61. With reduced motion, how does the character get from one place to
   another without walking? [assistant visuals]
62. How much power does a three-dimensional figure use on a tablet
   that is on all day? No figures were found. [assistant visuals]
63. In which style are the full figures drawn, when they are redesigned
   later? Five styles are on the figure style board. [assistant visuals]
64. Does a figure have a mouth that moves when it talks, and arms? Both
   are ideas for the thread on the figures. [assistant visuals]
65. Is the figure of the first release a rendered three-dimensional one,
   or the flat one for now? [assistant visuals]
66. Who draws the figures, and how many are there in the first release?
   [assistant visuals]
67. How does a person give their own assistant a look: by choosing from
   a set of figures, by adjusting parts such as colour and clothing, or
   by supplying their own drawing? [assistant visuals]
68. How playful is the default household assistant: cute, friendly, or
   calm? [assistant visuals]
69. May a person bring their own figure, such as a character they like
   from elsewhere? The project cannot ship characters that belong to
   others. [assistant visuals]
70. From the research: which of the three routes above do the first
   figures take? [assistant visuals]

### The clients

71. How does the character look while home cannot be reached? This is
   for the thread on the character. [visual phone]
72. How does a person reach the settings of the voice page, which has no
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
