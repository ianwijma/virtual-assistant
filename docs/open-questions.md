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
unless corrected. All readings so far are confirmed by the owner.

## 1. Now

Nothing is waiting here at the moment.

## 2. Next

Nothing is waiting here at the moment.

## 3. Later

1. The App Store's terms conflict with the GPL. How is the project's
   own iOS build published? To be worked out before iOS is built.
   [mobile]
2. What a restricted role for children may do, once it is added.
   [identity]
3. The build order of the parts. There is no roadmap yet; it is decided
    after the technical details are clear. [repository]
4. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]
5. How the research threads are run after the merge: one thread that
   starts several others by area, each raising a pull request?
   [repository]

## 4. Proposals to review

None at the moment. A proposal is a section headed "Proposal" in a design
file, written for the owner to agree to or correct.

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

6. Which database the server uses, and how search stays fast over years
   of history. The owner leans towards PostgreSQL, for being open source
   and for its extensions such as time series, unless there is a strong
   case for SQLite. [server], [data], [clipboard]
7. How notifications, clipboard access, global hotkeys and window
    control work across Linux desktops on X11 and Wayland. The limits on
    Wayland are a known risk. [desktop]
8. How notifications reach a phone when the app is closed. To compare:
   what works on Android without Google's push service, what iOS allows,
   and simply accepting Google's and Apple's push services with a small
   relay if one is needed. Include what happens when the connection is
   lost. [mobile]
9. Which wake word detector to use, and whether a detection is confirmed
   by transcribing the same audio. Wake words are typed in freely, so
   the detector must accept any word. Finding the wake word in the
   transcript is the fallback, though transcripts can get the word
   wrong. Also: whether training a device per person, from several
   places in the room, improves detection. [wake word]
10. Which small local speech-to-text model and small local voice are the
   defaults, which better ones are suggested in set-up, and which of
   them have licences that allow selling hardware. [speech to text],
   [text to speech], [licensing]
11. Which of the services the system suggests have a referral programme,
   and on what terms. [licensing]
12. Echo: how a device ignores its own voice while it speaks and still
   hears another voice, so that "stop" works. [voice]
13. How each AI provider produces A2UI screens, including through a
    command-line tool. [ai providers], [a2ui]
14. Whether any Rust implementation of A2UI exists, and whether the A2UI
    project would accept or list one. [a2ui]
15. Whether A2UI suits screens our own code defines locally, and what it
    costs in latency. [a2ui]
16. How copied HTML is drawn with its formatting, safely, on each
   platform: a sandboxed frame in a browser, and whatever the Rust
   desktop client and the phone apps can use. [clipboard]
17. How the admin panel and the voice page get HTTPS that a browser
   trusts, for a non-technical person. To compare: certificates through
   Tailscale, a proxy domain per installation that the project provides,
   the person's own certificates, accepting the browser's warning at
   first, and any other way found. An AI assistant could also walk a
   person through the set-up. [networking]
18. How a reply tag is lined up with the moment in the speech where it
   stands. [reply tags]
19. Signing in with Google or Microsoft for email, after the first
   release: who registers the application with each company, and what
   Google's review of applications that read mail involves. [email]
20. Can the development virtual machine run an Android emulator with
   sound and virtual machines inside it? Both need virtualisation inside
   a virtual machine. The Rust toolchain is not installed on it yet
   either. [repository]
21. How a vendor's command-line tool is installed and signed in to from
   the admin panel, including inside a container. [ai providers]
22. Whether a notification can open the email in the person's own email
   application, on a phone and on a desktop. [email]
23. How the vault encrypts its secrets, so that control of the running
   server does not expose them, and where that key is kept. Kept small;
   if it slows the work, the first release relies on disk encryption.
   [vault]
24. Whether finding the server by mDNS works reliably from the Android
   and iOS apps, and on home networks that separate Wi-Fi clients.
   [pairing]
25. Whether audio on the device's connection is fast enough, and whether
   JSON is fast enough for syncing large histories. To be measured when
   the first devices exist. [protocol]
26. How a desktop that listens always knows that it is being spoken to,
   and not a colleague or a call. [summoning]
27. How the server program replaces itself and restarts safely, and how
   it is rolled back when a new version fails to start. [server]

## 6. Visual design

An agent has proposed an answer to questions 30 to 59. Each proposal is
marked "Proposed, needs approval" and is not decided: it is written into
the design only when the owner approves it.

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name

28. Which web address does the project use? heem.com, heem.app, heem.nl
   and heem.dev are taken. A prefix is likely, such as getheem.com. This
   is decided after the trade mark search. [visual identity]

### The glass

29. Can the launcher find out how bright the windows behind it are? This
   is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound

30. When the code for signing in is wrong, do the six boxes shake once
   sideways, or only turn to the danger outline? The shake is shown in
   [the fields and menus
   film](design/visual/components/motion/fields-and-menus.html). A text
   field with an error does not shake. **Proposed, needs approval:**
   Yes, one short shake, and none with reduced motion. A wrong code is
   the one place where a shake is understood at once, and it is small
   and happens once. [motion]
