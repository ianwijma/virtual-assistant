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

### The agent runtime

1. How is the server wired to the harnesses? Direct, as proposed: each
   vendor's own protocol, and a small loop of our own for OpenRouter and
   Ollama. Or ACP everywhere: one protocol and any harness, but Node on
   the server and half a second more for Codex. Or Goose in the middle:
   one harness for all four providers, at 0.94 seconds and 760 MB with
   Claude Code behind it. [agent runtime]
2. Is 0.67 seconds to the first word, and about 2 seconds for a turn
   with a tool, acceptable for an assistant on a subscription? If not,
   what covers the wait: a short spoken acknowledgement, or a fast model
   in front that calls the harness as a slow tool? [agent runtime]
3. Is a Claude subscription still offered as a provider from day one?
   Anthropic's terms speak of individual use and of an end user's own
   plan in the unmodified tool, while a household, guests included,
   would share one plan. And is an Anthropic API key offered beside it,
   as the route the terms clearly allow? [agent runtime], [ai providers]
4. Is a ChatGPT plan used through the Codex tool, as planned, or through
   OpenAI's "Sign in with ChatGPT" programme? Codex's documentation says
   its sign-in is not permitted for commercial services. The programme
   needs the project to register, and may need a commercial agreement
   once hardware is sold. [agent runtime], [ai providers]

## 3. Later

### Data and settings

5. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]

### Identity and guests

6. What a restricted role for children may do, once it is added.
   [identity]

### The agent runtime

7. After the first release: may a household install skills and outside
   tool servers at all, and is it enough that only an admin may?
   [agent runtime]

### Voice and the character

8. Long-term memory after the first release: what is kept, when it is
   forgotten, and how conversations are compacted. The research on
   Hermes Agent gives a starting point: a small profile per person that
   the model writes and that has a fixed size, search over past
   conversations, and approval of what is written; or a separate memory
   layer that the server calls with the person's identity, such as
   Hindsight (MIT) or Mem0 (Apache-2.0), both of which work with a local
   model. [assistants], [agent runtime]

### Clients

9. The App Store's terms conflict with the GPL. How is the project's own
   iOS build published? To be worked out before iOS is built. [mobile]

### Described screens, tokens and the repository

10. Where the translations live, when a second language is added. English
   is the only language at first, so this is not worked out now: one
   folder at the root with a text direction for each language, or in each
   crate and app that uses them. [repository]
11. The build order of the parts. There is no roadmap yet; it is decided
   after the technical details are clear. [repository]
12. The layout of the repository as a monorepo of crates and applications,
   with the names of its folders. An agent proposes it when
   implementation starts, since the owner is not a Rust developer and
   wants guidance. [repository]
