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
the owner. The items below come from the start of the composed level of
the component library: five readings, and suggested answers that each
wait for approval.

1. Reading: batches of four means four components per review round, with
   their questions asked four at a time. (from 6. Visual design)
   [components]
2. Reading: where a client cannot blur what is behind a sheet, it shows
   the dim layer without the blur. (from 6. Visual design) [components]
3. Reading: the snoozed line names the kind of the notification in one
   word, taken from its source (Reminder, Email, Question, List), and the
   time in the person's own clock format. (from 6. Visual design)
   [components]
4. Reading: the owner wrote the timer's buttons as "Running: pause, +1
   minute, cancel; Paused: resume, +1 minute, cancel; Ringing: stop, +1
   minute, restart; of course capitalised the first character of the
   words." The reading: the button reads "+1 minute" with the plus sign,
   not "Add 1 minute"; Cancel and Restart are quiet buttons, and Restart
   starts the timer again at its full time. (from 6. Visual design)
   [components]
5. Reading: the owner answered the question whether a heading carries
   the dot of a change with "B: but also if there is a setting group that
   expands, it should have a dot." The reading: "a setting group that
   expands" means any part that hides a changed setting until it is
   opened: a folded group, and a row that leads to a page with the change
   inside. Each carries the dot after its name. (from 6. Visual design)
   [components]
6. Should the desktop launcher use the round chat bar with a send
   button?
   Suggested answer: Yes, in its compact form. (from 6. Visual design)
   [visual desktop]
7. Does the stage of the household tablet have the captions button, and
   where is it?
   Suggested answer: Yes, since the household has the same controls, at
   the top right of the figure's side. (from 6. Visual design) [visual
   tablet] [components]
8. Does the stage column have a heading?
   Suggested answer: No. “Say something” is shown as a quiet empty line.
   (from 6. Visual design) [components]
9. Is a table for logs needed at all? Requests and the audit log are
   drawn as rows, and the Summoning and Admin access logs are not drawn.
   Suggested answer: No table for now. (from 6. Visual design) [visual
   admin panel]
10. Does the colour wheel show hex values?
   Suggested answer: No. It shows swatches with names and no hex values,
   in line with “no field to type”. (from 6. Visual design) [components]
11. Are there names under the swatches of the accent picker?
   Suggested answer: Yes. (from 6. Visual design) [components]
12. In the accent picker, is “Follow the household” a radio choice or a
   chip?
   Suggested answer: A radio choice. (from 6. Visual design)
   [components]
13. In the set-up, is a step glass or plain, and does Continue sit
   inside the pane or under it?
   Suggested answer: A glass pane with Continue inside it, and a compact
   form in the admin panel. (from 6. Visual design) [components]
14. Are the account switch, the “Not Alex?” menu and the person and
   device pickers of A2UI one component, the person picker?
   Suggested answer: Yes, in two forms: a row of photos, and a menu.
   (from 6. Visual design) [components]
15. How large is the character in a card?
   Suggested answer: The whole figure is about 36 high, and about 29
   when the card is compact. (from 6. Visual design) [components]
16. What ground does a card have inside a glass column?
   Suggested answer: The ground of a control with a hairline, not glass
   on glass. (from 6. Visual design) [components]
17. How does a card sit inline in a chat?
   Suggested answer: On a plain surface, at most 80% of the width, like
   a bubble. (from 6. Visual design) [components]
18. Does the large card carry a soft tint of the accent?
   Suggested answer: Yes, over the backdrop. In a glass column it has
   the column's plain ground. (from 6. Visual design) [components]
19. How large is the number of a large timer?
   Suggested answer: The display size, 34. (from 6. Visual design)
   [components]
20. How strong is the outline a lifted card leaves?
   Suggested answer: A little stronger than a hairline, since the dim
   layer lies over it. Still faint, especially in dark. (from 6. Visual
   design) [components]
21. How wide is a sheet?
   Suggested answer: A card sheet at most 384, a form sheet at most 448,
   and the leave sheet at most 320. On a narrow screen it keeps 12 from
   both edges. (from 6. Visual design) [components]
22. Does the lower sheet with a grab handle also have an X?
   Suggested answer: Yes, both. (from 6. Visual design) [components]
23. What is a sheet where glass cannot be blurred?
   Suggested answer: Solid, not see-through, because rows showing
   through clash with its text. (from 6. Visual design) [components]
