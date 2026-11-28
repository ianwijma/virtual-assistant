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
unless corrected. Earlier readings are confirmed by the owner. These are
new:

a. The technical design was brought in step with the visual design's
   decisions (213 to 462). Where a visual decision and an older technical
   decision disagreed, the visual one was taken as the newer.
   [technical]
b. The order inside a section of Notifications follows the latest of
   three decisions: what needs an answer first, then the newest. The two
   earlier ones, by importance and by kind then age, are taken as
   replaced. [notifications]
c. "The first change stands" is read as the first change to reach the
   server. [data]
d. A device says it can show an idle screen, as an added ability beside
   the agreed ones. [protocol]
e. A device's settings are kept in the log of the person who owns the
   device. [settings]
f. Feedback notifications go to every admin. [feedback]
g. A correction of a voice match is logged. [speaker identification]

## 1. Now

### Data and settings

1. Whether Undo is still offered when the thing has been changed again
   since. Recommended: only when the current value is still the one that
   change set. [server]
2. Whether "first" means the first change to reach the server, which is
   what the text assumes, or the first one made, when a device was out of
   reach while it was made. Recommended: the first to reach the server,
   since device clocks cannot be trusted. [data]
3. What happens to the rest of a batch of settings when one change in it
   is refused because someone else changed that setting first. Options:
   the others are applied and the refused one is reported; or none is
   applied. Recommended: the others are applied, since settings are
   separate. [settings]
4. What the language chosen on the welcome of a setup sets, and where it
   is kept: the language of the interface for the household, for a person
   or for a device, and whether it also sets the language of the default
   assistant, which selects its speech models and wake words. Recommended:
   it sets the interface language for the device, with the household's as
   the start, and on the first-run setup also the default assistant's
   language, since English is the only one at first. [settings]
5. Whether approvals, glance bars and settings travel in the agreed
   groups or in groups of their own. Options: approvals with
   Notifications, since they are items there; settings through Sync,
   since they are kept in the logs; glance bars as a group of their own.
   Recommended: those three choices. [protocol]
6. How an admin allows members to add pictures to the wallpapers: for the
   whole household, or for each gallery. Recommended: for each gallery.
   [wallpapers]
7. Who may remove a picture a member added. Recommended: the member and
   any admin. [wallpapers]
8. Whether a device can have more than one gallery, and which one wins
   when a device is assigned a gallery and all household devices are
   assigned another. Recommended: one gallery per device, and the one
   assigned to the device wins, as with other settings. [wallpapers]

### Identity and guests

9. What an admin may change on another person's page, apart from the
   role: their name, photo, accent and device settings. Recommended: the
   name, role and devices, and not the photo or accent. [identity]
10. How household devices get a person's name, photo and accent, which
   they show, while they follow only the household log. Recommended: that
   small public part of a person's profile is kept in the household log,
   and the rest of the person's data stays in theirs. [identity]
11. Whether guests are allowed at first, for the household and for a new
   household device. Recommended: allowed, since the default assistant
   starts as a guest assistant. [identity]
12. Whether a guest may change any setting by voice, apart from the
   comfort settings that anyone at a tablet may change by touch.
   Recommended: no. [settings]
13. Whether an assistant that is not a guest assistant carries on with an
   unrecognised voice as a guest when guests are allowed on the device
   and in the household, or still refuses, since "guest" is a setting of
   the assistant. Recommended: carry on only when the assistant is a
   guest assistant and guests are allowed, so that both switches count.
   [summoning]
14. Who may be chosen in the chip, and what a correction allows. Anyone at
   the tablet can touch it, so choosing another person gives that
   person's permissions to whoever touched it. Options: any person of the
   household; only people the device has recognised or can see; or a
   correction that only moves to Guest or back and cannot raise the
   permissions. Recommended: allow any member, as everything sensitive
   needs more than a voice already, and log every correction.
   [speaker identification]