31. Do the items of a menu arrive together with the menu, or one after
   another? They arrive together in [the fields and menus
   film](design/visual/components/motion/fields-and-menus.html).
   **Proposed, needs approval:** Together. Motion never makes a person
   wait, and a menu is used at once. [motion]
32. When another radio is chosen, does the soft ground fade from one row
   to the other, or slide as one ground, the way the chosen part of a
   segmented control does? It fades in [the controls
   film](design/visual/components/motion/controls.html). **Proposed,
   needs approval:** It fades. The rows of a list stay still; one ground
   sliding over them would draw more attention than a choice needs.
   [motion]
33. With reduced motion, does a loader stand still as a ring, or keep
   turning because it shows that something is happening? It stands still
   in [the controls
   film](design/visual/components/motion/controls.html). **Proposed,
   needs approval:** It stands still. Reduced motion keeps at most a
   short fade, and a turning ring is movement. The words beside it say
   that something is happening. [motion]
34. Does a new notification row grow in place at the top of the list, or
   slide in from the top edge? It grows in place in [the lists and
   feedback
   film](design/visual/components/motion/lists-and-feedback.html).
   **Proposed, needs approval:** It grows in place. That follows "what
   opens grows from what was touched" as closely as an arrival can, and
   the rows under it stay on screen and slide down. [motion]
35. When a count changes, does the number pop a little or only change?
   It pops in [the lists and feedback
   film](design/visual/components/motion/lists-and-feedback.html).
   **Proposed, needs approval:** It only changes, with the short fade.
   Only sheets and things that are pressed end with the overshoot, and a
   count is neither. The film shows the pop, so the film changes when
   this is approved. [motion]
36. Do the small movements get tokens of their own: the time between
   things that arrive one after another, the distance of a nudge or a
   shake, and the hold before a sheet's content fades in? They are
   worked out from the timing and spacing tokens for now. **Proposed,
   needs approval:** Not yet. They stay worked out from the timing and
   spacing tokens until real screens show which values are needed, as
   the tokens document says of every first value. [motion]

### Tokens and components

37. What does a slider look like: a thin track with a round knob, a
   thick track that fills, or a thin track with its steps marked? The
   three are on [the slider
   page](design/visual/components/core/slider.html); the page uses the
   first. **Proposed, needs approval:** The thin track with a round
   knob. It matches the toggle's knob and the thin tracks already drawn,
   and it is exact at both densities. Where a setting has a few fixed
   levels, such as wake word sensitivity, its steps are marked on the
   same track. This one is a matter of taste more than of rules.
   [components]
38. Is there also a square checkbox for choosing several things in
   settings, or is the round tick the only one, or does each option get
   a toggle? See [the checkbox
   page](design/visual/components/core/checkbox.html). **Proposed, needs
   approval:** Yes, a square tick for choosing several things in
   settings, and the round tick stays for marking an item as done. A
   round tick beside a round radio cannot be told apart, and the shape
   says whether one or several can be chosen. [components]
39. How is the chosen accent swatch marked: a ring in the text colour, a
   ring in its own accent, or a small tick? See [the swatch
   page](design/visual/components/core/swatch.html). **Proposed, needs
   approval:** A ring in the text colour. It shows on every swatch; a
   ring in the swatch's own accent hardly shows on its own colour, and
   would look like the focus ring. [components]
40. How is the swatch for an own colour drawn: a plus, or a ring of
   hues? See [the swatch
   page](design/visual/components/core/swatch.html). **Proposed, needs
   approval:** A plus. It is quiet beside the seven swatches, and a ring
   of hues would be the loudest thing in the row. [components]
41. Is a link underlined in the text colour, or in the accent at a
   heavier weight? The mockups draw both. See [the link
   page](design/visual/components/core/link.html). **Proposed, needs
   approval:** Underlined, in the text colour. A coloured word never
   sits straight on glass, so an accent link would need a solid ground
   wherever it is on glass, and one look for every link is simpler.
   [components]
42. Is the back link plain text with an arrow, a small pill with a
   ground, or an arrow alone in the accent? The mockups draw all three.
   See [the link page](design/visual/components/core/link.html).
   **Proposed, needs approval:** Plain text with an arrow. Controls are
   not pill-shaped, and an arrow alone has no name and is a small target
   for a finger. [components]
43. Does a menu have thin lines between its items, as on the phone's
   mockup, or none, as on the desktop's? See [the menu
   page](design/visual/components/core/menu.html). **Proposed, needs
   approval:** None. Groups are set apart by a divider. A menu is short,
   and lines between every item make it busier without making it
   clearer. [components]
44. On a phone, does a select open as a menu under its field, or as a
   sheet from the foot of the screen? See [the select
   page](design/visual/components/core/select.html). **Proposed, needs
   approval:** A menu under its field, as everywhere else. A design
   choice is made for every client at once, and nothing in a phone
   prevents it. A long list scrolls inside the menu. [components]
45. How does a value that can be read and copied but not changed look: a
   dashed outline, plain text, or a solid ground? See [the text field
   page](design/visual/components/core/field.html). **Proposed, needs
   approval:** Plain text, with no ground and no outline, and a small
   copy button where copying helps. A ground or an outline says that
   something can be typed. The page uses the dashed outline, so the page
   changes when this is approved. [components]