24. How high above the bottom does a sheet sit during a call?
   Suggested answer: Above the call buttons, about 112 from the bottom,
   set by the screen. (from 6. Visual design) [components]
25. How high can the lower sheet grow?
   Suggested answer: At most 85% of the screen, then it scrolls inside.
   (from 6. Visual design) [components]
26. Does a touch outside the leave sheet, Esc or a swipe down mean Stay?
   Suggested answer: Yes. (from 6. Visual design) [components]
27. How does a page make room for the save bar?
   Suggested answer: The bar takes no room when hidden. While it is
   shown, the page gets room at its foot as high as the bar, so the last
   setting can scroll clear of it. (from 6. Visual design) [components]
28. What does the save bar say while home cannot be reached?
   Suggested answer: The count, with a second line “Save keeps them on
   this device”. After Save the bar goes, and each changed setting
   carries the “Waiting to send” mark. (from 6. Visual design)
   [components]
29. What happens to Discard while saving?
   Suggested answer: It is dimmed, and the count stays until saving is
   done. (from 6. Visual design) [components]
30. What sits at the end of the top bar when a person has drilled in?
   Suggested answer: One small quiet action such as Edit. When there is
   also a count of waiting changes, the count wins and the action moves
   into the page. (from 6. Visual design) [components]
31. Where does the wait line sit on a narrow screen?
   Suggested answer: Under the pill, as wide as the pill less 20 at each
   side. (from 6. Visual design) [components]
32. Does the banner push the content down or lie over it?
   Suggested answer: It pushes the content down. (from 6. Visual design)
   [components]
33. The avatar and the back link in the top bar are 32 high, under the 44
   of a touch control. Is that right?
   Suggested answer: 32 drawn, with the whole end of the bar as the
   touch area. That last half is the lead's suggestion and was not on
   the drawing. (from 6. Visual design) [components]
34. Is the tab bar thick or thin glass?
   Suggested answer: Thick, as in the phone mockup. The save bar above
   it is thin. (from 6. Visual design) [components]
35. Is the tab bar bright or dimmed while it is being changed?
   Suggested answer: Bright, above the dim layer, so the slots can be
   seen and touched. (from 6. Visual design) [components]
36. What if an area has a count and also a dot?
   Suggested answer: Each button shows its own mark. A count replaces a
   dot on the same button. (from 6. Visual design) [components]
37. How long may the name of an area be on the tab bar?
   Suggested answer: One line, cut with dots. (from 6. Visual design)
   [components]
38. How far is the tab bar from the edges?
   Suggested answer: 8 at the sides and 12 under it. The bar is 62 high.
   (from 6. Visual design) [components]
39. Does a narrow screen keep the icon box, avatar or character of the
   page head?
   Suggested answer: No. (from 6. Visual design) [components]
40. How large is the title of a page?
   Suggested answer: 34 when roomy, 22 when compact. (from 6. Visual
   design) [components]
41. How large is what stands in front of the title of a page?
   Suggested answer: 44. (from 6. Visual design) [components]
42. How are “Follows the household” and “Later” shown on a setting?
   Suggested answer: A small chip after the name, the first with a house
   icon. (from 6. Visual design) [components]
43. When does a settings group lay its fields in two columns?
   Suggested answer: Only a group that asks for it, and only while it is
   520 wide or more. Toggles, sliders and rows that drill in always take
   the full width. (from 6. Visual design) [components]
44. What ground does a settings group have inside glass?
   Suggested answer: The ground of a control, with its fields on the
   solid glass ground. (from 6. Visual design) [components]
45. What does the all-areas sheet do while the tab bar is being changed?
   Suggested answer: Done and no X while changing the bar. A touch on
   the dimmed area closes the sheet while browsing and does nothing
   while changing. (from 6. Visual design) [components]
46. What happens when an area is put in a slot of the tab bar?
   Suggested answer: The old area loses its accent ground at once and
   the new one gains it. (from 6. Visual design) [components]
47. Is the wait line shown while home cannot be reached?
   Suggested answer: No, the banner replaces it. (from 6. Visual design)
   [components]
48. How does a conversation say that home cannot be reached, when the
   banner already does?
   Suggested answer: One line in the danger colour after the last bubble,
   “Juno cannot reach home right now.”, with the chat bar off. (from 6.
   Visual design) [components]