15. Whether a correction is used to improve recognition, such as by adding
   the utterance to that person's voiceprint, which touches the rule that
   voice data is only what a person recorded themselves. Recommended: not
   used for now; it is only logged. [speaker identification]
16. Whether a household allows any browser to reach its guest assistant at
   first, or the voice page must be set up until an admin allows it.
   Recommended: off at first, so that a page is set up before it is used.
   [pairing]

### Notifications and approvals

17. Who may approve what. For example, whether only the person the
   assistant is working for may approve, whether an admin may approve for
   a household assistant, and whether someone else at a household device
   may. Recommended: the person the request is for, and an admin for
   household things; nobody else. [approvals]
18. After how long an unanswered approval counts as No, if it ever does.
   An approval that stays until answered and one that counts as No after
   a time are two different rules. Recommended: it stays until answered,
   since an unanswered one stays in Notifications; a time to count as No
   is then a limit the owner sets. [approvals]
19. Whether "seen" is kept per person or per device. Per person means that
   seeing an item on the phone clears the dot on the desktop; per device
   means each device keeps its own. Recommended: per person, since the
   state of an item is shared between a person's devices.
   [notifications]
20. Where the choice of a notification's main action is kept: for the
   person, or for each device. Recommended: for the person, with the rest
   of their settings. [notifications]

### Voice and the character

21. What the first release offers to a tablet too old for the app, and to
   a guest who has only a browser, since the voice page comes after the
   first release. Options: accept the gap and say so; a typed chat in the
   browser as a smaller first piece; or bring the voice page forward.
   Recommended: accept the gap for the first release. [voice]

### Clients

22. Whether the count of how often an action is used is kept on the
   device, or follows the person to their other devices. Recommended: on
   the device, like the shortcuts, since it needs no sync and each
   computer is used differently. [desktop]
23. Where an admin changes the settings of a household tablet that are not
   comfort settings, and how they show at the tablet that they are an
   admin. A voice match is a convenience, not security. Options: the
   admin signs in on the tablet; or the rest is changed only in the admin
   panel and the tablet's own settings hold the comfort settings only.
   Recommended: the admin panel only, since the tablet has no sign-in of
   its own. [household tablet]
24. Whether a glance-bar pin is set for the household or for each device.
   A pin for each device lets the kitchen tablet pin the shopping list.
   Recommended: for each device, with a household default.
   [glance bars]
25. Whether a household tablet shows facts that belong to one person, such
   as that person's reminder, and under which of the rules for what a
   household device may say. Recommended: household things only.
   [glance bars], [notifications]

## 2. Next

### Data and settings

26. Whether the time before a conversation closes can also be set per
   device, as the design leaves possible. Recommended: yes. It is the
   same household-with-a-device-override rule as the card time.
   [settings]
27. Whether a person's second device starts with the four areas of their
   first, or with the defaults. Recommended: the defaults. [settings]
28. Whether resetting a device also removes it from the server, or leaves
   its record so that it can be set up again. Recommended: the reset asks
   the server to remove it. [settings]
29. Where a refused change that waited is shown to the person once the
   device reconnects. [data]
30. Whether the server cuts a wallpaper picture to a fixed shape or each
   device crops it to its own screen. Recommended: the server keeps one
   scaled-down copy and each device crops it, since tablets differ.
   [wallpapers]

### Identity and guests

31. Where the list of accounts on a shared computer comes from: the people
   of the household's server, the computer's own users, or a list made on
   the computer; whether it may also offer people who have not signed in
   on it; and where the passcode is kept. Recommended: the accounts
   signed in on that computer, from the people of the server so that a
   photo and an accent are already there; the passcode chosen on that
   computer and kept there as a hash, never sent to the server.
   [identity]
32. Whether a device's kind can change after it was set up. Recommended:
   no, it is set up again. [identity]
33. Where a household device's wait for approval fits in the five steps of
   pairing: at the sign-in step, or after the last pane. Recommended:
   after the last pane, so that the admin sees the name and the room when
   they approve. [pairing]
