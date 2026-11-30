# Open questions

Every open question, in one list, sorted from what matters most now to
what can wait. This is the document the owner answers from. Each question
also sits at the end of the design document it belongs to, which is linked
after the question. A question that sits in two design documents is listed
once here.

## How the list is sorted

| Part | What is in it | Who moves it forward |
|---|---|---|
| [To confirm](#to-confirm) | Readings of earlier answers, and answers an agent gave at the owner's request | The owner, only if a reading or an answer is wrong |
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
unless corrected. The readings below are new; all earlier ones are
confirmed by the owner.

1. "The AI model controls the character" is read as: the model controls
   what the character does within a reply, through tags. The states that
   follow from the system, such as listening and thinking, and its
   automatic life, such as blinking, are driven by the system.
   [character control]
2. "Not every character has the same tags" is read as: a figure may have
   tags of its own beyond the nine of the first list, and may leave some
   of the nine out. [character control], [reply tags]

The items below are not readings. They are answers an agent gave, at the
owner's request of 29 November 2026, to the open questions the character
work raised. None is confirmed by the owner. Each is written into its
design file, marked there as to confirm, and stands until the owner
corrects it. The reason follows each answer.

3. The model chooses what the character means to do and the system
   chooses where: a figure can declare movement tags, such as pacing,
   coming closer or looking at what it shows, and the system turns each
   into a place that fits the screen. The model does not know the
   layout, but the owner wants it to control as much of the character
   as it can. A first answer, with no movement tags at all, was replaced
   in review. [character control]
4. The project's own figures are published under CC BY-SA 4.0, with the
   Blender files in the repository. It is the usual licence for art, and
   Creative Commons lists it as compatible one way with GPLv3.
   [character control]
5. A tag such as laugh does not make the voice laugh in the first
   release; it may later, where the voice can. The default local voices
   cannot, and only Cartesia's streaming connection takes such a tag.
   [character control]
6. In the first release a tag's time in its clause is estimated from its
   place in the text, for every voice; timings from the voice come later.
   It works with every voice and needs nothing from it. [reply tags],
   [character control]
7. No local voice gives timings through sherpa-onnx today. Piper's own
   engine gives phoneme timings as an experiment and Kokoro's Python
   pipeline gives word times; the first release needs neither, and
   Piper's alignments are tried first later. Tags are estimated and the
   mouth follows loudness. [character control], [text to speech]
8. The voice page draws the character with the shared renderer, compiled
   to WebAssembly on WebGPU or WebGL2, and three-vrm is the fallback. One
   renderer keeps the character the same everywhere, and the admin panel
   is Rust in WebAssembly already. Speed is measured when the page is
   built. [character control], [voice page]
9. A small head, as in a list row or the folded call, is a portrait of
   the figure apart from the room: a still picture in a list, drawn live
   in the call's header. A figure far away in the room could not fill a
   small frame. [assistant visuals]
10. With reduced motion the character fades out and in at its new place,
   at most 100 ms each, and its face still moves. This is the short fade
   that reduced motion already allows. [assistant visuals]
11. The project's own characters share one look, as one family: the
   plain look as built, with the family's face and proportions. An
   imported character keeps its own. The three figures are built
   together, so they already share it. [assistant visuals]
12. The mouth moves when the character talks, by the loudness of the
   voice at first. A character that talks with a still mouth looks wrong,
   and loudness works with every voice. [assistant visuals]
13. The first release draws the figures in one look, as built; a switch
   between looks, such as a filter that makes it flat, comes after the
   first release. No art style is chosen, so the first release shows the
   plain look, and a switch is an option of the renderer that can come
   later. [assistant visuals]
14. The figure is built in the project, in Blender: an agent builds it
   through Blender's Python interface and the owner checks it; no artist
   is paid for the first release. This is the quickest way to one
   simple figure. [assistant visuals]
15. Importing a character comes after the first release. Decision 467
   allows it, and it is not needed for a first working product.
   [assistant visuals]
16. VRM 1.0 and VRM 0.x can be imported, 0.x converted on import; plain
   glTF cannot. Many models are in 0.x, and plain glTF has no bone names
   or expressions. [assistant visuals]
17. The figure is a VRM 1.0 model, made in Blender and drawn by our own
   renderer. VRM gives the bones, expressions, gaze and mouth shapes the
   tags need, and Blender exports it with a free add-on. Parts a person
   does not have, such as ears or a tail, are extra bones with ordinary
   animations in the same file; VRM's own animation files do not carry
   them, which was checked on the exported bee. [assistant visuals]
18. While home cannot be reached the character looks as usual, does not
   listen, and shows a small "home not reachable" reaction when opened.
   This keeps the app as quiet as possible, and the figure is kept on
   the device. [visual phone]
19. The scripts in `figures/` only make the models, and rendering and
   posing are done in Rust or, where Rust cannot draw inside a
   platform's app, by another front end. This is read as: if another
   engine draws, the pose still comes from the Rust core, which hands it
   the bones and the face's weights each frame. The character then
   behaves the same on every client, whatever draws it.
   [figure standards]

The items below are readings of the owner's answer of 30 November 2026
that the three figures are finished as built. None is confirmed by the
owner. Each is written into its design file, marked there as to
confirm, and stands until the owner corrects it.

20. "Assistant colour is gone" is read as: an assistant has no colour of
   its own to set. A person picks a figure and one of its kinds,
   colours or patterns, and that is the whole configuration of its look.
   The bee's "own colours" kind keeps the fixed colours it is built
   with. [assistant visuals]
21. Springs own the feelers, gills and tails: clips and drivers move only
   the first bone of each such chain, as built. A spring that no clip
   fights swings freely. [figure standards]
22. The budget is one skinned mesh, and one more for see-through parts
   such as wings, as built. [figure rendering]
23. As built, all three figures walk on their legs; hovering, for the bee,
   and flying, for the butterfly, are tags of their own. Whether they
   fly from place to place is left for later. [figure animation]
24. Reduced motion stays as the framework proposes: gestures, wing beats
   and swinging parts move slower and smaller, walking is a fade, and
   there is no idle wandering. [figure framework]
25. No artist is asked for before the first release; the figures can be
   improved later, by an artist or not. [assistant visuals]
26. "There is only one character per screen, and none inside an A2UI
   screen" is read as: the A2UI catalog has no Character component, and
   the client draws the character around the screen the assistant
   composed. The small live view is the head view, framed on the face,
   with its face animated and its mouth moving, used only where the full
   figure is not on the same screen; a card's row shows an icon or, there,
   the head view. [a2ui], [figure framework], [components]

## 1. Now

Nothing is waiting here at the moment.

## 2. Next

27. Which tablet is the reference "old tablet" for the figure's budget
   and frame rates? The proposal assumes an Android tablet of about 2016
   with an OpenGL ES 3.0 graphics chip. If the owner has one, it is the
   one to measure on. [figure framework]

## 3. Later

28. The App Store's terms conflict with the GPL. How is the project's
   own iOS build published? To be worked out before iOS is built.
   [mobile]
29. What a restricted role for children may do, once it is added.
   [identity]
30. The build order of the parts. There is no roadmap yet; it is decided
    after the technical details are clear. [repository]
31. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]
32. How the research threads are run after the merge: one thread that
   starts several others by area, each raising a pull request?
   [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct.

33. Agree to the proposal for character control: the figure's manifest,
   importing a figure, what the model is told, the timing of tags, the
   mouth, how the model's tags and the system's behaviour are layered,
   the format and the renderer. Answers 6, 7, 8, 10, 12, 13, 15, 16 and
   17 under "To confirm" settle parts of it. [character control]
34. Agree to the proposal for the figure framework: the two crates of the
   core, what each client gives and gets, the fallbacks, accessibility,
   the tests and the order of the build; the figure's bones, the naming
   of extra bones, drivers for the parts before authored part tracks,
   the face by shapes, options by texture, the package and
   the check tool; the layers, the finer channels, the computed movement
   and the behaviour layer, with eight clips a figure; the renderer
   within WebGL2's limits, a picture the size of the figure, see-through
   wings, the frame rates and the new budget. It refines the proposal for
   character control above, and changes answer 17 under "To confirm":
   the parts are moved by drivers first, not by animations in the file.
   [figure framework], [figure data], [figure animation],
   [figure rendering]
35. Agree to the proposal for the figure's standards: poses and clips as
   VRM Animation for the humanoid and the face, with the parts as glTF
   animations inside the `.vrm`; the face of each state in its clip;
   what moves from the manifest to the standards, and the axes stated in
   the file's terms; our own renderer on wgpu, with Filament instead of
   Bevy as the fallback, fed the pose by the Rust core. It changes the
   fallback in the proposal for character control.
   [figure standards], [character control]

## 5. To research

These need investigation. An agent does the work
and writes the outcome into the design; the owner then agrees or
corrects it. They are sorted by how much depends on them.

This work is done in separate threads, after the planning pull request is
merged. It is not started from the planning thread.

How the threads are run is not settled. The likely form: one thread
starts several others, by area. Each does its research, raises a pull request that updates the design, and puts
anything that needs the owner's answer into this list.

Research is kept as small as possible. It is done online, from
documentation and other projects. A small prototype is made only when a
question cannot be settled otherwise. The aim is a quick first working
product, not a complete study.

36. Which database the server uses, and how search stays fast over years
   of history. The owner leans towards PostgreSQL, for being open source
   and for its extensions such as time series, unless there is a strong
   case for SQLite. [server], [data], [clipboard]
37. Does our own wgpu renderer draw a skinned, morphing figure inside
   the Compose app on the reference old tablet through OpenGL ES 3.0,
   survive the app going to the background and back, and stay under
   8 ms a frame? And does Slint show it with a correct transparent edge
   on Linux? Two small experiments answer it; if OpenGL ES fails, the
   same is tried with Filament. [figure standards]
38. How notifications, clipboard access, global hotkeys and window
    control work across Linux desktops on X11 and Wayland. The limits on
    Wayland are a known risk. [desktop]
39. How notifications reach a phone when the app is closed. To compare:
   what works on Android without Google's push service, what iOS allows,
   and simply accepting Google's and Apple's push services with a small
   relay if one is needed. Include what happens when the connection is
   lost. [mobile]
40. Which wake word detector to use, and whether a detection is confirmed
   by transcribing the same audio. Wake words are typed in freely, so
   the detector must accept any word. Finding the wake word in the
   transcript is the fallback, though transcripts can get the word
   wrong. Also: whether training a device per person, from several
   places in the room, improves detection. [wake word]
41. Which small local speech-to-text model and small local voice are the
   defaults, which better ones are suggested in set-up, and which of
   them have licences that allow selling hardware. [speech to text],
   [text to speech], [licensing]
42. Which of the services the system suggests have a referral programme,
   and on what terms. [licensing]
43. Echo: how a device ignores its own voice while it speaks and still
   hears another voice, so that "stop" works. [voice]
44. How each AI provider produces A2UI screens, including through a
    command-line tool. [ai providers], [a2ui]
45. Whether any Rust implementation of A2UI exists, and whether the A2UI
    project would accept or list one. [a2ui]
46. Whether A2UI suits screens our own code defines locally, and what it
    costs in latency. [a2ui]
47. How copied HTML is drawn with its formatting, safely, on each
   platform: a sandboxed frame in a browser, and whatever the Rust
   desktop client and the phone apps can use. [clipboard]
48. How the admin panel and the voice page get HTTPS that a browser
   trusts, for a non-technical person. To compare: certificates through
   Tailscale, a proxy domain per installation that the project provides,
   the person's own certificates, accepting the browser's warning at
   first, and any other way found. An AI assistant could also walk a
   person through the set-up. [networking]
49. Signing in with Google or Microsoft for email, after the first
   release: who registers the application with each company, and what
   Google's review of applications that read mail involves. [email]
50. Can the development virtual machine run an Android emulator with
   sound and virtual machines inside it? Both need virtualisation inside
   a virtual machine. The Rust toolchain is not installed on it yet
   either. [repository]
51. How a vendor's command-line tool is installed and signed in to from
   the admin panel, including inside a container. [ai providers]
52. Whether a notification can open the email in the person's own email
   application, on a phone and on a desktop. [email]
53. How the vault encrypts its secrets, so that control of the running
   server does not expose them, and where that key is kept. Kept small;
   if it slows the work, the first release relies on disk encryption.
   [vault]
54. Whether finding the server by mDNS works reliably from the Android
   and iOS apps, and on home networks that separate Wi-Fi clients.
   [pairing]
55. Whether audio on the device's connection is fast enough, and whether
   JSON is fast enough for syncing large histories. To be measured when
   the first devices exist. [protocol]
56. How a desktop that listens always knows that it is being spoken to,
   and not a colleague or a call. [summoning]
57. How the server program replaces itself and restarts safely, and how
   it is rolled back when a new version fails to start. [server]
58. Can glass blur the character's figure on each client, and at what
   cost? On Android that needs a `TextureView` rather than a
   `SurfaceView`; on Linux, Slint blurring a texture from wgpu; in a
   browser, glass over a canvas. [figure rendering]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name

59. Which web address does the project use? heem.com, heem.app, heem.nl
   and heem.dev are taken. A prefix is likely, such as getheem.com. This
   is decided after the trade mark search. [visual identity]

### The glass

60. Can the launcher find out how bright the windows behind it are? This
   is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound


### Tokens and components


### Assistant visuals

61. How much power does a three-dimensional figure use on an old tablet
   that is on all day? No figures were found. It can only be measured on
   a real tablet, once the figure is built. [assistant visuals]
62. Which of the three figures is the default household assistant: the
   bee, the axolotl or the butterfly? [assistant visuals]
63. An assistant no longer has a colour of its own. Where the interface
   used that colour, what does it use: a colour taken from the figure's
   chosen kind, colour or pattern, or the interface's own accent? The
   places that used it are listed in the design file. [assistant visuals]
64. What does a touch on the character's figure do: nothing, a small
   reaction, or does it start a conversation? [figure framework]

### The clients

65. How does a person reach the settings of the voice page, which has no
   menu? [visual voice page]

### The mockups


### To research

An agent does this work and the owner agrees to the outcome.

66. Before the name is used in public: a search of the trade mark
   registers of the EU, the Benelux, the UK and the US for "Heem", in
   the classes for software and devices. It waits until then, since this
   is an open source project. The registers could not be reached in the
   checks so far. [visual identity]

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
[character control]: design/technical/voice/character-control.md
[figure framework]: design/technical/figure/README.md
[figure data]: design/technical/figure/figure-data.md
[figure animation]: design/technical/figure/animation.md
[figure rendering]: design/technical/figure/rendering.md
[figure standards]: design/technical/figure/standards.md
[speech to text]: design/technical/voice/speech-to-text.md
[text to speech]: design/technical/voice/text-to-speech.md
[licensing]: design/technical/licensing-and-hardware.md
[repository]: design/technical/repository.md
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