49. Does the household tablet show the count of waiting changes?
   Suggested answer: No, only the banner. (from 6. Visual design)
   [components]
50. What do empty places say?
   Suggested answer: One short sentence each, such as “No timers yet.”
   (from 6. Visual design) [components]
51. How is the chosen row of the list column shown?
   Suggested answer: The chosen row keeps its word in the text colour.
   (from 6. Visual design) [components]
52. Are the list column and the page plain, not glass?
   Suggested answer: Yes, plain. (from 6. Visual design) [components]
53. How wide is the side bar?
   Suggested answer: 240 when roomy and 216 when compact. The rail of
   icons is 64 and 56. An item is as high as a control. (from 6. Visual
   design) [components]
54. What does the search do in the rail of icons?
   Suggested answer: It is an icon. A touch opens the full side bar with
   the search field in focus. (from 6. Visual design) [components]
55. What is shown of the person at the foot of the side bar?
   Suggested answer: The avatar, name and role in the admin panel. In
   the app only the avatar and name. (from 6. Visual design)
   [components]
56. Does a locked item of the list column open?
   Suggested answer: Yes, with a small lock at its end. Its page can be
   read but not changed. (from 6. Visual design) [components]
57. How wide is the list column?
   Suggested answer: 272 when roomy and 248 when compact. (from 6.
   Visual design) [components]
58. In the side bar of a personal device, the four areas a person pins
   are marked with a pencil, but no mockup draws it. How does editing
   them work there?
   Suggested answer: The pencil turns into Done and each of the four
   gets a number, like the slots of the tab bar. A touch on one chooses
   it, and a touch on an area under All areas puts it there. (from 6.
   Visual design) [components]


59. How does a card at the top right show that it needs an answer?
   Suggested answer: A small warning-coloured chip “Needs an answer”
   where the time would be. The card stays on screen. (from 6. Visual
   design) [components]
60. What does an expired notification look like?
   Suggested answer: A chip “Expired” and the whole card dimmed. (from
   6. Visual design) [components]
61. How large is a notification card?
   Suggested answer: 340 wide and 72 high, 68 when compact, 8 apart. The
   edges of the deck are 12 apart. (from 6. Visual design) [components]
62. How is a new notification marked in the Overview on a narrow screen?
   Suggested answer: A chip “New” at the end of its row, on a soft
   accent ground. (from 6. Visual design) [components]
63. What ground do the items of Notifications have?
   Suggested answer: Plain cards on the page on a wide screen, glass
   cards over the backdrop on a narrow one. (from 6. Visual design)
   [components]
64. How wide is the list of Notifications on a wide screen?
   Suggested answer: At most 640, at the left of the page. (from 6.
   Visual design) [components]
65. What does Notifications say when it is empty?
   Suggested answer: “You are all caught up, and nothing is running.” An
   empty section says “Nothing needs you right now.” (from 6. Visual
   design) [components]
66. How are the days of Settled named?
   Suggested answer: Today, Yesterday, then the date, such as “Friday 27
   November”. (from 6. Visual design) [components]
67. How does a person move a notification by hand?
   Suggested answer: A menu on the row (held, or right-clicked): Snooze
   until later, Mark as settled, Move to..., which lists the three
   sections. (from 6. Visual design) [components]
68. How is a refused change shown in Notifications?
   Suggested answer: A large card in Needs attention: “Milk was not
   changed. Sam changed it first, so Sam's value stands.”, with the two
   values “Yours” and “Stands” side by side and the buttons “Keep Sam's”
   and “Use mine”. (from 6. Visual design) [components]
69. What does the head of Notifications on a wide screen hold besides
   the title and the chip that counts what needs the person?
   Suggested answer: A bell in front of the title, and the sentence
   “Questions, reminders and what is running.” (from 6. Visual design)
   [components]
70. Does the word typed to confirm a dangerous action have to match in capitals?
   Suggested answer: No, “reset” works. (from 6. Visual design)
   [components]
71. When does the field of a dangerous action say the word is wrong?
   Suggested answer: Only once a whole wrong word is typed. (from 6.
   Visual design) [components]
72. What does the danger button look like when it works?
   Suggested answer: Filled in the danger colour, and grey while it does
   not work yet. (The core danger button is coloured words only.) (from
   6. Visual design) [components]
73. May only one dangerous action be open at a time?
   Suggested answer: Yes. Opening another closes the first. (from 6.
   Visual design) [components]