34. Whether a browser's storage is a good enough place for a voice page's
   credential, since clearing the browser's data signs the page out.
   [pairing]
35. Whether closing a conversation on a household device also ends its
   memory, or the assistant still remembers it until the pause of two
   minutes has passed, so that the next wake word carries on.
   Recommended: closing ends the conversation, so there is one meaning of
   "closed". [summoning]

### Notifications and approvals

36. How the order inside a section is settled. One rule says what needs an
   answer comes first and then the newest; another says importance;
   another says kind and then age. The design uses the first. Whether
   items also carry an importance, or the kind is only used to tell what
   needs an answer, is open. Recommended: no separate importance, the
   order is needs an answer first and then the newest, and kind only
   decides what needs an answer. [notifications]
37. Whether opening an item that needs no answer settles it, or it waits
   for an acknowledgement. Recommended: opening marks it seen only.
   [notifications]
38. What happens to a settled thing older than the time it is kept: it is
   erased, or it only leaves Notifications and stays in the history,
   which is kept forever by default. Recommended: it leaves Notifications
   and stays in the history, under the history's own limit.
   [notifications]
39. Whether a running timer, and a reminder that has not yet come due, are
   items in Notifications (a running timer under being worked on), or are
   shown only on the tablet's glance bars and in their own view.
   Recommended: a running timer under being worked on, and a ringing
   timer or alarm under needs attention until it is stopped; a reminder
   only when it is due. [timers]

### Voice and the character

40. Where the state of mute is held: on the device only, which stops
   sending audio, or also on the server as a state of the conversation,
   so that silence while muted does not close a conversation on a
   household device and every screen of the call shows it. Recommended:
   the device mutes and tells the server, which holds it as a state of
   the conversation. [assistants]
41. Which states and events the server sends to drive a character, beyond
   the state of the device, such as a tool running, a notification
   arriving, or a clause starting. The character thread names the
   behaviours it needs, and the answer follows from them. Recommended:
   send the state of the device and a few flags (muted, winding down, a
   notification arrived), and add events only when a behaviour needs
   them. [character]
42. Where the level of the sound comes from, for the sound wave, the
   mouth, the backdrop and the sign of the sound in a folded call.
   Options: the device measures what it plays and what its microphone
   hears; or the server measures the speech it makes and sends the level
   along with the audio. Recommended: the device measures, which costs no
   traffic and stays in step with what is heard. [character]
43. Where a character's assets are stored, how they reach a device and are
   kept there, how a device draws the character while home cannot be
   reached, and the size limit of a figure. This depends on the route
   chosen for the figures, and on whether a person may bring their own
   figure. Recommended: the server stores them with the assistant, a
   device fetches and keeps them, and the limit is set once the route is
   known. [character]
44. How the language and voice on the Speech page relate to the language
   and the voice each assistant has. Options: the page sets the household
   default and each assistant can differ; or the page edits the default
   assistant only. Recommended: the page sets the household default and
   the provider, and an assistant's own language and voice win.
   [speech to text]
45. Whether the wake word sensitivity is one setting for the household,
   one per assistant, or one per device, since the Speech page holds it.
   Recommended: one per device, because rooms differ, with a household
   default. [wake word]

### Clients

46. What "send to a device" does on the other device: puts the item on its
   clipboard, or shows it as an item in Notifications for the person to
   take. Recommended: put it on the clipboard history of that device and
   show a short notice. Whether a phone may write its clipboard this way
   is for research. [clipboard]
47. What "one more" is on a glance bar: the next alarm, a list count, or
   the most recent notification, and whether a person or an admin chooses
   the kind. Recommended: the next alarm, and then a list count.
   [glance bars]
48. Whether the server chooses the glance bars and sends them, or the
   tablet works them out from the data it already follows. Recommended:
   the server chooses and sends them as small items with the time they
   apply to, so that every tablet follows one rule. [glance bars]

### Described screens, tokens and the repository