13. Which of the listed crates that could be published are published
   after the first release, and how publishing works then: the name, the
   account that owns it on crates.io, who keeps it up, and what it costs
   the project. [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct.

14. The agent runtime: one definition of each tool behind the gateway;
   Claude Code and Codex are driven as they are, stripped to our tools;
   OpenRouter and Ollama get a small loop of our own; skills and outside
   tool servers come after the first release. [agent runtime]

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

15. Which database the server uses, and how search stays fast over years
   of history. The owner leans towards PostgreSQL, for being open source
   and for its extensions such as time series, unless there is a strong
   case for SQLite. Also whether following several logs is simple enough,
   checked together with the choice. [server], [data], [clipboard]
16. How the server program replaces itself and restarts safely, and how it
   is rolled back when a new version fails to start. [server]
17. How a vendor's command-line tool is installed and signed in to from
   the admin panel, including inside a container. [ai providers]
18. How the vault encrypts its secrets, so that control of the running
   server does not expose them, and where that key is kept. Kept small;
   if it slows the work, the first release relies on disk encryption.
   [vault]
19. Whether audio on the device's connection is fast enough, and whether
   JSON is fast enough for syncing large histories. To be measured when
   the first devices exist. [protocol]

### The agent runtime

20. Whether a turn that was prepared early can be thrown away in Claude
   Code and in Codex, how the timing holds over a long conversation, and
   how Goose and our own loop compare with a local model on a small box.
   This needs a small prototype. [agent runtime]
21. What the research could not verify: whether Codex's file-editing tool
   can be switched off, whether its tools answered by the driving
   program stay stable while marked experimental, and whether rig
   streams text while a tool call is still forming. [agent runtime]

### Identity and guests

22. Whether finding the server by mDNS works reliably from the Android and
   iOS apps, and on home networks that separate Wi-Fi clients.
   [pairing]

### Notifications and approvals

23. How notifications reach a phone when the app is closed. To compare:
   what works on Android without Google's push service, what iOS allows,
   and simply accepting Google's and Apple's push services with a small
   relay if one is needed. Include what happens when the connection is
   lost. [mobile]
24. Signing in with Google or Microsoft for email, after the first
   release: who registers the application with each company, and what
   Google's review of applications that read mail involves. [email]
25. Whether a notification can open the email in the person's own email
   application, on a phone and on a desktop. [email]

### Voice and the character

26. Which wake word detector to use, and whether a detection is confirmed
   by transcribing the same audio. Wake words are typed in freely, so the
   detector must accept any word. Finding the wake word in the transcript
   is the fallback, though transcripts can get the word wrong. Also:
   whether training a device per person, from several places in the room,
   improves detection. [wake word]
27. Which small local speech-to-text model and small local voice are the
   defaults, which better ones are suggested in set-up, and which of them
   have licences that allow selling hardware. [speech to text],
   [text to speech], [licensing]
28. Echo: how a device ignores its own voice while it speaks and still
   hears another voice, so that "stop" works. [voice]
29. How a desktop that listens always knows that it is being spoken to,
   and not a colleague or a call. [summoning]
30. How a reply tag is lined up with the moment in the speech where it
   stands. [reply tags]
31. Whether the nine expression tags are enough to animate the simple
   figure, or whether the character needs more, such as a look in a
   direction, a gesture or a walk. Behaviours such as a drum roll or a
   light bulb may instead follow from what happens, and not from a tag.
   Done with the thread on the character. [reply tags]

### Clients

32. How notifications, clipboard access, global hotkeys and window control
   work across Linux desktops on X11 and Wayland. The limits on Wayland
   are a known risk. It includes two things that Wayland keeps from an
   ordinary window: placing the stack of notification cards at the top
   right, and knowing which screen holds the pointer. [desktop]
33. How our own Wayland code reaches the window that Slint makes, to ask
   for the blur behind it, and whether it can be made to work in the
   renderers that have the blur. [desktop]
34. Whether the desktop of the owner's machine, from before COSMIC,
   supports the blur protocol at all. [desktop]
35. Whether an iPad can read the light in the room, as the dark setting
   needs. Without it, an iPad uses the hours. [household tablet]
36. Whether the shared Rust core can be compiled for the browser, so that
   a later voice page reuses the core and the components, as the admin
   panel already does with Rust and Leptos. Nothing has been checked. The
   alternative is a small page that only relays audio. [voice page]
37. How copied HTML is drawn with its formatting, safely, on each
   platform: a sandboxed frame in a browser, and whatever the Rust
   desktop client and the phone apps can use. [clipboard]
38. How the admin panel and the voice page get HTTPS that a browser
   trusts, for a non-technical person. To compare: certificates through
   Tailscale, a proxy domain per installation that the project provides,
   the person's own certificates, accepting the browser's warning at
   first, the server's own certificate authority, and any other way
   found. The proxy domain depends on the project's web address, which is
   not chosen. An AI assistant could also walk a person through the
   set-up. [networking]

### Described screens, tokens and the repository

39. How each AI provider produces A2UI screens, including through a
   command-line tool. [ai providers], [a2ui]
40. Whether any Rust implementation of A2UI exists, and whether the A2UI
   project would accept or list one. [a2ui]
41. Whether A2UI suits screens our own code defines locally, and what it
   costs in latency. [a2ui]
42. Whether Inter, JetBrains Mono and the Phosphor icon set come in a form
   that each of the four toolkits can bundle without conversion that
   their licences forbid. [design tokens]
43. Which licence our own icons, logo and sounds carry, and how the logo,
   as a mark of the product, sits with the GPLv3. [licensing]
44. Which of the services the system suggests have a referral programme,
   and on what terms. [licensing]
45. Can the development virtual machine run an Android emulator with sound
   and virtual machines inside it? Both need virtualisation inside a
   virtual machine. The Rust toolchain is not installed on it yet either.
   [repository]
46. Creating a crate against reusing one: per need, which existing crates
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

47. Which web address does the project use? heem.com, heem.app, heem.nl
   and heem.dev are taken. A prefix is likely, such as getheem.com. [visual identity], [repository]

### The glass

48. Can the launcher find out how bright the windows behind it are? This
   is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound


### Tokens and components


### Assistant visuals

49. Where the character is shown small, such as in a list row or in
   the header of the folded call, is that the character far away, or a
   picture of it apart from the room? [assistant visuals]
50. How does the character show that the microphone is muted? The owner
   does not want it to change colour. Ideas: a pose, such as looking
   around, or the figure going darker as if the lights went off.
   [assistant visuals]
51. With reduced motion, how does the character get from one place to
   another without walking? [assistant visuals]
52. How much power does a three-dimensional figure use on an old tablet
   that is on all day? No figures were found. [assistant visuals]
53. In which style are the full figures drawn, when they are redesigned
   later? Five styles are on the figure style board. [assistant visuals]
54. Does a figure have a mouth that moves when it talks, and arms? Both
   are ideas for the thread on the figures. [assistant visuals]
55. Is the figure of the first release a rendered three-dimensional one,
   or the flat one for now? [assistant visuals]
56. Who draws the figures, and how many are there in the first release?
   [assistant visuals]
57. How does a person give their own assistant a look: by choosing from
   a set of figures, by adjusting parts such as colour and clothing, or
   by supplying their own drawing? [assistant visuals]
58. How playful is the default household assistant: cute, friendly, or
   calm? [assistant visuals]
59. May a person bring their own figure, such as a character they like
   from elsewhere? The project cannot ship characters that belong to
   others. [assistant visuals]
60. From the research: which of the three routes above do the first
   figures take? [assistant visuals]

### The clients

61. How does the character look while home cannot be reached? This is
   for the thread on the character. [visual phone]
62. How does a person reach the settings of the voice page, which has no
   menu? [visual voice page]

### The mockups

[identity]: design/technical/server/identity-and-sharing.md
[assistants]: design/technical/voice/assistants.md
[summoning]: design/technical/voice/summoning.md
[wake word]: design/technical/voice/wake-word.md
[speaker identification]: design/technical/voice/speaker-identification.md
[notifications]: design/technical/server/notifications-and-routing.md
[agent runtime]: design/technical/server/agent-runtime.md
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