74. What does the chat bar do while home cannot be reached?
   Suggested answer: The field and send are off, and the field says
   “Cannot reach home right now”. (from 6. Visual design) [components]
75. Does the chat bar have a microphone button that starts a call?
   Suggested answer: Yes, a small round button at the start of the bar,
   not in the accent. (from 6. Visual design) [components]
76. How does the chat bar's shape change when it grows past one line?
   Suggested answer: Its fully round ends become large round corners, and
   send stays at the foot. (from 6. Visual design) [components]
77. Does a conversation mark the days?
   Suggested answer: A small word between the bubbles for each day, Today
   included. (from 6. Visual design) [components]
78. How does a conversation show that the assistant listens?
   Suggested answer: A quiet ear icon and “Listening…” under the person's
   last bubble. (from 6. Visual design) [components]
79. How is a message shown that was not sent?
   Suggested answer: The bubble, the note “Not sent” and a small Try again
   button under it, at the person's side. (from 6. Visual design)
   [components]
80. How wide is a large card in a conversation?
   Suggested answer: The full width of the thread. (from 6. Visual design)
   [components]
81. What does an empty conversation say?
   Suggested answer: “Say something, or type below.” (from 6. Visual
   design) [components]
82. Does a long conversation fade at the top where it scrolls away?
   Suggested answer: Yes, over 20. (from 6. Visual design) [components]
83. How does the advanced mode show that a screen was composed and which
   tools were used?
   Suggested answer: A small line under the assistant's bubble: “Screen
   composed. Tools: timers, clock”. (from 6. Visual design) [components]
84. How wide is the stage column?
   Suggested answer: 30 percent of the stage, at least 320 and at most 400.
   (from 6. Visual design) [components]
85. How large is the text in the stage column on a tablet?
   Suggested answer: The small size. (from 6. Visual design) [components]
86. How much of the column may cards take?
   Suggested answer: At most 45 percent of its height, then they scroll.
   (from 6. Visual design) [components]
87. Where does the name of the recognised person show on the stage?
   Suggested answer: A small chip under the figure, with the name or
   “Guest”. (from 6. Visual design) [components]
88. Where does the call header sit on a wide screen?
   Suggested answer: At the top left of the stage, with the chip beside the
   name. On a narrow screen it is centred, with the chip under the state
   line. (from 6. Visual design) [components]
89. Does the call header have a ground?
   Suggested answer: A small glass ground only over a wallpaper, none over
   our own backdrop. (from 6. Visual design) [components]
90. Which colour has the dot of the state line?
   Suggested answer: The accent while listening, speaking, thinking and
   asking; grey while closing; the danger colour while muted. (from 6.
   Visual design) [components]
91. Which states show the time of the call?
   Suggested answer: Only Listening. (from 6. Visual design) [components]
92. How large is the call header on a tablet?
   Suggested answer: The name in the title size and the state line in the
   body size. (from 6. Visual design) [components]
93. Which size have the round buttons on each screen?
   Suggested answer: Regular on a phone and on the voice page, large on a
   tablet, small in the folded call. The captions button is the same
   size as the others on its screen. (from 6. Visual design)
   [components]
94. Which call buttons work while home cannot be reached?
   Suggested answer: Only Chat. Mute, End and Captions are off. (from 6.
   Visual design) [components]
95. How high is the folded call?
   Suggested answer: 62, with the whole figure 44 high and small Mute and
   End buttons. It takes the place of the top bar. (from 6. Visual
   design) [components]
96. What does the line of captions look like?
   Suggested answer: On a small glass ground between the figure and the
   buttons, at most 320 wide, the words of the moment in full strength
   and the words already said lighter. (from 6. Visual design)
   [components]


## 1. Now

None at the moment.

## 2. Next

None at the moment.

## 3. Later

### Data and settings

97. Sealed data and a password manager, after the first release: data
   only a person's own devices can read, with a recovery sheet and a
   recovery copy. The earlier answers on this are decisions 122 to 139.
   [vault]

### Identity and guests

98. What a restricted role for children may do, once it is added.
   [identity]

### Voice and the character

99. Long-term memory after the first release: what is kept, when it is
   forgotten, and how conversations are compacted. [assistants]

### Clients

100. The App Store's terms conflict with the GPL. How is the project's own
   iOS build published? To be worked out before iOS is built. [mobile]

