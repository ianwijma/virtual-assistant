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
unless corrected. Earlier readings are confirmed by the owner.

1. "Our own harness" is read as: our own loop, tools, gateway and memory
   for every provider, with Claude Code and Codex kept as backends that
   run their own loop, since a subscription cannot be used any other
   way. [harness]

## 1. Now

None at the moment.

## 2. Next

### The harness

2. Is there a fast path that answers simple commands without the AI
   model? It is the only measure that brings a command such as "set a
   timer for five minutes" under one second with any provider. Its
   price: those commands are understood by fixed patterns, not by the
   model, in each language. [harness voice]
3. With a subscription the first word comes after 0.67 to 1.2 seconds,
   and a turn with a tool takes 2 to 5 seconds. What covers the wait in
   the first release: a thinking sound, a short spoken word, or nothing?
   [harness voice]
4. A tool that waits minutes for an approval: does the turn stay open
   until the answer, or does the assistant say that it has asked, end
   the turn, and take the answer up as a new turn when it comes? A turn
   that stays open for more than about five minutes answers slowly.
   [harness core], [approvals]
5. Answering early: neither LiveKit nor Pipecat runs any tool before the
   turn is confirmed. Does our rule stay, that tools that only read may
   run early? If it stays: is the result still used when the person
   recognised at the end of the turn is not the person assumed at the
   early end? [harness core], [speech to text]
6. A turn that has read something from outside the house, such as an
   email, is marked, and from then on a tool that sends a message,
   spends money or touches security needs an approval. This asks more
   often than decision 78 allows for now. Is it added with the first
   tool that reads from outside? [harness tools]
7. Is a Claude subscription still offered as a provider from day one?
   Anthropic's terms speak of individual use and of an end user's own
   plan in the unmodified tool, while a household, guests included,
   would share one plan. And is an Anthropic API key offered beside it,
   as the route the terms clearly allow? [harness research],
   [ai providers]
8. Is a ChatGPT plan used through the Codex tool, as planned, or through
   OpenAI's "Sign in with ChatGPT" programme? Codex's documentation says
   its sign-in is not permitted for commercial services. The programme
   needs the project to register, and may need a commercial agreement
   once hardware is sold. [harness research], [ai providers]

## 3. Later

### Data and settings

9. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]

### Identity and guests

10. What a restricted role for children may do, once it is added.
   [identity]

### Voice and the character

11. What is kept for longer: the text of past conversations, a summary
   of each, a profile of the person, or only some of these? And how long
   is each kept: the text for about a week, as thought earlier, a
   summary longer, a line in the profile until it is removed or until it
   was not used for some time? [harness memory], [assistants]
12. Does an assistant learn about a person by itself, or only when told?
   Is each new line in a profile approved by the person first, or
   written freely and shown afterwards? Where is the line with "remember
   this for me", which is a tool of lists? [harness memory], [lists]
13. Is there a memory of the household, who may add to it, and may guests
   hear it? [harness memory]
14. May an admin see or remove what is remembered for another person?
   And for a child, once that role exists: is memory on, and may a
   parent see it? [harness memory]
15. Is memory one for a person across all assistants, or one for each
   assistant? [harness memory]
16. Does an assistant say when it uses something it remembered? Is there
   a way to say "do not remember this", and a switch to turn memory off
   for a person? [harness memory]

### The harness

17. After the first release: may a household install outside tool
   servers and add skills at all, and who may: an admin only, or a
   person for their own assistant? Are skills with scripts wanted,
   given that they need a closed place to run? [harness tools],
   [harness skills]