49. Where the code lives that works out a token from the accent, since it
   must run on the server or on every client at run time as well as at
   build time. Options: one Rust function in a shared crate that the
   clients call, and that the generator calls too; or the server works
   out the tokens and sends them to the devices. Recommended: one shared
   crate, so every device agrees and works without the server. The native
   shells then reach it through the generated bindings. [design tokens]

## 3. Later

### Data and settings

50. Whether pictures of a wallpaper gallery change in order or at random.
   Recommended: in order, so that none is skipped. [wallpapers]
51. The limits on wallpaper pictures: their size, how many a gallery
   holds, and the storage they may take. [wallpapers]
52. Whether choosing an accent in the admin panel sends a preview to the
   real devices, or the panel only draws how it would look on each.
   Recommended: the panel draws it, and no message is needed.
   [protocol]
53. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]

### Identity and guests

54. What a restricted role for children may do, once it is added.
   [identity]
55. How long a pairing code lasts, how many tries it allows, whether it is
   six digits or six characters, and whether an invite code uses the same
   six boxes. [pairing]

### Notifications and approvals

56. Whether the sound setting that turns a timer's end sound off also
   silences a timer that is meant to ring until stopped. Recommended: an
   alarm and a timer that a person set always ring, and the setting only
   covers the other sounds. [timers]

### Clients

57. The App Store's terms conflict with the GPL. How is the project's own
   iOS build published? To be worked out before iOS is built. [mobile]

### Described screens, tokens and the repository

58. Where the token source, the generator and the bundled fonts, icons,
   sounds and logo live in the repository. Options: the existing
   `design/tokens/` folder for the source, with the generator as a crate
   under `crates/`, and the assets in a folder beside the tokens; or
   everything under one `design/` folder. Recommended: the source and
   assets under `design/`, the generator as a crate, since it is Rust
   code. [design tokens]
59. Whether the build checks that text on each accent, status colour and
   background has a contrast of at least 4.5 to 1. The values were
   checked by calculation once. Recommended: yes, as one of the few tests
   in CI. [design tokens]
60. Where the translations live: one folder at the root with a text
   direction for each language, or in each crate and app that uses them.
   Recommended: one folder, so that every client and the server share one
   set. [repository]
61. The build order of the parts. There is no roadmap yet; it is decided
   after the technical details are clear. [repository]
62. How the research threads are run after the merge: one thread that
   starts several others by area, each raising a pull request?
   [repository]

## 4. Proposals to review

A proposal is a section headed "Proposal" in a design file, written for
the owner to agree to or correct. None of those is waiting.

### Proposed answers

An agent has proposed an answer to the questions below. None of them is
decided: each question stays in the list above and in its design file
until the owner confirms. The numbers are those of this list as it
stands. The owner confirms by number, or says "all but" some. A
confirmed answer is written into the design and logged as a decision.