### Described screens, tokens and the repository

101. Where the translations live, when a second language is added. English
   is the only language at first, so this is not worked out now: one
   folder at the root with a text direction for each language, or in each
   crate and app that uses them. [repository]
102. The build order of the parts. There is no roadmap yet; it is decided
   after the technical details are clear. [repository]
103. The layout of the repository as a monorepo of crates and applications,
   with the names of its folders. An agent proposes it when
   implementation starts, since the owner is not a Rust developer and
   wants guidance. [repository]
104. Which of the listed crates that could be published are published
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

105. Which database the server uses, and how search stays fast over years
   of history. The owner leans towards PostgreSQL, for being open source
   and for its extensions such as time series, unless there is a strong
   case for SQLite. Also whether following several logs is simple enough,
   checked together with the choice. [server], [data], [clipboard]
106. How the server program replaces itself and restarts safely, and how it
   is rolled back when a new version fails to start. [server]
107. How a vendor's command-line tool is installed and signed in to from
   the admin panel, including inside a container. [ai providers]
108. How the vault encrypts its secrets, so that control of the running
   server does not expose them, and where that key is kept. Kept small;
   if it slows the work, the first release relies on disk encryption.
   [vault]
109. Whether audio on the device's connection is fast enough, and whether
   JSON is fast enough for syncing large histories. To be measured when
   the first devices exist. [protocol]

### Identity and guests

110. Whether finding the server by mDNS works reliably from the Android and
   iOS apps, and on home networks that separate Wi-Fi clients.
   [pairing]

### Notifications and approvals

111. How notifications reach a phone when the app is closed. To compare:
   what works on Android without Google's push service, what iOS allows,
   and simply accepting Google's and Apple's push services with a small
   relay if one is needed. Include what happens when the connection is
   lost. [mobile]
112. Signing in with Google or Microsoft for email, after the first
   release: who registers the application with each company, and what
   Google's review of applications that read mail involves. [email]
113. Whether a notification can open the email in the person's own email
   application, on a phone and on a desktop. [email]

### Voice and the character

114. Which wake word detector to use, and whether a detection is confirmed
   by transcribing the same audio. Wake words are typed in freely, so the
   detector must accept any word. Finding the wake word in the transcript
   is the fallback, though transcripts can get the word wrong. Also:
   whether training a device per person, from several places in the room,
   improves detection. [wake word]
115. Which small local speech-to-text model and small local voice are the
   defaults, which better ones are suggested in set-up, and which of them
   have licences that allow selling hardware. [speech to text],
   [text to speech], [licensing]
116. Echo: how a device ignores its own voice while it speaks and still
   hears another voice, so that "stop" works. [voice]
117. How a desktop that listens always knows that it is being spoken to,
   and not a colleague or a call. [summoning]
118. How a reply tag is lined up with the moment in the speech where it
   stands. [reply tags]
119. Whether the nine expression tags are enough to animate the simple
   figure, or whether the character needs more, such as a look in a
   direction, a gesture or a walk. Behaviours such as a drum roll or a
   light bulb may instead follow from what happens, and not from a tag.
   Done with the thread on the character. [reply tags]

### Clients

120. How notifications, clipboard access, global hotkeys and window control
   work across Linux desktops on X11 and Wayland. The limits on Wayland
   are a known risk. It includes two things that Wayland keeps from an
   ordinary window: placing the stack of notification cards at the top
   right, and knowing which screen holds the pointer. [desktop]
121. How our own Wayland code reaches the window that Slint makes, to ask
   for the blur behind it, and whether it can be made to work in the
   renderers that have the blur. [desktop]
122. Whether the desktop of the owner's machine, from before COSMIC,
   supports the blur protocol at all. [desktop]
123. Whether an iPad can read the light in the room, as the dark setting
   needs. Without it, an iPad uses the hours. [household tablet]
124. Whether the shared Rust core can be compiled for the browser, so that
   a later voice page reuses the core and the components, as the admin
   panel already does with Rust and Leptos. Nothing has been checked. The
   alternative is a small page that only relays audio. [voice page]
125. How copied HTML is drawn with its formatting, safely, on each
   platform: a sandboxed frame in a browser, and whatever the Rust
   desktop client and the phone apps can use. [clipboard]