46. How does a muted microphone look: a pressed button with a slash and
   the word Muted, an accent fill with the word Unmute, or a slash in
   the danger colour? See [the round button
   page](design/visual/components/core/round-button.html). **Proposed,
   needs approval:** A pressed button with the slashed microphone and
   the word Muted. An accent fill means that something good is switched
   on, and the danger colour is kept for End. [components]
47. How are the dots of a set-up drawn: done, now and to come; only the
   step now drawn long; or only the step now in the accent? The mockups
   draw all three. See [the progress
   page](design/visual/components/core/progress.html). **Proposed, needs
   approval:** Done, now and to come. It says the most: how far the
   set-up is and how much is left. [components]
48. Does a banner have a line in the colour of its kind under it, as on
   the phone's mockup, or only its dot, as on the tablet's and the
   desktop's? See [the banner
   page](design/visual/components/core/banner.html). **Proposed, needs
   approval:** With the line. The dot alone is small, and the line lets
   the kind of a banner be seen from across a room. [components]
49. Does a person's chip draw its own small ring, or hold the smallest
   avatar and grow to fit it? See [the chip
   page](design/visual/components/core/chip.html). **Proposed, needs
   approval:** The chip draws its own ring. The smallest avatar does not
   fit a compact chip without making the chip taller than its
   neighbours. [components]
50. Does a photo in an avatar have a gap between it and the ring, as on
   the phone's mockup, or none, as in the account switch? See [the
   avatar page](design/visual/components/core/avatar.html). **Proposed,
   needs approval:** With a gap. It keeps the ring apart from a photo of
   a similar colour, and it matches the initial, which already sits on a
   ground inside the ring. [components]
51. Are these new tokens agreed: a small control of 32 (24 when
   compact), a large control of 52 (40), and a small icon of 18 (14)?
   They are used on [the button
   page](design/visual/components/core/button.html) and by most
   components. **Proposed, needs approval:** Yes. They follow the steps
   of the existing scale and are already used by most components.
   [components]
52. Do the sizes that the components had to work out become tokens as
   drawn: the toggle, the slider's track and knob, the swatch, the
   avatars of 24, 32, 44 and 64, the large round button of 76 (64 when
   compact), the least width of a menu of 200, and the half second
   before the waiting line shows? Each page lists its own under
   Measures. **Proposed, needs approval:** Yes, as tokens named after
   their component, with the values as drawn, to be tuned on real
   screens. A component may not hold a size of its own. [components]
53. Are the three sizes of the chat's text 13, 15 and 17 (12, 13 and 15
   when compact)? See [the bubble
   page](design/visual/components/core/bubble.html). **Proposed, needs
   approval:** Yes. They are the sizes the type scale already has for a
   label, for body text and for a heading, so no new size is added.
   [components]
54. Is the Talk button of the voice page a pill with a word, as in its
   mockup, or a round button with a microphone, as on [the round button
   page](design/visual/components/core/round-button.html)? **Proposed,
   needs approval:** A pill with the word, as in the agreed mockup. It
   is the one large action a guest sees, and a word is clearer than a
   microphone alone. It is added to the round button page as its one
   wide form. [components]
55. Over a photo, does the word under a round button get a small glass
   ground so that it can be read? It is drawn that way on [the round
   button page](design/visual/components/core/round-button.html).
   **Proposed, needs approval:** Yes. A bare word on a photo cannot be
   relied on to be readable, and this is the same rule that keeps a
   coloured word off glass. [components]
56. Does a choice drawn as a card show a radio as well as its outline,
   so that the choice is not shown by colour alone? It is drawn that way
   on [the radio page](design/visual/components/core/radio.html).
   **Proposed, needs approval:** Yes. A choice must not be shown by
   colour alone. [components]
57. Does a password field show and hide its value with the words Show
   and Hide, or with an eye icon? It is drawn with the words on [the
   text field page](design/visual/components/core/field.html).
   **Proposed, needs approval:** With an eye icon that has a spoken
   name. An icon keeps its width in every language. The page uses the
   words, and the icon set has no eye yet, so both change when this is
   approved. [components]
58. Does the knob of a toggle widen a little while it is pressed? It is
   drawn that way on [the toggle
   page](design/visual/components/core/toggle.html). **Proposed, needs
   approval:** Yes. It is the toggle's form of a button that gives under
   a press. [components]
59. Are the mockups drawn again from the component library once it is
   approved, so that the first example components can go? **Proposed,
   needs approval:** No. The mockups stay as the agreed layouts. The
   screens of the third level are drawn from the library and take their
   place, and the first example components go then. [components]

### Assistant visuals

60. Where the character is shown as a small head today, such as in a
   list row or in the header of the folded call, is that the character
   far away, or a picture of it apart from the room? [assistant visuals]
61. With reduced motion, how does the character get from one place to
   another without walking? [assistant visuals]
62. How much power does a three-dimensional figure use on an old tablet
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


### To research

An agent does this work and the owner agrees to the outcome.

73. Before the name is used in public: a search of the trade mark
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