| # | Proposed answer | Why |
|---|---|---|
| 1 | Undo is offered only while the current value is still the one that change set. Otherwise it is refused, and the entry shows who changed it last and the current value | An Undo must never silently overwrite a later change |
| 2 | "First" is the first change to reach the server | The server is the one place that sees both, and a device's clock cannot be trusted |
| 3 | The other changes of the batch are applied, and the refused one is reported | Settings are separate from each other |
| 4 | On the first-run setup it sets the household's language: the start for the interface on every device, and the default assistant's language. On a later device's setup it sets that device's interface language only | A device may differ from the household, as with other settings; English is the only language at first |
| 5 | Approvals travel with Notifications and settings through Sync. Glance bars are a small group of their own | Approvals are items in Notifications, settings are kept in the logs, and glance bars are neither |
| 6 | Members are allowed to add pictures for each gallery | A household can keep one gallery closed |
| 7 | The member who added a picture, and any admin, may remove it | |
| 8 | A device shows one gallery. A gallery assigned to that device wins over one assigned to all household devices | The most specific wins, as with settings |
| 10 | A person's name, photo and accent are kept in the household log. The rest of their data stays in their own log | A household device follows only the household log, and must show these three |
| 11 | Guests are allowed at first, for the household and for a new household device | The default assistant already starts as a guest assistant |
| 12 | A guest changes no setting by voice | Only the comfort settings at a tablet, by touch, are open to anyone |
| 13 | Both switches count. An unrecognised voice carries on as a guest only when the assistant is a guest assistant and guests are allowed on the device and in the household. Any other assistant still gives the short refusal | This keeps decision 82 and decision 448 both true |
| 15 | A correction is not used to improve recognition. It is only logged | Voice data is only what a person recorded themselves |
| 16 | Off at first: a voice page is set up before use until an admin allows any browser | The safer start |
| 17 | The person the request is for approves it. An admin approves for household things. Nobody else does | |
| 19 | "Seen" is kept per person | An item's state is shared between a person's devices |
| 20 | The choice of a notification's main action is kept for the person | It goes with the rest of their settings |
| 21 | The gap is accepted: the first release has no way in for a tablet too old for the app or for a guest with only a browser, and the design says so | The owner moved the voice page for a smaller first release |
| 22 | The count of how often an action is used is kept on the device | It needs no sync, and each computer is used differently |
| 23 | In the admin panel only. The tablet's own settings hold the comfort settings | The tablet has no sign-in, and a voice match is not security |
| 24 | A glance-bar pin is set for each device, with no household default at first | The kitchen tablet pins the shopping list; a default can be added later |
| 25 | A household tablet's glance bars show household things only | The same rule as for what a household device may say |
| 26 | Yes, the time before a conversation closes can be set per device, over the server's value | The same rule as the card time |
| 27 | A person's second device starts with the default four areas | The four areas are per device |
| 28 | A reset asks the server to remove the device. If home cannot be reached, the record stays until an admin removes it | A device that is reset is set up again as new |
| 30 | The server keeps one scaled-down copy and each device crops it to its screen | Tablets differ in shape |
| 31 | The accounts are those signed in on that computer, taken from the people of the server. The passcode is chosen on that computer and kept there as a hash, never sent to the server | The photo and accent are already there, and the switch works while home is out of reach |
| 32 | A device's kind cannot change. The device is set up again | Personal and household devices follow different logs |
| 33 | A household device waits for approval after the last pane | The admin then sees its name and room when approving |
| 36 | There is no separate importance. The order is what needs an answer first, then the newest, and the kind only tells what needs an answer | The latest of the three decisions |
| 37 | Opening an item that needs no answer marks it seen only | Only answering, acknowledging or finishing settles it |
| 38 | A settled thing past its time leaves Notifications and stays in the history, under the history's own limit | Nothing is erased by a display setting |
| 40 | The device mutes and tells the server, which holds mute as a state of the conversation | Silence while muted must not close the conversation, and every screen of the call shows it |
| 42 | The device measures the level of the sound it plays and hears | No traffic, and it stays in step with what is heard |
| 44 | The Speech page sets the provider and the household's default language and voice. An assistant's own language and voice win | Language and voice are per assistant already |
| 45 | Wake word sensitivity is set per device, with a household default | Rooms differ |
| 46 | The item is put in the clipboard history of the other device, with a short notice. Writing a phone's clipboard stays a research question | |
| 48 | The server chooses the glance bars and sends them | One rule for every tablet, and the server keeps personal things from reaching a household device |
| 49 | One Rust function in a shared crate, called by the clients and by the generator | Every device agrees, and it works without the server |
| 50 | Gallery pictures change in order | None is skipped |
| 52 | The admin panel draws the preview itself. Nothing is sent to the real devices | The decision describes a preview in the panel |
| 56 | An alarm or a timer that a person set always rings. The sound setting covers the other sounds | A silent alarm fails at its one job |
| 58 | The token source and the assets live under `design/`. The generator is a crate under `crates/` | The generator is Rust code |
| 59 | Yes, the build checks the contrast of 4.5 to 1 | A small calculation that guards every later change of a colour |
| 60 | One folder at the root holds the translations, with a text direction for each language | Every client and the server share one set |