18. May a person have an answer to an approval remembered ("always allow
   this"), and for which risks? [harness tools]
19. After the first release: is a fast model put in front of a slow one,
   so that a subscription can be used for speech without waiting for it?
   [harness voice]
20. Is there a limit to what one person, or one piece of background work,
   may use of the AI in a day, and who sets it? [harness voice]
21. The numbers for interrupting: how much speech interrupts, and how
   long a silence lets the answer go on. [harness core]

### Clients

22. The App Store's terms conflict with the GPL. How is the project's own
   iOS build published? To be worked out before iOS is built. [mobile]

### Described screens, tokens and the repository

23. Where the translations live, when a second language is added. English
   is the only language at first, so this is not worked out now: one
   folder at the root with a text direction for each language, or in each
   crate and app that uses them. [repository]
24. The build order of the parts. There is no roadmap yet; it is decided
   after the technical details are clear. [repository]
25. The layout of the repository as a monorepo of crates and applications,
   with the names of its folders. An agent proposes it when
   implementation starts, since the owner is not a Rust developer and
   wants guidance. [repository]
26. Which of the listed crates that could be published are published
   after the first release, and how publishing works then: the name, the
   account that owns it on crates.io, who keeps it up, and what it costs
   the project. [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct.

27. The harness: what it consists of, in seven files. The core, the
   backends, tools, skills, memory, and voice and background work, with
   an overview that says what is built first, later and not at all.
   [harness], [harness core], [harness backends], [harness tools],
   [harness skills], [harness memory], [harness voice]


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

28. Which database the server uses, and how search stays fast over years
   of history. The owner leans towards PostgreSQL, for being open source
   and for its extensions such as time series, unless there is a strong
   case for SQLite. Also whether following several logs is simple enough,
   checked together with the choice. [server], [data], [clipboard]
29. How the server program replaces itself and restarts safely, and how it
   is rolled back when a new version fails to start. [server]
30. How a vendor's command-line tool is installed and signed in to from
   the admin panel, including inside a container. [ai providers]
31. How the vault encrypts its secrets, so that control of the running
   server does not expose them, and where that key is kept. Kept small;
   if it slows the work, the first release relies on disk encryption.
   [vault]
32. Whether audio on the device's connection is fast enough, and whether
   JSON is fast enough for syncing large histories. To be measured when
   the first devices exist. [protocol]

### Identity and guests

33. Whether finding the server by mDNS works reliably from the Android and
   iOS apps, and on home networks that separate Wi-Fi clients.
   [pairing]

### The harness

34. Whether a prepared turn can be thrown away in a running Claude Code,
   and whether a spare process hides the restart when it cannot. This
   needs a small prototype. [harness backends]
35. genai against rig as the library for talking to models, and how a
   local model on a small box fares with our own loop, including
   whether Ollama keeps the start of a prompt ready between requests.
   [harness backends]
36. Which share of what a household says the fast path can handle. Home
   Assistant publishes no number. [harness voice]
37. How fast a small box reads a profile of 400 tokens, and whether
   searching by words is enough in Dutch. [harness memory]

### Notifications and approvals

38. How notifications reach a phone when the app is closed. To compare:
   what works on Android without Google's push service, what iOS allows,
   and simply accepting Google's and Apple's push services with a small
   relay if one is needed. Include what happens when the connection is
   lost. [mobile]
39. Signing in with Google or Microsoft for email, after the first
   release: who registers the application with each company, and what
   Google's review of applications that read mail involves. [email]
40. Whether a notification can open the email in the person's own email
   application, on a phone and on a desktop. [email]

### Voice and the character

41. Which wake word detector to use, and whether a detection is confirmed
   by transcribing the same audio. Wake words are typed in freely, so the
   detector must accept any word. Finding the wake word in the transcript
   is the fallback, though transcripts can get the word wrong. Also:
   whether training a device per person, from several places in the room,
   improves detection. [wake word]
42. Which small local speech-to-text model and small local voice are the
   defaults, which better ones are suggested in set-up, and which of them
   have licences that allow selling hardware. [speech to text],
   [text to speech], [licensing]
43. Echo: how a device ignores its own voice while it speaks and still
   hears another voice, so that "stop" works. [voice]
44. How a desktop that listens always knows that it is being spoken to,
   and not a colleague or a call. [summoning]
45. How a reply tag is lined up with the moment in the speech where it
   stands. [reply tags]
46. Whether the nine expression tags are enough to animate the simple
   figure, or whether the character needs more, such as a look in a
   direction, a gesture or a walk. Behaviours such as a drum roll or a
   light bulb may instead follow from what happens, and not from a tag.
   Done with the thread on the character. [reply tags]

### Clients

47. How notifications, clipboard access, global hotkeys and window control
   work across Linux desktops on X11 and Wayland. The limits on Wayland
   are a known risk. It includes two things that Wayland keeps from an
   ordinary window: placing the stack of notification cards at the top
   right, and knowing which screen holds the pointer. [desktop]
48. How our own Wayland code reaches the window that Slint makes, to ask
   for the blur behind it, and whether it can be made to work in the
   renderers that have the blur. [desktop]
49. Whether the desktop of the owner's machine, from before COSMIC,
   supports the blur protocol at all. [desktop]
50. Whether an iPad can read the light in the room, as the dark setting
   needs. Without it, an iPad uses the hours. [household tablet]
51. Whether the shared Rust core can be compiled for the browser, so that
   a later voice page reuses the core and the components, as the admin
   panel already does with Rust and Leptos. Nothing has been checked. The
   alternative is a small page that only relays audio. [voice page]
52. How copied HTML is drawn with its formatting, safely, on each
   platform: a sandboxed frame in a browser, and whatever the Rust
   desktop client and the phone apps can use. [clipboard]
53. How the admin panel and the voice page get HTTPS that a browser
   trusts, for a non-technical person. To compare: certificates through
   Tailscale, a proxy domain per installation that the project provides,
   the person's own certificates, accepting the browser's warning at
   first, the server's own certificate authority, and any other way
   found. The proxy domain depends on the project's web address, which is
   not chosen. An AI assistant could also walk a person through the
   set-up. [networking]

### Described screens, tokens and the repository

54. How each AI provider produces A2UI screens, including through a
   command-line tool. [ai providers], [a2ui]
55. Whether any Rust implementation of A2UI exists, and whether the A2UI
   project would accept or list one. [a2ui]
56. Whether A2UI suits screens our own code defines locally, and what it
   costs in latency. [a2ui]
57. Whether Inter, JetBrains Mono and the Phosphor icon set come in a form
   that each of the four toolkits can bundle without conversion that
   their licences forbid. [design tokens]
58. Which licence our own icons, logo and sounds carry, and how the logo,
   as a mark of the product, sits with the GPLv3. [licensing]
59. Which of the services the system suggests have a referral programme,
   and on what terms. [licensing]
60. Can the development virtual machine run an Android emulator with sound
   and virtual machines inside it? Both need virtualisation inside a
   virtual machine. The Rust toolchain is not installed on it yet either.
   [repository]
61. Creating a crate against reusing one: per need, which existing crates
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

62. Which web address does the project use? heem.com, heem.app, heem.nl
   and heem.dev are taken. A prefix is likely, such as getheem.com. [visual identity], [repository]

### The glass

63. Can the launcher find out how bright the windows behind it are? This
   is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound


### Tokens and components


### Assistant visuals

64. Where the character is shown small, such as in a list row or in
   the header of the folded call, is that the character far away, or a
   picture of it apart from the room? [assistant visuals]
65. How does the character show that the microphone is muted? The owner
   does not want it to change colour. Ideas: a pose, such as looking
   around, or the figure going darker as if the lights went off.
   [assistant visuals]
66. With reduced motion, how does the character get from one place to
   another without walking? [assistant visuals]
67. How much power does a three-dimensional figure use on an old tablet
   that is on all day? No figures were found. [assistant visuals]
68. In which style are the full figures drawn, when they are redesigned
   later? Five styles are on the figure style board. [assistant visuals]
69. Does a figure have a mouth that moves when it talks, and arms? Both
   are ideas for the thread on the figures. [assistant visuals]
70. Is the figure of the first release a rendered three-dimensional one,
   or the flat one for now? [assistant visuals]
71. Who draws the figures, and how many are there in the first release?
   [assistant visuals]
72. How does a person give their own assistant a look: by choosing from
   a set of figures, by adjusting parts such as colour and clothing, or
   by supplying their own drawing? [assistant visuals]
73. How playful is the default household assistant: cute, friendly, or
   calm? [assistant visuals]
74. May a person bring their own figure, such as a character they like
   from elsewhere? The project cannot ship characters that belong to
   others. [assistant visuals]
75. From the research: which of the three routes above do the first
   figures take? [assistant visuals]

### The clients

76. How does the character look while home cannot be reached? This is
   for the thread on the character. [visual phone]
77. How does a person reach the settings of the voice page, which has no
   menu? [visual voice page]

### The mockups

[identity]: design/technical/server/identity-and-sharing.md
[assistants]: design/technical/voice/assistants.md
[summoning]: design/technical/voice/summoning.md
[wake word]: design/technical/voice/wake-word.md
[speaker identification]: design/technical/voice/speaker-identification.md
[notifications]: design/technical/server/notifications-and-routing.md
[harness]: design/technical/harness/README.md
[harness core]: design/technical/harness/core.md
[harness backends]: design/technical/harness/backends.md
[harness tools]: design/technical/harness/tools.md
[harness skills]: design/technical/harness/skills.md
[harness memory]: design/technical/harness/memory.md
[harness voice]: design/technical/harness/voice.md
[harness research]: design/technical/harness/research.md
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
