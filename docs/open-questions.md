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
   any newer layout the server sends. The admin panel stores nothing in
   the browser. [a2ui]

2. Reading: a desktop that always listens does so only while the
   computer is unlocked. Where a computer holds several accounts, the
   passcode is asked at each unlock, unless a person chooses to keep
   their account unlocked, which is off by default. [summoning],
   [desktop], [identity]

3. Reading: UniFFI is used for the Kotlin bindings if it works in the
   build. If it does not, the bindings are written by hand over JNI.
   [repository]

4. Reading: an admin can set after how long the database copies made
   before updates are removed, and can switch that removal off. [server]

5. A name per household with a public certificate, for browsers, so that
   nobody has to trust the server's own certificate authority. It needs the
   project's web address and a small DNS service run by the project.
   [networking]

   Suggested answer: yes, after the first release and once the web address
   is chosen. The project runs the small DNS service. It is optional for a
   household, and the server's own certificate authority stays the way
   without it. (from 3. Later)

6. What a restricted role for children may do, once it is added. [identity]

   Suggested answer: a child may talk to the assistants, use the household's
   lists, timers and broadcasts, and has their own chats. A child has no
   email, no clipboard history and no settings beyond their own look, gives
   no approvals, and cannot add devices or people. An admin can loosen each
   of these per child. (from 3. Later)

7. Long-term memory after the first release: what is kept, when it is
   forgotten, and how conversations are compacted. [assistants]

   Suggested answer: an assistant keeps a fact when a person asks it to
   remember, or when it proposes one and the person agrees. A person sees,
   changes and removes their memories in the app. Nothing is forgotten by
   itself. A long conversation is summarised for the model when it no longer
   fits, and the full text stays in the history. (from 3. Later)

8. The App Store's terms conflict with the GPL. How is the project's own iOS
   build published? To be worked out before iOS is built. [mobile]

   Suggested answer: the licence gets an additional permission under section
   7 of the GPLv3 that allows distribution through app stores. It is added
   before the first outside contribution, so that all code carries it. The
   iOS build uses no dependency under the GPL that lacks such a permission.
   (from 3. Later)

9. How notifications reach an iPhone. Apple's push needs a relay run by the
   project; Apple's Local Push Connectivity works at home only and needs an
   entitlement. [mobile]

   Suggested answer: a small relay run by the project sends a wake-up
   without content through Apple's push. The iPhone then fetches the
   notification from the home server itself, so the relay never sees what it
   says. (from 3. Later)

10. Where the translations live, when a second language is added. English is
   the only language at first, so this is not worked out now: one folder at
   the root with a text direction for each language, or in each crate and
   app that uses them. [repository]

   Suggested answer: one folder at the root, with one file per language that
   states its text direction, read by both the Rust and the TypeScript
   parts. (from 3. Later)

11. The layout of the repository as a monorepo of crates and applications,
   with the names of its folders. An agent proposes it when implementation
   starts, since the owner is not a Rust developer and wants guidance.
   [repository]

   Suggested answer: the layout drawn in the repository design is the
   starting layout: `crates/`, `packages/` and `apps/`, with the folders
   shown there. It may change as the code grows. (from 3. Later)

## 1. Now

None at the moment.

## 2. Next

### Clients

12. Which of the two ways the glass uses on Linux: CSS `backdrop-filter`,
   or one canvas that draws the blur on the graphics card? The owner
   chooses after the first build task. [desktop], [glass], [clients]

## 3. Later

### Data and settings

13. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]

### Identity and guests


### Voice and the character

14. Which detector replaces the transcript route for the wake word, and
    whether training per person or per room helps. [wake word]

### Clients


### Described screens, tokens and the repository

15. Which web address does the project use? heem.com, heem.app, heem.nl
    and heem.dev are taken. A prefix is likely, such as getheem.com.
    [visual identity], [repository]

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

16. May a phone write its clipboard when another device sends it an item,
    and how? [clipboard]
17. Whether audio on the device's connection is fast enough, and whether
    JSON is fast enough for syncing large histories. To be measured when
    the first devices exist. [protocol]

### Identity and guests


### Notifications and approvals


### Voice and the character

18. Whether the nine expression tags are enough to animate the simple
    figure, or whether the character needs more, such as a look in a
    direction or a gesture. Behaviours such as a drum roll or a
    light bulb may instead follow from what happens, and not from a tag.
    Walking about, looking around and sleeping come from the character's
    own behaviour model, so the question is about what the model itself
    should be able to ask for. Done with the thread on the character.
    [reply tags]
19. Which Moonshine model and which decoding path in sherpa-onnx give
    interim words and an early end of turn? sherpa-onnx runs Moonshine
    through its offline recogniser. [speech to text]

### Clients

20. How is the GNOME Shell extension built, and installed from the app,
    and for which GNOME versions? The extension format changed in GNOME
    45, from memory, which was not checked. [desktop]

### Described screens, tokens and the repository

21. Is the community `a2ui-express` crate (version 0.3.0, Apache-2.0,
    published 26 November 2026) good enough to build the Express compiler
    on, or do we write the compiler and the checking ourselves? [a2ui]
22. What does the renderer cost in time against plain React? This is
    measured when it is built. [a2ui]
23. Do passkeys work with the server's own certificate? They need a secure
    page and a domain name in the browser. [repository]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name


### The glass

24. Can the launcher find out how bright the windows behind it are? This
    is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound


### Tokens and components


### Assistant visuals

25. Where the character is shown small, such as in a list row or in
    the header of the folded call, is that the character far away, or a
    picture of it apart from the room? [assistant visuals]
26. How does the character show that the microphone is muted? The owner
    does not want it to change colour. Ideas: a pose, such as looking
    around, or the figure going darker as if the lights went off.
    [assistant visuals]
27. With reduced motion, how does the character get from one place to
    another without walking? [assistant visuals]
28. How much power does a three-dimensional figure use on a tablet
    that is on all day? No figures were found. [assistant visuals]
29. In which style are the full figures drawn, when they are redesigned
    later? Five styles are on the figure style board. [assistant visuals]
30. Does a figure have a mouth that moves when it talks, and arms? Both
    are ideas for the thread on the figures. [assistant visuals]
31. Is the figure of the first release a rendered three-dimensional one,
    or the flat one for now? [assistant visuals]
32. Who draws the figures, and how many are there in the first release?
    [assistant visuals]
33. How does a person give their own assistant a look: by choosing from
    a set of figures, by adjusting parts such as colour and clothing, or
    by supplying their own drawing? [assistant visuals]
34. How playful is the default household assistant: cute, friendly, or
    calm? [assistant visuals]
35. May a person bring their own figure, such as a character they like
    from elsewhere? The project cannot ship characters that belong to
    others. [assistant visuals]
36. From the research: which of the three routes above do the first
    figures take? [assistant visuals]

### The clients

37. How does the character look while home cannot be reached? This is
    for the thread on the character. [visual phone]
38. How does a person reach the settings of the voice page, which has no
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