Left without a proposal, for the owner: 9, 14, 18, 29, 34, 35, 39, 41,
43, 47, 51, 53, 54, 55, 57, 61 and 62. The questions of part 5 need
research and those of part 6 a visual example or the character thread.

## 5. To research

These need investigation. An agent does the work
and writes the outcome into the design; the owner then agrees or
corrects it. They are grouped by area.

This work is done in separate threads, after the planning pull request is
merged. It is not started from the planning thread.

How the threads are run is not settled. The likely form: one thread
starts several others, by area. Each does its research, raises a pull request that updates the design, and puts
anything that needs the owner's answer into this list.

Research is kept as small as possible. It is done online, from
documentation and other projects. A small prototype is made only when a
question cannot be settled otherwise. The aim is a quick first working
product, not a complete study.

### Data and settings

63. Which database the server uses, and how search stays fast over years
   of history. The owner leans towards PostgreSQL, for being open source
   and for its extensions such as time series, unless there is a strong
   case for SQLite. Also whether following several logs is simple enough,
   checked together with the choice. [server], [data], [clipboard]
64. How the server program replaces itself and restarts safely, and how it
   is rolled back when a new version fails to start. [server]
65. How a vendor's command-line tool is installed and signed in to from
   the admin panel, including inside a container. [ai providers]
66. How the vault encrypts its secrets, so that control of the running
   server does not expose them, and where that key is kept. Kept small;
   if it slows the work, the first release relies on disk encryption.
   [vault]
67. Whether audio on the device's connection is fast enough, and whether
   JSON is fast enough for syncing large histories. To be measured when
   the first devices exist. [protocol]

### Identity and guests

68. Whether finding the server by mDNS works reliably from the Android and
   iOS apps, and on home networks that separate Wi-Fi clients.
   [pairing]

### Notifications and approvals

69. How notifications reach a phone when the app is closed. To compare:
   what works on Android without Google's push service, what iOS allows,
   and simply accepting Google's and Apple's push services with a small
   relay if one is needed. Include what happens when the connection is
   lost. [mobile]
70. Signing in with Google or Microsoft for email, after the first
   release: who registers the application with each company, and what
   Google's review of applications that read mail involves. [email]
71. Whether a notification can open the email in the person's own email
   application, on a phone and on a desktop. [email]

### Voice and the character

72. Which wake word detector to use, and whether a detection is confirmed
   by transcribing the same audio. Wake words are typed in freely, so the
   detector must accept any word. Finding the wake word in the transcript
   is the fallback, though transcripts can get the word wrong. Also:
   whether training a device per person, from several places in the room,
   improves detection. [wake word]
73. Which small local speech-to-text model and small local voice are the
   defaults, which better ones are suggested in set-up, and which of them
   have licences that allow selling hardware. [speech to text],
   [text to speech], [licensing]
74. Echo: how a device ignores its own voice while it speaks and still
   hears another voice, so that "stop" works. [voice]
75. How a desktop that listens always knows that it is being spoken to,
   and not a colleague or a call. [summoning]
76. How a reply tag is lined up with the moment in the speech where it
   stands. [reply tags]
77. Whether the nine expression tags are enough to animate the simple
   figure, or whether the character needs more, such as a look in a
   direction, a gesture or a walk. Behaviours such as a drum roll or a
   light bulb may instead follow from what happens, and not from a tag.
   Done with the thread on the character. [reply tags]

### Clients

78. How notifications, clipboard access, global hotkeys and window control
   work across Linux desktops on X11 and Wayland. The limits on Wayland
   are a known risk. It includes two things that Wayland keeps from an
   ordinary window: placing the stack of notification cards at the top
   right, and knowing which screen holds the pointer. [desktop]
79. How our own Wayland code reaches the window that Slint makes, to ask
   for the blur behind it, and whether it can be made to work in the
   renderers that have the blur. [desktop]
80. Whether the desktop of the owner's machine, from before COSMIC,
   supports the blur protocol at all. [desktop]