126. How the admin panel and the voice page get HTTPS that a browser
   trusts, for a non-technical person. To compare: certificates through
   Tailscale, a proxy domain per installation that the project provides,
   the person's own certificates, accepting the browser's warning at
   first, the server's own certificate authority, and any other way
   found. The proxy domain depends on the project's web address, which is
   not chosen. An AI assistant could also walk a person through the
   set-up. [networking]

### Described screens, tokens and the repository

127. How each AI provider produces A2UI screens, including through a
   command-line tool. [ai providers], [a2ui]
128. Whether any Rust implementation of A2UI exists, and whether the A2UI
   project would accept or list one. [a2ui]
129. Whether A2UI suits screens our own code defines locally, and what it
   costs in latency. [a2ui]
130. Whether Inter, JetBrains Mono and the Phosphor icon set come in a form
   that each of the four toolkits can bundle without conversion that
   their licences forbid. [design tokens]
131. Which licence our own icons, logo and sounds carry, and how the logo,
   as a mark of the product, sits with the GPLv3. [licensing]
132. Which of the services the system suggests have a referral programme,
   and on what terms. [licensing]
133. Can the development virtual machine run an Android emulator with sound
   and virtual machines inside it? Both need virtualisation inside a
   virtual machine. The Rust toolchain is not installed on it yet either.
   [repository]
134. Creating a crate against reusing one: per need, which existing crates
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

135. Which web address does the project use? heem.com, heem.app, heem.nl
   and heem.dev are taken. A prefix is likely, such as getheem.com. [visual identity], [repository]

### The glass

136. Can the launcher find out how bright the windows behind it are? This
   is to be looked into for after the first release. [glass]

### The colours


### Typography


### Shape, spacing and icons


### Motion and sound


### Tokens and components

137. Email, note, device picker, feedback preview and media player cards
   of A2UI have no design. They need previews approved before anyone
   builds them. What do they look like? [components], [a2ui]
138. In the image gallery, how is a picture removed or put in another
   order, how does the progress of an upload show, and what does an
   empty gallery show? [components]
139. In the accent picker, which words does the link for choosing your
   own colours use: “Make your own” or “Pick the two colours yourself”?
   [components]
140. Should the tablet's welcome step have the languages and the language
   chip? The admin panel design says the language is chosen on the
   welcome step, but the tablet mockup has none. [components], [visual
   tablet]
141. Should a bar over text be more solid where glass cannot be blurred?
   Drawn: the usual flat glass, through which the settings under the bar
   show faintly. [components]
142. What does a touch on the person's chip during a call offer? The tablet
   design says a wrong match is only reported. Two ways are drawn: a
   list of the other people and Guest to choose from, or one item “Carry
   on as a guest”. [components]

### Assistant visuals

143. Where the character is shown small, such as in a list row or in
   the header of the folded call, is that the character far away, or a
   picture of it apart from the room? [assistant visuals]
144. How does the character show that the microphone is muted? The owner
   does not want it to change colour. Ideas: a pose, such as looking
   around, or the figure going darker as if the lights went off.
   [assistant visuals]
145. With reduced motion, how does the character get from one place to
   another without walking? [assistant visuals]
146. How much power does a three-dimensional figure use on an old tablet
   that is on all day? No figures were found. [assistant visuals]
147. In which style are the full figures drawn, when they are redesigned
   later? Five styles are on the figure style board. [assistant visuals]
148. Does a figure have a mouth that moves when it talks, and arms? Both
   are ideas for the thread on the figures. [assistant visuals]
149. Is the figure of the first release a rendered three-dimensional one,
   or the flat one for now? [assistant visuals]
150. Who draws the figures, and how many are there in the first release?
   [assistant visuals]
151. How does a person give their own assistant a look: by choosing from
   a set of figures, by adjusting parts such as colour and clothing, or
   by supplying their own drawing? [assistant visuals]
152. How playful is the default household assistant: cute, friendly, or
   calm? [assistant visuals]
153. May a person bring their own figure, such as a character they like
   from elsewhere? The project cannot ship characters that belong to
   others. [assistant visuals]
154. From the research: which of the three routes above do the first
   figures take? [assistant visuals]

### The clients

155. How does the character look while home cannot be reached? This is
   for the thread on the character. [visual phone]
156. How does a person reach the settings of the voice page, which has no
   menu? [visual voice page]
157. What fills the last place of the idle tablet's shelf? The glance bar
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