81. Whether an iPad can read the light in the room, as the dark setting
   needs. Without it, an iPad uses the hours. [household tablet]
82. Whether the shared Rust core can be compiled for the browser, so that
   a later voice page reuses the core and the components, as the admin
   panel already does with Rust and Leptos. Nothing has been checked. The
   alternative is a small page that only relays audio. [voice page]
83. How copied HTML is drawn with its formatting, safely, on each
   platform: a sandboxed frame in a browser, and whatever the Rust
   desktop client and the phone apps can use. [clipboard]
84. How the admin panel and the voice page get HTTPS that a browser
   trusts, for a non-technical person. To compare: certificates through
   Tailscale, a proxy domain per installation that the project provides,
   the person's own certificates, accepting the browser's warning at
   first, the server's own certificate authority, and any other way
   found. The proxy domain depends on the project's web address, which is
   not chosen. An AI assistant could also walk a person through the
   set-up. [networking]

### Described screens, tokens and the repository

85. How each AI provider produces A2UI screens, including through a
   command-line tool. [ai providers], [a2ui]
86. Whether any Rust implementation of A2UI exists, and whether the A2UI
   project would accept or list one. [a2ui]
87. Whether A2UI suits screens our own code defines locally, and what it
   costs in latency. [a2ui]
88. Whether Inter, JetBrains Mono and the Phosphor icon set come in a form
   that each of the four toolkits can bundle without conversion that
   their licences forbid. [design tokens]
89. Which licence our own icons, logo and sounds carry, and how the logo,
   as a mark of the product, sits with the GPLv3. [licensing]
90. Which of the services the system suggests have a referral programme,
   and on what terms. [licensing]
91. Can the development virtual machine run an Android emulator with sound
   and virtual machines inside it? Both need virtualisation inside a
   virtual machine. The Rust toolchain is not installed on it yet either.
   [repository]

## 6. Visual design

These are answered in the visual design thread. The candidates that
several of them refer to are on
[the direction board](design/visual/examples/direction-board.html), a page
to open in a browser. Each group is needed before its part is designed in
detail.

### The feel and the name

92. Which web address does the project use? heem.com, heem.app, heem.nl
   and heem.dev are taken. A prefix is likely, such as getheem.com. This
   is decided after the trade mark search. [visual identity], [repository]

### The glass

93. Can the launcher find out how bright the windows behind it are? This
   is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound


### Tokens and components


### Assistant visuals

94. Where the character is shown as a small head today, such as in a
   list row or in the header of the folded call, is that the character
   far away, or a picture of it apart from the room? [assistant visuals]
95. With reduced motion, how does the character get from one place to
   another without walking? [assistant visuals]
96. How much power does a three-dimensional figure use on an old tablet
   that is on all day? No figures were found. [assistant visuals]
97. In which style are the full figures drawn, when they are redesigned
   later? Five styles are on the figure style board. [assistant visuals]
98. Does a figure have a mouth that moves when it talks, and arms? Both
   are ideas for the thread on the figures. [assistant visuals]
99. Is the figure of the first release a rendered three-dimensional one,
   or the flat one for now? [assistant visuals]
100. Who draws the figures, and how many are there in the first release?
   [assistant visuals]
101. How does a person give their own assistant a look: by choosing from
   a set of figures, by adjusting parts such as colour and clothing, or
   by supplying their own drawing? [assistant visuals]
102. How playful is the default household assistant: cute, friendly, or
   calm? [assistant visuals]
103. May a person bring their own figure, such as a character they like
   from elsewhere? The project cannot ship characters that belong to
   others. [assistant visuals]
104. From the research: which of the three routes above do the first
   figures take? [assistant visuals]

### The clients

105. How does the character look while home cannot be reached? This is
   for the thread on the character. [visual phone]
106. How does a person reach the settings of the voice page, which has no
   menu? [visual voice page]

### The mockups


### To research

An agent does this work and the owner agrees to the outcome.

107. Before the name is used in public: a search of the trade mark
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
