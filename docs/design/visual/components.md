# Components

The shared components and how they behave. Part of
[the visual design](README.md).

Status: the core components, the 38 composed components and the four
cards of the A2UI catalog (email, note, feedback preview and media
player), with their small points, are approved by the owner. They are
drawn in
[the component library](components/README.md).

## Design

- **Every component is built from the [tokens](tokens.md) only.**
- **The eight icons the four card pages draw themselves are added to the
  icon library** ([icons.js](components/lib/icons.js)) when the icon set is
  built: paperclip, bug, lightbulb, play, pause, skip-back, skip-forward
  and video.
- **A component looks and behaves the same in every client.** One shared
  component library builds it for every client. The
  [A2UI catalog](../technical/a2ui.md) components are built from the same
  parts.
- **Our own feature screens, such as lists and timers, are described
  screens** built from catalogue components. The app's frame and its core
  screens are plain React. A very long list is a component of its own.
  See [A2UI](../technical/a2ui.md).
- **Glass is for components that float:** cards over a backdrop, bars,
  sheets and menus. Lists and other content are plain. See
  [glass](glass.md).
- **A card is a row by default.** A card is what an assistant or the
  system shows for one thing: a timer, a notification, a list, a question
  to approve. It is a compact row with an icon, two lines of text and one
  or two small buttons, and several are shown as a list, one under
  another. This is "Row cards" on
  [the card board](examples/card-board.html). A card does not draw the
  character: there is never more than one character on a screen, and the
  character on the screen reacts to what a card shows. See
  [A2UI](../technical/a2ui.md).
- **A card that was asked for shows large for a moment.** When a person
  asks for something, such as a timer, its card is shown larger for a
  short time and then returns to its small form. A card is small
  otherwise, on a tablet as well.
- **A touch on a card lifts it into a sheet.** The card rises out of its
  place into a larger glass card over the rest of the screen, which is
  dimmed, like a modal, and the sheet floats over the middle of the list
  (during a call it sits low, see below). It has an X at its top corner to
  close it. It has room for the whole content, such as every
  item of a list, and for larger buttons. The row it came from leaves a
  faint outline, so that it is clear where the sheet came from. This is
  "List of rows, sheet in the middle" on
  [the third card board](examples/card-board-3.html).
- **What is dimmed behind a sheet is the page colour laid over at 55
  percent, plus a blur of what is behind, strong enough that text behind
  it cannot be read.** This is "C" of question
  2 on [the first composed board](examples/composed-1-board.html). Where a client cannot blur what is behind a sheet, it
  shows the dim layer without the blur.
- **Every card sheet and form sheet has an X at its top corner.** The
  leave sheet has Stay instead. This is "A" of question 3 on
  [the first composed board](examples/composed-1-board.html).
- **During a call a sheet opens low on the screen, and everything behind
  it is dimmed, the figure included.** This is a mix of "A" and "B" of
  question 4 on [the first composed board](examples/composed-1-board.html).
- **A sheet closes in several ways:** its close button, a touch on the
  dimmed area around it, Esc on a keyboard and a swipe down on a touch
  screen.
- **A screen that an assistant composed looks like any other.** It has
  no mark. That a screen was composed is shown in the chat's history
  and in the request timeline of the admin panel. See
  [described screens](../technical/a2ui.md).
- **A card has one primary action and at most one other,** in the
  accent for the primary. A screen may show several cards, each with its
  own primary button, as the Overview does. Outside its cards, a page or
  a sheet has one primary action, in the accent. Other actions are quiet.
- **Focus is always visible,** as a ring in the accent, since the desktop
  is used with the keyboard.
- **Waiting, empty and out of reach are shown as quietly as possible,**
  the same way in every client:

| State | What is shown |
|---|---|
| Waiting for the server | A thin line in the accent under the top bar, shown only once the wait has lasted about half a second. What was last known stays on screen |
| Nothing in it | One sentence in secondary text where the content would be |
| Home cannot be reached | A banner under the top bar that says so, with the time of the saved copy, where there is one, and a button to try again. It wraps where it is narrow |

- **A changed setting is saved with a Save button.** A changed field
  carries a small dot in the accent. A bar at the bottom of the page
  says how many changes are not saved, with Discard and Save. The bar is
  frosted glass with large round corners, and floats inset from the
  page's edges at every width; on a narrow screen it sits above the tab
  bar. This is "B" of question 1 on [the first composed board](examples/composed-1-board.html). This holds
  in the admin panel, the desktop settings and the app. This is "A Save
  button" on [the saving board](examples/saving-board.html).
- **Leaving a page with unsaved changes asks first.** A small sheet
  titled "Save your changes?" has a sentence that names what changed, and
  stacked buttons: Save, Discard and Stay. This is "A" of question 6 on
  [the first composed board](examples/composed-1-board.html).
- **The count of changes will open a list of them,** each with its value
  before and after. This comes after the first designs, possibly before
  the first release.
- **The saved copy and "Waiting to send" belong to the clients that
  store data and sync:** the desktop client and the phone and tablet app.
  The admin panel stores no data in the browser, and shows that the
  server cannot be reached instead. See
  [admin panel](../technical/clients/web-admin.md).
- **What needs home looks as usual while home cannot be reached, in the
  desktop client and the phone and tablet app.** A
  change is kept on the device and marked "Waiting to send", and the top
  bar counts the changes that wait. A timer runs on the device and is
  sent when home is back. An assistant that is opened says in one line
  that it cannot reach home. This is "Usable, sent later" on
  [the offline actions board](examples/offline-actions-board.html).
- **When two people changed the same thing, the first change to reach
  the server stands.** The refusal is a card in Notifications under needs
  attention, with their own value and the one that stands. It is the same
  card when the change had waited and when it was sent at once. A save in
  the settings also says so on the page itself. The rest of a batch is
  still applied.
- **The app stays usable while home cannot be reached.** It works from
  its saved copy. What needs the server does not work, and the rest does.
  This is "As quiet as possible" on
  [the states board](examples/states-board.html). See
  [clients](../technical/clients/README.md).
- **Resetting an app or a device is in its settings, in a section of its
  own for dangerous actions.** This holds for every client, the voice
  page included.
- **A dangerous action asks in place. Its row grows into a section of its
  own that says what will happen, with a field in which the person types
  the name of the action, such as Reset, before the danger button works,
  and Keep to go back. There is no sheet.** It then acts at once and does
  not go through the Save bar. The one exception is
  [deleting a recorded voice](voice-enrolment.md#a-voice-that-is-recorded),
  which asks one question in a sheet, without a typed word.
- **At rest, dangerous actions are quiet rows with their titles in the
  danger colour,** under the heading "Dangerous actions" with the
  sentence "These cannot be undone." A touch on a row makes it grow in
  place into a section of its own with an edge in the danger colour. It
  says what will happen and has a field "Type Reset to confirm", Keep,
  and the danger button, which works only once the word is typed.
- **When changes that waited have been sent, their marks and the count go
  away.** A refused change is the one exception: it is in Notifications.
- **The chat's history shows that a screen was composed, and which tools
  were used, only in an advanced mode.** Its line names the tools, as
  drawn; the server sends their names to the device of a person who has
  the advanced mode on. It also shows on a household device while that
  device recognises the person's voice.
- **A sheet with unsaved input asks before it closes,** with the leave
  sheet: by a touch outside it, its X, Esc, a swipe down, the phone's back
  button, or a way to another area. Cancel drops the input at once. A
  chosen day or a switch counts as input too. A sheet that was not changed
  closes without a question. The one place that does this is the sheet
  itself, so a new sheet has it by itself.
- **A form sheet closes only once its input is saved.** When it is refused
  it stays open and says "This was not saved. What you typed is still
  here." After four seconds without an answer it says "No answer yet. What
  you typed is still here." and can be used again. A late yes still counts:
  until it comes nothing is sent twice, so no second timer or list is
  made.
- **The assistant's own window waits for the question too,** also with Alt
  and F4.
- **When the person signs out, an open sheet closes without a question,**
  and what was typed in it goes.
- **A change on another device never closes a sheet with unsaved input.**
  When the note itself was deleted, its sheet says "This note was deleted.
  Save makes a new note with your words." The new note is private when the
  old one was.
- **A card that was asked for stays large for 10 seconds.** The time is
  set for the household, and a device can differ. Its large form is the
  card grown large in place in its list or column, showing the content of
  its sheet. Nothing is dimmed and it is not modal. After the 10 seconds
  it folds back into a row. Which cards show large, and when the time
  runs, is in [A2UI](../technical/a2ui.md#our-catalog). This is "A" of question 5 on [the first composed board](examples/composed-1-board.html).
  A YouTube item in the media player is the exception: the card does not
  fold into a row while it plays, and closing the card stops it
  (decision 1526).
- **While a timer rings, Stop is the one primary button,** on its card
  and in its sheet, in every client. This is option A of question 4 on
  [the second composed board](examples/composed-2-board.html).
- **A timer has three buttons in each state.** Running: Pause, +1 minute
  and Cancel. Paused: Resume, +1 minute and Cancel. Ringing: Stop, +1
  minute and Restart. Cancel and Restart are quiet buttons, and Restart
  starts the timer again at its full time.
- **A change that waits to be sent carries a second line with a crossed
  cloud and the words "Waiting to send",** on rows and on settings alike.
  On a setting it takes the place of the setting's second line while it
  waits. This is option B of question 6 on
  [the second composed board](examples/composed-2-board.html). A waiting
  alarm shows the mark only, in place of its time.
- **In an open note the "Waiting to send" mark sits on a line of its own
  under the note's title bar.**
- **An empty checklist says "Nothing on this list yet."** in the empty
  item area above "Add an item".
- **The checklist's sheet ends with a row "Add an item".** It has no
  button under the list, and there is no "Clear ticked" for now.
- **The four cards of the catalog that had no design (email, note,
  feedback preview and media player) are drawn and approved.** They are
  the last four rows of the table below. The base components inside a
  card are still to come, in a thread of their own.
- **The composed level holds 37 components and the four cards of the
  catalog,** built from the core ones, with the four new cards of the A2UI
  catalog last (email, note, feedback preview and media player). The
  launcher window, the three-column settings layout, the
  stage, the call screen, the Overview and the tablet idle screen are
  whole screens of level 3, not composed components. They are in this
  order:

| Component | What it is |
|---|---|
| card | the closed row for one thing, in its large and plain forms |
| sheet | the glass sheet that opens over a screen |
| leave sheet | the Save, Discard or Stay question |
| save bar | the count of unsaved changes with Discard and Save |
| top bar | the glass bar with title, back link and waiting count |
| tab bar | the floating bar of four chosen areas and All |
| all-areas sheet | the lower sheet showing every area |
| side bar | the list of areas or settings destinations |
| list column | the second settings column, with an add button |
| page head | path, title and sentence above a page |
| settings group | a block of setting lines |
| danger section | the section for Reset and Remove |
| notification card | the card that appears at the top right |
| notification list | the hub with three sections of notifications |
| quiet states | the marks for waiting, empty and out of reach |
| call header | assistant name, state line and person chip |
| call controls | Mute, Chat, End and the captions button |
| call fold | the folded call header inside a chat |
| conversation | the chat thread with its bubbles |
| chat bar | the message field with its send button |
| stage column | the glass column beside the figure |
| idle shelf | the tablet's shelf of glance bars |
| set-up pane | one step of the first-run set-up |
| accent picker | choosing or making the accent colours |
| colour wheel | one ring with two handles for two colours |
| device preview | small drawings of the four devices in an accent |
| request timeline | the steps of a request drawn as bars |
| audit log | who changed what, with Undo |
| image gallery | a grid of pictures with an add tile |
| character card | a card showing the whole figure |
| launcher head | the search line with the row of area chips |
| launcher results | the grouped list of actions |
| launcher foot | the bottom bar with the person and key hints |
| action panel | more actions, each with its key |
| clipboard item | the clipboard preview, row and item sheet |
| person picker | people as photos in their rings |
| timeline | the day's stream with the Now mark |
| email card | a new email as a row and a sheet |
| note card | a note as a row and a sheet, with its edit view |
| feedback preview | a report as the issue will be, for the admin |
| media player | audio and video as a row and a sheet |

- **The composed components are built and shown four at a time,** four
  components per review round, with their questions asked four at a time. A
  batch is approved before the next is shown. All 37 are approved as drawn,
  and so are the four cards.
- **The base components an assistant may use in a card are the core
  components;** see [described screens](../technical/a2ui.md).

## The composed components

What is decided about each of the 38 composed components and the four
cards of the A2UI catalog. The general
rules above hold for all of them. Each is drawn on its page in
[the component library](components/README.md).

### Card

- **A card shows an icon, never the character,** as in
  [A2UI](../technical/a2ui.md). The approved page still draws the whole
  character in a card, about 36 high and about 29 when compact; the
  components thread redraws it with an icon.
- **Inside a glass column a card has the ground of a control with a
  hairline,** not glass on glass.
- **Inline in a chat a card sits on a plain surface,** at most 80% of the
  width, like a bubble.
- **The large card carries a soft tint of the accent over the backdrop.**
  In a glass column it has the column's plain ground.
- **The number of a large timer is the display size, 34.**
- **The outline a lifted card leaves is a little stronger than a
  hairline,** since the dim layer lies over it. It is still faint,
  especially in dark.

### Sheet

- **A card sheet is at most 384 wide, a form sheet at most 448,** and the
  leave sheet at most 320. On a narrow screen a sheet keeps 12 from both
  edges.
- **The lower sheet with a grab handle also has an X.**
- **Where glass cannot be blurred a sheet is solid,** not see-through,
  because rows showing through clash with its text.
- **During a call a sheet sits above the call buttons,** and on a phone
  above the tab bar too. How far from the bottom is set by the screen.
- **The lower sheet grows to at most 85% of the screen,** then it scrolls
  inside.

### Leave sheet

- **The leave sheet names up to two changes and counts the rest:** "Wake
  word, Night dimming and 2 more have changed."
- **Over a sheet, its first button has the word of that sheet's own main
  button,** such as Start, Create or Send invite, and does what that button
  does. When that button is off because something is missing, it goes back
  to the sheet.
- **A touch outside the leave sheet, Esc or a swipe down mean Stay.**

### Save bar

- **The bar takes no room when hidden.** While it is shown the page gets room
  at its foot as high as the bar, so the last setting can scroll clear of
  it.
- **While home cannot be reached the bar shows the count with a second line
  "Save keeps them on this device".** This holds for the desktop client and
  the phone and tablet app. In the admin panel a save needs the server's
  acknowledgement, and when the server cannot be reached the panel says so
  and keeps nothing. After Save the bar goes, and each
  changed setting carries the "Waiting to send" mark.
- **While saving, Discard is dimmed,** and the count stays until saving is
  done.

### Top bar

- **In the top bar the count of waiting changes is a chip.** At the root of
  an area it says "2 waiting"; drilled in it shows only the icon and the
  number.
- **On medium and wide screens there is no floating top bar.** The wait
  line, the banner and the count of waiting changes sit at the top of the
  page column, the count beside the page title. This is "A" of question 9
  on [the first composed board](examples/composed-1-board.html). In the
  Lists area with no lists, the count sits beside the title "Lists" of the
  list column.
- **On a narrow screen the title of the top bar is centred,** and the back
  link names the level above. This is "A" of question 10 on [the first composed board](examples/composed-1-board.html).
  A title that does not fit in the middle moves into the empty space at
  its right.
- **When a person has drilled in, the end of the top bar holds one small
  quiet action such as Edit.** When there is also a count of waiting
  changes, the count wins and the action moves into the page.
- **On a narrow screen the wait line sits under the pill,** as wide as the
  pill less 20 at each side.
- **The banner pushes the content down;** it does not lie over it.
- **A banner with news has its dot and line in the accent colour,** as for a
  new version of Heem.
- **A button that carries a risk is filled in the warning colour,** as
  "Upgrade anyway" is (decision 2648).
- **The avatar and the back link are 32 high,** and the whole end of the
  bar is the touch area.

### Tab bar

- **The tab bar's edit mode shows the four places as numbered slots with
  dashed edges,** and the chosen one with an accent edge.
- **The tab bar marks the open area without a ground.** Its icon and word
  are in the accent, with a short accent line under the word. The line
  moves to the newly opened area. This is "E" of [the tab bar highlight
  board](examples/tab-bar-on-board.html). The line stretches
  toward the new place, as in "B" of the film [Tab bar
  line](components/motion/tab-bar-line.html); the tokens are in
  [motion](motion.md).
- **The tab bar is thick glass,** as in the phone mockup. The save bar above
  it is thin.
- **While the tab bar is being changed it is bright,** above the dim layer,
  so the slots can be seen and touched.
- **An area with a count and a dot shows each mark on its own button.** A
  count replaces a dot on the same button.
- **The name of an area is one line,** cut with dots.
- **The tab bar is 8 from the sides and 12 from the bottom.** It is 62
  high.

### All-areas sheet

- **The all-areas sheet shows every area as a tile, in three columns on a
  narrow screen.** The four areas on the tab bar are marked by a soft
  accent ground on their icon box. The header has Edit and an X while the
  person is browsing.
- **While the tab bar is being changed the sheet shows Done and no X.** A
  touch on the dimmed area closes the sheet while browsing and does nothing
  while changing.
- **When an area is put in a slot of the tab bar** the old area loses its
  accent ground at once and the new one gains it.

### Side bar

- **The side bar is glass.** The chosen item has a soft ground, with its
  icon and word in the accent. The four pinned areas are not listed again
  under "All areas". The person is at its foot.
- **The side bar is 240 wide when roomy and 216 when compact.** The rail of
  icons is 64 and 56. An item is as high as a control.
- **Below 600 there is one column with the tab bar.** From 600 to 900 the
  side bar is a rail of icons and the page fills the rest. From 900 it is
  the full side bar and the page. This is "B" of question 3 on
  [the overview and timeline width board](examples/overview-timeline-width-board.html).
- **In the rail of icons the search is an icon.** A touch opens the full side
  bar with the search field in focus.
- **At the foot of the side bar the admin panel shows the avatar, name and
  role.** The app shows only the avatar and name.
- **The version stands at the very foot of every menu:** the side bar and
  its rail, the sheet of all areas on a phone, the settings and the side bar
  of their window, the launcher's foot after the person, the household
  tablet's settings, the tray icon's menu and the admin panel. It is one
  component, `VersionLine`: "Heem 0.0.1-rc.6". When the server runs another
  version, both are named and a hint says which one is behind, "Update the
  app" or "Update the server", in the warning colour. A rail shows only the
  app's numbers, in that colour when the two differ. The tray's menu names
  both and has no hint.
- **On a personal device the four pinned areas are edited in the side bar
  like the slots of the tab bar.** The pencil turns into Done and each of the
  four gets a number. A touch on one chooses it, and a touch on an area
  under All areas puts it there.

### List column

- **In the list column the group waiting for approval comes first.** An
  item shows its status as a coloured dot at its end, with the word first
  in its second line. The add button is a plain full-width button fixed at
  the foot. Before an item is chosen the page beside the list shows the
  destination's icon, its name and one sentence.
- **The chosen row of the list column keeps its word in the text colour.**
- **The list column and the page beside it are plain,** not glass.
- **A locked item of the list column opens,** with a small lock at its end.
  Its page can be read but not changed.
- **The list column is 272 wide when roomy and 248 when compact.**

### Page head

- **On a narrow screen the page head is the sentence alone,** since the
  title is in the top bar.
- **A narrow screen keeps no icon box, avatar or character in the page
  head.**
- **The title of a page is 34 when roomy and 22 when compact.**
- **What stands in front of the title of a page is 44 when roomy.**
  Compact, the icon box is 32, the avatar 44 and the character 40.

### Settings group

- **In a settings group the sentence that explains the group sits under
  its heading, above the box.**
- **The dot of a change sits after the name of the setting and before its
  value, on every kind of line.** A heading does not carry the dot; only
  the changed setting does. A part that holds a changed setting out of
  sight does carry it, after its name: a group that is folded shut, and a
  row that leads to a page with a change inside.
- **"Follows the household" and "Later" are a small chip after the name of
  a setting,** the first with a house icon.
- **A settings group lays its fields in two columns only when it asks for
  it, and only while it is 520 wide or more.** Exactly 520 is two
  columns; below 520 it is one. Toggles, sliders and rows
  that drill in always take the full width.
- **Inside glass a settings group has the ground of a control,** with its
  fields on the solid glass ground.

### Danger section

- **A capital does not matter in the typed word.** "reset" and "RESET"
  both make the danger button work for the word "Reset". The label always
  shows the word with its capital. Spaces before and after the typed
  word are ignored. The error line appears only once a whole wrong word
  is typed, so nothing is red while typing: once as many letters are
  typed as the word has, or more, and it is not the word. A shorter
  start such as "Re" shows nothing. Drawn on
  [the danger section page](components/composed/danger-section.html).
- **The danger button is filled in the danger colour when it works,** and
  grey while it does not work yet. The core danger button is coloured
  words only.
- **Only one dangerous action is open at a time.** Opening another closes
  the first.

### Notification card

- **A new notification always shows as a card at the top right on a
  screen of 600 and up,** also while the Overview is open. See
  [Notification list](#notification-list).
- **A notification card at the top right has a header line with an icon,
  its title and the time, then one line of text.** It has no buttons: it
  is answered in Notifications. This is "A" of question 8 on [the first composed board](examples/composed-1-board.html).
- **At the top right three notification cards show.** Further ones lie
  behind the third as a deck, shown by their edges alone, with no count. A
  touch on the third opens them all as one long list that stays anchored
  at the top and runs off the foot of the screen, where it scrolls. While
  the list is open no card leaves by itself, and the 8 seconds start again
  when it folds back. Opening and closing are animated. This is "D" of the
  film [Notification stack](components/motion/notification-stack.html).
  One or two edges show behind the third card.
- **The opened list of notification cards closes with a touch or click
  outside the list, with Esc on a keyboard, or with a small "Show less"
  pill above the first card.** There is no timeout. The pill stays in view
  while the list scrolls. On the desktop, where the cards have a window of
  their own, it closes with "Show less", or by itself 8 seconds after the
  pointer left it (decision 2279).
- **A snoozed notification says so in its second line,** as the kind of
  thing and the time, such as "Reminder snoozed until 8:00", with the
  small alarm icon in front. The same holds for every kind that can be
  snoozed: "Email snoozed until 8:00", "Question snoozed until 8:00". The
  kind is one word taken from its source, and the time follows the
  person's own clock format.
- **A card that needs an answer shows a small warning-coloured chip "Needs
  an answer" where the time would be.** The card stays on screen.
- **An expired notification shows a chip "Expired" and the whole card
  dimmed.**
- **A notification card is 340 wide and 72 high,** 68 when compact, 8
  apart. The edges of the deck are 12 apart.

### Approval view

Drawn on [the approval view page](components/composed/approval-view.html).

- **An approval for a tool without a read-back of its own shows label and
  value rows** (decisions 1730 and 1731). This is "A" of the approval
  view board, chosen on 16 December 2026. See
  [approvals](../technical/server/approvals.md).
- **A head line says who asks,** "Juno asks" after the sparkle, in the
  strong body type, as in the approved picture. Also in the desktop
  launcher, under its own head.
- **The tool's description is the heading.** Under it the values sit on
  one plain block, the ground of a control with a hairline, one row each
  with a rule between the rows.
- **Each row has the value's name as a small label above it,** in capitals
  in the quiet colour, and the value in the body type. Every value has the
  same weight. When two names would read the same, the label is the
  exact name as written, in the code type, not in capitals.
- **A placeholder word** ("Empty", "Not given", "Yes") is in the quiet
  colour and slanted, unlike a text value.
- **A text with hidden characters looks normal.** One line under the
  row's values says "This text holds hidden characters.", with the
  warning mark in the warning colour and the words in the label type, as
  the colour wheel's warning. Ordinary joiners in emoji and in scripts
  that need them give no warning. See
  [approvals](../technical/server/approvals.md).
- **A long value is cut after four lines,** with "Show more" under it in
  the accent.
- **The tool's technical name is small under the block,** in the code
  type, then Approve (primary) and Deny side by side, each half the width.
- **An approval whose tool reads the call back itself keeps its own
  look.** In the desktop launcher the view fills the read view of the
  approval.

### Notification list

- **From 600 up the list has a head "Overview"
  with a chip that counts what needs the person,** such as "2 need you".
  When nothing needs the person the head shows no chip. A snoozed item and a change that waits to be sent sit in Being worked
  on, the snoozed one dimmed. Settled items are dimmed.
- **The Settled section of Notifications is open at every width,** with a
  label for each day. This is "C" of question 3 on
  [the second composed board](examples/composed-2-board.html).
- **In the Overview a new notification carries a chip "New"** at the end
  of its row, on a soft accent ground, on a narrow screen and from 600 up.
  The notification list page only draws no new notification.
- **On a screen of 600 and up a new notification always shows as its card
  at the top right, wherever the person is,** also while the Overview is
  the open page. Its row in the Overview carries the "New" chip. This is
  "B" of question 5 on [the overview and timeline width
  board](examples/overview-timeline-width-board.html).
- **The items of Notifications are plain cards on a plain page from 600
  up,** and glass cards over the backdrop on a narrow screen.
- **The list of Notifications is at most 640 wide from 600 up,** at the
  left of the page. The Overview has one level, so at every width up to
  2560 it is the side bar (or its rail) and this one page.
- **The area is called Overview at every width in the phone and tablet
  app.** The side bar says Overview and the page head says Overview, with
  the house icon. "Notifications" stays the name of the hub in the desktop
  launcher and of what the Overview holds.
- **An empty Notifications says "You are all caught up, and nothing is
  running."** An empty section says "Nothing needs you right now."
- **The days of Settled are named Today, Yesterday, then the date,** such as
  "Friday 27 November".
- **A person moves a notification by hand with a menu on the row,** held or
  right-clicked: Acknowledge (Eye icon), Snooze until later, Mark as
  settled, and Move to..., which lists the three sections. Acknowledge is
  the first entry and is offered only for a notification that needs no
  reply; it marks the notification seen (`notifications.acted`,
  acknowledge). "Snooze until later" and Ctrl+L are the one
  snooze action, until tomorrow morning. A menu that opens inside a glass
  column has a solid ground, so it can be read. The work package
  "Notification cards and settings view" builds this menu, with the
  `notifications.acted` messages.
- **A refused change is a large card in Needs attention:** "Milk was not
  changed. Sam changed it first, so Sam's value stands." It shows the two
  values "Yours" and "Stands" side by side and the buttons "Keep Sam's" and
  "Use mine". When Sam removed it, "Stands" reads "Removed" and "Use mine"
  adds it again. When the person may no longer change it, the card says
  "You may no longer change this list.", shows only "Yours", and has the
  button Dismiss. The cards are on top of Needs attention, one for each
  record, and count as needing the person.
- **From 600 up the head of the Overview also holds a house icon in front of
  the title and the sentence** "Questions, reminders and what is running."
- **The Overview keeps the "Talk to Juno" card at every width.** From 600
  it sits on top of the list, above the three sections, at the list's
  width (at most 640), as a plain card.

### Quiet states

- **The banner for home out of reach says "Home cannot be reached. Showing
  the copy from 14:02." with the button Try again.** The banner goes at
  once when home is back. The banner and the saved copy hold for the
  desktop client and the phone and tablet app; the admin panel says that
  home cannot be reached and shows no copy. The thin wait line shows while
  the waiting changes are sent, and each "Waiting to send" mark goes when its change
  is sent.
- **The wait line is not shown while home cannot be reached:** the banner
  replaces it.
- **The household tablet does not show the count of waiting changes,** only
  the banner.
- **The count of waiting changes has one look everywhere:** the accent
  chip with the crossed cloud and "N changes waiting", the same element
  in the top bar, the page head and beside a list's title.
- **An empty place says one short sentence,** such as "No timers yet."

### Call header

- **The call header is the assistant's name, under it a dot and the state,
  and the chip of the person.** It is centred on a narrow screen and at the
  top left on a wide one. Muted has its dot in the danger colour.
- **A touch on the person's chip only reports the wrong match.** Its menu
  has one item, "This is not Alex", with the person's name. The assistant
  then carries on by its rules for a voice it does not recognise. The
  menu lists no other people. It applies only when someone was
  recognised as a person. The Guest chip names no person, so a touch on
  it opens nothing, and it has no caret.
- **The call header has a small glass ground only over a wallpaper,** none
  over our own backdrop.
- **The dot of the state line is the accent while listening, speaking,
  thinking and asking,** grey while closing and the danger colour while
  muted.
- **Only Listening shows the time of the call.**
- **On a tablet the name is in the title size and the state line in the body
  size.**

### Call controls

- **The call controls are Mute, Chat and End at the foot, with their
  words.** The Captions button at the top right turns on a line of the
  assistant's words above the buttons. The folded call is a glass header
  with the animated face view, the name and small Mute and End buttons.
- **The round buttons are regular on a phone and in the web app, large on
  a tablet and small in the folded call.** The captions button is the same
  size as the others on its screen.
- **While home cannot be reached only Chat works.** Mute, End and Captions
  are off.
- **The line of captions sits on a small glass ground between the figure and
  the buttons,** at most 320 wide, the words of the moment in full strength
  and the words already said lighter. The words of the moment are the
  clause that is heard now, as the figure's mouth follows the sound too.
  The clauses before it in the same sentence stand in front of it, as far
  as they fit in 140 characters. The line goes away when nothing is
  heard. It also shows while the chat is open.
- **The stage of the household tablet has the captions button,** since the
  household has the same controls, at the top right of the figure's side.

### Folded call

- **The folded call is 62 high,** with the animated face view 44 high
  in place of the small whole figure, and small Mute and End buttons. It
  takes the place of the top bar. On a wide screen the folded call is a
  small card in the side bar, above the person. See
  [the talking screens](talking-screens.md).

### Conversation

- **The text of the chat has three sizes,** small, medium and large, with
  medium at first. Small fits more on the screen; large can be read
  without glasses.
- **In a conversation the person's messages are at the right, in the
  accent, and the assistant's are at the left on a plain ground.** Cards
  sit in line between them, and a small word marks each day.
- **While home cannot be reached a conversation says so in one line after the
  last bubble,** in the danger colour: "Juno cannot reach home right now."
  The chat bar is off.
- **A conversation shows that the assistant listens with a quiet ear icon and
  "Listening..." under the person's last bubble.**
- **A message that was not sent shows the bubble, the note "Not sent" and a
  small Try again button under it,** at the person's side.
- **A large card in a conversation is the full width of the thread.**
- **An empty conversation says "Say something, or type below."** In a call
  without a microphone it says "Type below."
- **A long conversation fades at the top where it scrolls away,** over 20.
- **The advanced mode shows a small line under the assistant's bubble,**
  with the exact names of the tools: "Screen composed. Tools:
  timers.set_timer, lists.add_item".

### Chat bar

- **The chat bar is a glass pill above the tab bar** with the message
  field and a round send button in the accent, which carries an arrow
  pointing up. It grows upward, up to eight lines.
- **The field's hint is "Message" and the assistant's name,** for example
  "Message Juno".
- **While home cannot be reached the field and send are off,** and the field
  says "Cannot reach home right now".
- **The chat bar has a small round microphone button at its start** that
  starts a call. It is not in the accent. While home cannot be reached
  it is off too (not shown), since a call needs home.
- **When the chat bar grows past one line its fully round ends become large
  round corners,** and send stays at the foot.
- **After Reply or Ask a question on an email card, a small row stands
  just above the chat bar,** with the mail icon, the sender and the
  subject, and a cross to drop it. The bar's own hint does not change.

### Stage column

- **The stage column is a glass column at the right of the stage,** about
  a third of it: 30 percent, at least 320 and at most 400. It holds what
  was said in the small text size, then the cards as rows, and the field to
  type at its foot. It has no heading. It does not name the
  person: the recognised person shows only in the call header, in a chip
  beside the assistant's name at the top left.
- **When the thread does not fit, it is cut at the head.** The newest
  words stay at the foot.
- **The cards take at most 45 percent of the height of the column,** then
  they scroll.

### Idle shelf

- **The idle shelf is a slim glass shelf along the bottom of the idle
  tablet,** with the dots that switch between the figures at its left and
  up to three glance bars at its right. A glance bar is a small flat card
  with an icon and two lines. When there are fewer pressing things than
  places, the last place shows the latest household notification that is
  not settled.
- **The title of a glance bar is 17 and the second line 13.**
- **The bar of a ringing timer carries a small Stop button.**
- **An urgent glance bar takes the accent,** not the danger colour.
- **A tablet with one assistant shows no dots under the figure.**
- **At night the idle shelf fades in steps as the room darkens** and is gone
  at the darkest.

### Set-up pane

- **The set-up pane is one pane for every device:** thick glass, with the
  dots of the steps on top, a back link, a round symbol, a title and a
  sentence, then the fields or choices, and Continue inside the pane.
- **The pane is 384 wide (320 compact)** and thick glass, inset 12 from the
  edges on a phone.
- **The welcome counts among the dots of the steps:** it is the first of
  five on a new device, and the first of six on the first-run set-up of a
  server, where the AI provider and speech each have a pane.
- **The step dots become a shared component** of `packages/ui`, made in a
  small pull request by the owner of `packages/ui`. Until then the
  desktop client draws its own dots in `packages/app-frame/src/setup`.
- **Continue on the code step is off until all six code boxes are filled.**

### Accent picker

- **In the accent picker the seven built-in accents carry their names
  under them,** and the chosen one a tick. Pairs that go together come with
  Shuffle, and the link reads "Make your own". A line says whether text
  stays readable. The device preview sits beside the picker, with small
  drawings of the phone, the tablet, the desktop and the admin panel in
  the chosen accent.
- **"Follow the household" is a radio choice.** When the household's accent
  is a pair of colours of its own, which have no name, the line shows "Own
  colours".
- **The preview sits beside the picker from 620 wide,** and under it when
  narrower.
- **When text may be hard to read in the chosen colours the picker shows a
  warning the person may keep:** "Text may be hard to read in these colours.
  You can keep them."
- **When an own colour is set the link says "Change your own"** in place of
  "Make your own".

### Colour wheel

- **The colour wheel is one ring with two handles.** The two colours are
  shown under it with their names and no colour codes, and there is a
  switch "One colour only". A character has no colours to set: the
  wheel sets accents, and the switch stays, for the person's accent.
- **An accent made on the wheel is stored as a colour pair, a light and
  a dark colour,** as the wheel makes them. The server change comes
  first, in a package of its own (issue #364). Until then the admin
  panel's "Make your own" stays as built and the server refuses it.
- **The ring is 176 across (136 compact),** on every screen.
- **The arrow keys move a handle 5 degrees,** or 20 with Shift.

### Device preview

- **The drawings of the device preview have one size everywhere:** the phone
  72 by 128 and the other three 128 by 92.

### Request timeline

- **A request in the admin panel's log is an item of the list with a small
  strip of its steps under it, the slowest step in the accent.** The page
  of one request shows every step as a bar on a line of time, with its
  name and how long it took.
- **A request that composed a screen carries a small sparkle in the accent
  after its name on the row,** and a line on the page of the request that
  says when it was shown and how many times it was written. It has no name
  and no link.
- **A failed request shows the word Failed in the danger colour.**
- **There is no table for logs for now.** Requests and the audit log are
  rows.

### Audit log

- **The audit log has one entry per change:** the person's avatar, what
  changed in plain words, the old value struck through and the new one,
  who and when, and Undo at its end or the reason where it cannot be
  undone. Filter chips above are for the person, the kind of thing and
  the time, and a label marks each day.
- **A change that was undone stays in the list,** dimmed, with the word
  Undone, and a new entry says "Alex undid: ...".
- **An undo is itself a change in the log and can be undone.** The entry of
  the undo has its own Undo button.

### Image gallery

- **The image gallery is a grid of pictures with an add tile at its
  end.** The devices that use the gallery show as chips. Removing a
  gallery is among the dangerous actions at the end of its page.
- **A picture is removed with a small remove button on its corner when
  pointed at or focused,** and on touch by holding it and letting go,
  which opens a small menu: Move first, Remove. Removing asks no question:
  the picture goes at once and a line under the grid offers Undo.
- **A picture is dragged to its new place.** The dragged picture is
  lifted and slightly turned, and a dashed tile shows where it lands. On
  touch, holding and then moving drags. With the keyboard, Space picks
  the picture up, the arrows move it, Space drops it and Escape cancels.
- **An upload shows as a tile of its own after the pictures and before the
  add tile,** with the picture dimmed, the word "Adding" and the thin line
  filling as it goes. A picture that fails stays as a tile that says "Could
  not add it" with Try again.
- **An empty gallery shows the add tile alone with one sentence beside it**
  (under it on a narrow page): "No pictures yet. Add some, and the devices
  that use this gallery will show them." A device that uses an empty gallery
  shows the plain backdrop until a picture is added.

### Character card

- **The character card is a glass card with the whole figure, the
  assistant's name, its wake phrase and a chip,** "Household assistant" or
  "Personal assistant". It stands beside the settings of the assistant and
  stays in view while they scroll.
- **The card shows the idle figure always.** While the assistant talks
  somewhere it adds one line, "Talking now on Kitchen tablet", with a green
  dot. The line goes when the talk ends.
- **Beside the settings the card is 280 wide (248 compact),** top-aligned
  with the first group, and 16 from the top while it stays in view as the
  settings scroll.
- **On a narrow page the card sits above the settings,** full width and lying
  across: the figure at the start (40 wide), and the name, phrase and chip
  beside it, about 100 high.

### Launcher head

- **The launcher's search line has a row of chips under it,** the person's
  four areas and All. All opens every area, as in the all-areas sheet,
  shown inside the launcher. The list shows "Running now" first, then every
  action with its keys at the end, and the highlighted row shows Enter.
  The foot has the person at its left and the keys of the view at its
  right.
- **(reading) The desktop launcher has no chat bar.** Choosing to talk to the
  assistant opens [the assistant's window](desktop.md#the-assistants-window).
- **The keyboard stays in the line while Up and Down move the highlight in
  the list,** and they work from a chip too. Tab goes from the line to the
  first chip and on through them, and from the last chip, All, back to the
  line. Left and Right move between the chips, with no wrap. Enter on a chip
  opens the area and the keyboard goes back to the line. Esc steps back one
  level at a time: it clears the words, then leaves the area, then closes
  the launcher.
- **The banner in the launcher says "Home cannot be reached. Copy from
  14:02." with Try again,** since the launcher is narrow. The other clients
  say "Showing the copy from 14:02."

### Launcher results

- **When a typed word matches nothing the launcher says "Nothing matches
  "zxq"."** Under it one highlighted row, Ask Juno with the words and Enter on
  it, so the keys do not change. When home cannot be reached the row is off
  and says it needs home.
- **A search inside an area, such as the clipboard, does not fall back to the
  assistant.** It says "Nothing on the clipboard matches "zxq"." and offers
  no row. Only the main search falls back.

### Launcher foot

- **The foot shows these hints.** On the first page: Enter Open, Ctrl K
  Actions and Esc Close. In Lists and Chats: Enter Open, Ctrl N for a new
  one and Esc Back. In an open area: Esc Back. The settings and talking to
  the assistant have windows of their own.
- **While home cannot be reached the count of waiting changes is in the
  foot,** right after the person's name, as a warning chip with a crossed
  cloud and "3 waiting". The count cannot be pressed and has no hint of its
  own; the words of a single waiting change stay on its row.
- **When the window is too narrow the hints drop from the end,** the least
  important first: Esc, then Ctrl K, and Enter stays last. The name is cut
  with dots before any hint drops.

### Action panel

- **The action panel is a menu of more actions in groups:** what every
  item can do, what this kind can do, and Delete last, in the danger
  colour. With a keyboard each action shows its Ctrl key; by touch it is
  the menu of a held row, without keys.
- **The panel has a search line only where it holds more than eight
  actions,** such as a text with the actions that modules add: a line at the
  top, where typing narrows the list and the first match is highlighted.
  With eight or fewer there is no line. By touch the line is left out.
- **An action that cannot work now is dimmed,** cannot be reached with the
  arrow keys and its key does nothing. A second line under its name says
  why, with a crossed cloud: "Home cannot be reached".
- **The timer's own actions have these keys:** Ctrl and P for Pause,
  which also resumes; Ctrl and the plus sign for Add 1 minute; and Cancel
  the timer takes Ctrl and Backspace, as Delete does. The wording of Cancel
  follows the timer card.
- **The panel is 320 wide,** and the menu of the tray icon, which is the
  same menu, 256.
- **A long action name wraps onto a second line by touch.** With a keyboard
  it is cut with dots on one line.

### Clipboard item

- **A clipboard item is a row with the icon of its kind, its first words
  and when it was copied,** and a pin on a pinned one. In the launcher a
  preview beside the list shows the whole content and where it came from.
- **While home cannot be reached Send to a device is dimmed** in the sheet of
  an item, since it needs home. The reason is given in the action panel; the
  sheet only dims the button. Everything else works on this phone.
- **An item copied from a password manager is hidden.** Its row shows a lock
  and the word "Hidden", and the preview and the sheet show dots with Show
  and Hide at the end of the field. Show lasts while the item is open. The
  item says it is kept on that computer only and is not synced. Only an item
  kept on that computer only says so, not one that came from another device.
- **A row has no "Sent here" tag.** The notice that an item arrived names the
  device that sent it.
- **The preview of an HTML item shows the rendered HTML on top and the plain
  text below it,** under the label "Plain text".
- **Pinned items stay in time order and carry the pin mark.**
- **The sheet of a clipboard item holds six actions, in this order:** Copy
  (the primary button), Open, Save to a file, Pin, Send to a device and
  Delete.
- **The row of a clipboard item has two lines on a phone:** the text, and
  under it where and when it came from. In the launcher it has one.

### Person picker

- **The person picker shows people as large avatars in their rings.**
  Choosing one in the account switch asks for their passcode, with Show
  and Hide.
- **The account switch, the menu of the person at the foot of the side
  bar and the person and device pickers of A2UI are one component, the
  person picker,** in two forms: a
  row of photos, and a menu. The device boxes are a variant of the same row.
- **The menu at the foot of the side bar is headed "Switch person".** It
  changes which person's profile the device shows. It never changes who
  the assistant takes the speaker to be: a wrong match of a voice can
  only be reported, as the chip's one item does.
- **The row wraps, three to a line,** in the window and in the card. After
  three lines it stops growing and scrolls inside, with a fade at the cut. A
  name that is too long is cut with dots on one line. A search field for a
  very long list is left out for now.
- **A card that asks for a person or a device always takes its answer with a
  Done button** (Send for a device), which is off until one is chosen, so a
  wrong touch can be undone and one and several behave the same. Several
  chosen look like one chosen, with the line "Choose one or more" and no
  tick. A guest is offered as the last choice, only where guests are allowed.
  The passcode is asked after a person is chosen, in the same window and every
  time in the account switch, even for the person who signed in a moment
  ago; where no passcode is used, as on a tablet or in a call, the row alone
  is the choice. The "Signed in" line is only in the account switch.
- **The account switch is a window 320 wide everywhere,** three people to a
  line. On a narrow screen the picker of a card is in the lower sheet and
  wraps three to a line; on a wide screen it is in the centred card sheet,
  with the row centred. A wide sheet does not grow to hold five people on a
  line.
- **The person picker has no "Forgot passcode" path and no lock-out
  message for now.**

### Timeline

- **The Timeline is a rail with the times at its left.** What is coming is
  above a "Now" mark and what happened is below it, dimmed.
- **On an empty day the Now mark stays,** with one sentence under it:
  "Nothing has happened today, and nothing is coming." With only the past
  empty the sentence under Now says "Nothing has happened yet today." With
  only what is coming empty, nothing is said.
- **A change that waits to be sent sits among what happened, at the time
  it was made,** while home cannot be reached.
- **From 600 up the Timeline is one column of at most 640 on a plain
  page beside the side bar,** with the cards plain and a page head above; the
  rail and the times stay the same. Two days side by side are left out. It
  has one level, so at every width up to 2560 it is the side bar (or its
  rail) and this one page.
- **The Timeline opens at Now.** Each side runs newest first. A day is marked
  by a label in the card column, and the rail runs on.

### Email card

Drawn on [the email card page](components/composed/email-card.html).

- **The compact row leads with the sender,** with the subject as its
  second line. This is "A" on
  [the email board](examples/four-cards-email-board.html).
- **Reply is the same button on every email,** the last button of the row.
  An email in which a sign-in code was found also shows a primary button
  Copy code before it.
- **The row shows what the person's chosen level allows.** At the least it
  says only "New email", has no buttons and opens no sheet; with the
  title it shows the sender and the subject; with a summary the summary is
  its second line. See [email](../technical/server/email.md).
- **The opened sheet leads with the sender,** with the subject as its
  title. This is "C" on
  [the email board](examples/four-cards-email-board.html).
- **The sender's full address stands on a small quiet line under the
  name,** as anyone can put any name on an email. It is not cut: when it
  is too long, the line scrolls.
- Reading: a line that is too long starts at its end, as the domain that
  counts stands there, and an edge where the line goes on is faded.
- **The plain text is cut after four lines,** with a row "Show more" under
  it, which becomes "Show less". The text is plain text only, see
  [A2UI](../technical/a2ui.md).
- **A chip with a paperclip says that the email has attachments,** with
  their number. The attachments themselves are not shown.
- **In the sheet Copy code is the one large primary button.** Summarise,
  Ask a question and Reply are rows under it.
- **When the email has no code, Reply is the large primary button** and is
  not repeated as a row.
- **The sheet's last row is Open in mail,** after Reply, or after Ask a
  question when Reply is the large button. It opens the message with the
  system's default mail opener, an application or Gmail. A mail
  application that cannot open the exact message opens at its inbox. See
  [email](../technical/server/email.md).
- **A touch on the card opens its sheet** on the person's own devices. The
  row of a device that keeps to the least level has no buttons and opens
  no sheet.

### Note card

Drawn on [the note card page](components/composed/note-card.html).

- **The compact row has the pen icon, the title, and who changed the note
  and when,** such as "Sam, 2 h ago", with two small icon buttons: edit and
  send to a device. This is "C" on
  [the note board](examples/four-cards-note-board.html).
- **The opened sheet has the title in its head.** The lines of the note
  sit on one plain block with a rule between the lines, and at its foot
  who last changed the note, with their avatar, and when ("Sam, 2 h ago"). This is "A" on
  [the note board](examples/four-cards-note-board.html), holding the paper
  of "C".
- **A long note scrolls inside the block and the buttons stay in view.**
  An empty note says "Nothing written yet."
- **The sheet's buttons are Edit (primary) and Send to a device (quiet),**
  each with its icon before the word.
- **Edit turns the same sheet into fields:** Title, Kind and Text, with
  Save (primary, with a tick) and Cancel.
- **Kind is a segmented control with Note and Checklist.** It turns a note
  into a checklist and back: each line of the note becomes one item. Turning
  a checklist back into a note keeps which lines were ticked, so turning it
  into a checklist again shows the same ticks. A checklist gets its switch
  to a note in the menu of the open entry, see
  [lists and timers screens](lists-and-timers.md) and
  [lists](../technical/server/lists.md).

### Feedback preview

Drawn on [the feedback preview page](components/composed/feedback-preview.html).
It is what an admin sees before creating the issue. This is "A", one
document, on [the feedback board](examples/four-cards-feedback-board.html).

- **The compact row says the kind and who sent it,** "Bug report from
  Sam" or "Suggestion from Sam", with the report's title as second line and
  a primary small button Review. A bug carries a bug icon, a suggestion a
  lightbulb.
- **A report that waits for internet says "Waiting to send"** in its second
  line.
- **The opened sheet reads top to bottom as the issue will.** Chips for the
  kind, the device and the sender, the title, the person's words, then
  "Attached automatically" with the app version, platform and device, then
  the recent logs as a short excerpt under a line with their count.
- **Under the report a line says where it goes:** the repository, that it
  is public, and that it is filed under the admin's own GitHub account.
  Then comes a full-width Create issue button.
- **A bug report and a suggestion have the same layout.**
- **An admin without a GitHub token sees Create issue off,** with the
  line "You have no GitHub token, so you can read this report but not send
  it on."
- **Attachments and logs can be removed before the report is sent,** in
  case they hold sensitive information. Each attached fact has a small
  remove button. "Open" on the logs shows every line, where a single line
  can be removed, and "Remove all logs" at the foot removes them all. See
  [feedback](../technical/server/feedback.md).
- **A removal asks no question.** A line says what was removed and offers
  Undo.
- **The person's own words cannot be changed in the preview.**
- **Only the admin who reviews a report sees the preview** and removes
  attachments and logs from it. The person who files a report sees no
  preview.

### Media player

Drawn on [the media player page](components/composed/media-player.html).
This is "A", the picture on top, on
[the media board](examples/four-cards-media-board.html).

- **The compact row has the icon of its kind,** audio or video, the title,
  and a second line such as "Playing, 2:38 left", with two small buttons:
  Next, then play or pause as the last one. With one item only it shows play
  or pause alone.
- **The opened sheet has the title, the picture, a thick time slider,**
  with the time played and the time left under it. The picture is square
  artwork for audio and 16:9 for video.
- **Three round buttons sit under the slider:** Previous, a large play or
  pause in the accent, and Next. A volume slider sits under them between a
  quiet and a loud speaker.
- **Audio and video look and behave the same.** Previous and Next go to the
  previous and next track or video. With one item only they are off. A
  YouTube item is the exception (decisions 1524 and 1526): the opened
  card shows YouTube's own player with YouTube's controls, at least 200
  by 200, and Heem's own controls are not drawn over it.
- **The player can hold several items in a row,** such as the tracks of an
  album. Previous and Next move between them. A video can have a next
  one, like music. A YouTube video is the exception: one card holds one.
  The media source gives the player its items.
- **A touch or click on the left half of the picture goes back 10
  seconds, and on the right half forward 10 seconds.** A soft round mark
  with an arrow and "10 s" shows for a moment.
- **While it loads the picture shows the quiet waiting mark** and the
  controls for playing are off.
- **What cannot be played says "This cannot be played here."** with every
  control off.
- **There is no full-screen button, queue list, speed, captions or casting
  for now.**
- **Outside Chat the player is a small playing row:** the player's own
  compact row, with the title, the time left, Next and Pause. It looks the
  same on the desktop and on the phone. On the desktop it stands at the
  bottom of the content, on the phone just above the tab bar.
- **Outside Chat a touch on the row, apart from its buttons, goes back to
  the player card in Chat.** It does not open the sheet there.
- **The playing row is only for a self-hosted source,** since YouTube
  stops when the person leaves Chat.
- **The row appears when music plays** and stays while it is paused, so
  that it can go on. It leaves when the last track has ended, and 10
  minutes after a pause. The card in Chat stays and can play again.

## The core components

What is decided about each is drawn on its page in
[the component library](components/README.md).

- **A part that grows in a state moves nothing around it.** The room for
  its largest state is always kept. The knob of a toggle widens while it
  is pressed, inside its track. A component that is meant to grow with
  what it holds is the exception: a text field gets taller as more is
  typed, up to eight lines, and then scrolls inside.
- **The boxes of a code share the width.** Each is as wide as a control
  where there is room, and they shrink evenly where there is not, as on
  a narrow phone.
- **A round button has three sizes and no more:** small, regular and
  large. A screen uses one of them.
- **An avatar has four sizes and no more:** 24, 32, 44 and 64. A screen
  uses one of them.
- **A banner has one form.** It runs edge to edge on every client and
  wraps where it is narrow, so its words are kept short. It has no form
  with round corners and no form with two set lines.
- **A chip keeps its capitals in a row.** The title beside it gives way.
- **A row shows an icon, not the character.** It is the same size as
  the icons of the rows around it. The approved rows that draw the
  character are redrawn by the components thread.
- **A slider is a thick track that fills with the accent,** with no
  separate knob, on every client. It is clearly slimmer when compact,
  where it is used with a mouse: 12 at rest, 16 when pointed at and 20
  while dragged, where roomy is 36, 40 and 44.
- **There is no square checkbox.** Where several things can be chosen in
  settings, each has a toggle. The round tick marks an item of a list as
  done.
- **A choice drawn as a card is shown as chosen by its outline alone.**
- **The chosen accent swatch carries a small tick on its corner,** the
  same on a small swatch. Its focus ring sits at the usual distance and
  runs behind the tick. The swatch for an own colour is a ring of hues.
- **A link is underlined, in the text colour.** The back link is plain
  text with an arrow before it.
- **A menu has no lines between its items.** Its groups are set apart by
  a divider, such as the actions every clipboard item has and the
  actions of one kind of item. A group may have a small heading, only
  where it needs explaining.
- **A select opens as a menu under its field on every client.** A long
  list scrolls inside the menu.
- **A value that cannot be changed has a dashed outline and no ground.**
  When it can be copied, a copy button sits at its end, and shows a tick
  in the text colour for a moment after a press.
- **A password is shown and hidden with the words Show and Hide.**
- **A muted microphone is slashed, in the danger colour on a solid
  ground,** and the word under it says Muted.
- **The word under a round button always sits on a small glass ground,**
  over our backdrop as well as over a photo.
- **The Talk button of the web app is a pill with the word.** It is
  the round button's one wide form, and as high as a control.
- **The dots of a set-up show three things:** a step that is done is
  filled, the step now is longer, and a step to come is an open ring.
- **A banner has a line in the colour of its kind under it.**
- **A person's chip draws its own small ring.** A photo in an avatar has
  a gap between it and the ring.
- **The text of the chat is 13, 15 or 17,** and 12, 13 or 15 when
  compact.
- **The gap between an avatar's ring and its photo or initial is 1, 2, 3
  and 4** for the sizes 24, 32, 44 and 64. The ring is 2, 2, 3 and 3.
- **The settings line is one line, in the form of the toggle page.** Its
  title is regular weight, also when it has a second line, and the dot of
  a changed setting sits after the title.
- **A code always keeps the room for the line under its six boxes,** the
  error or the waiting line, so nothing moves when it shows.
- **The Clear button of a search shows as soon as something is typed.**
- **A menu item reached with the keyboard has the soft accent ground and
  an inset focus ring.**
- **While a select's menu is open, its field shows the accent border
  without the focus ring.** The ring is on the item in the list.
- **The wait before the thin wait line shows is the token `t-wait`,**
  500 ms. See [motion](motion.md#the-timings).
- **The mockups are drawn from the component library.** They were drawn
  again from it once the core components were approved, and again once
  the composed components were approved. The owner agreed to both
  redraws. What stays local to a mockup is the layout of whole screens
  and the frames, which belong to level 3.

## A page for every shared element

Every element that is used across the clients gets its own drawn
example: each kind of button, field, toggle, chip, row, card, sheet,
menu, bar and so on, in each of its states. They are in
[the component library](components/README.md), which is built up in
three levels: the core components, the components composed from them,
and the screens. The core and composed components are approved. Which
screens are approved is in the table of screens in
[the component library](components/README.md#the-screens).

## The examples

These are the first examples, from before the component library. They
showed the language in use and are kept as they were; the mockups no
longer use them. They are on
[the example components page](examples/components.html), in light and
dark, built from [components.css](examples/components.css).

| Example | Shows |
|---|---|
| Timer card | A glass card with a character, a large number and two actions |
| Buttons | Primary, default, quiet, danger, disabled and focused |
| Settings fields | A text field, toggles and a segmented control |
| List | Plain rows with a selected row, shortcuts, status and a loader |
| Notification card | A glass card with a source, a text and actions |
| The accents | The seven accents on the same card |
| Fallbacks | The same card as glass, without blur, and solid |
| Densities | The same list, roomy and compact |

## Open questions

- Which component is the assistant's card on top of the Overview? The
  phone design and this page show it, but no component is named for it.
  The screens package draws it with a notification row for now.
  Feedback (owner, 2026-12-09): keep the notification row for now; a
  component thread designs the card.
- Should a bar over text be more solid where glass cannot be blurred?
  Drawn: the usual flat glass, through which the settings under the bar
  show faintly. Note: the tab bar page says without blur the bar is
  "flat, almost solid glass", but its style sets a solid ground. Built
  for now: the solid ground, as drawn. Which holds? Drawn on [the tab bar
  page](components/composed/tab-bar.html).
- How does a sheet close: which duration and which easing? The approved
  sheet page says it shrinks back into what opened it, and with reduced
  motion only fades, but gives no duration or easing for closing. The
  motion page lists Slow (420 ms) for a sheet and says sheets end with
  the light overshoot, without saying if closing is meant. Built for
  now: the Slow duration with the standard easing, no overshoot,
  shrinking back into its origin; only a fade with reduced motion. Drawn
  on [the sheet page](components/composed/sheet.html).
- Where does a sender's address that is too long for its line start
  (decision 2059)? Reading: at its end, as the domain that counts stands
  there. An edge where the line goes on is faded.

### Work for the components thread

The approved component pages and mockups that still draw a character
or a character's colours are redrawn in the components thread: cards
and launcher result rows with an icon, the folded call with the animated
face view, the character card and the colour wheel without a character's
colours, and the admin, tablet, phone and desktop mockups. Where the
interface used an assistant's colour, it uses the person's accent.

The email card page gets the line with the sender's address in its opened
sheet (decision 2059).

Six more core pages disagree with what is decided above and are redrawn
in the same thread:

- the avatar page's table of measures, with a gap of 1 / 2 / 3 / 4;
- the row page's settings line, with a regular title and the dot after
  the title;
- the code page's "In use" drawing, with the room under the boxes;
- the search page's "Typed" cell, with the Clear button;
- the menu page's "Selected by key", with the ring;
- the select page's open field, without the ring;
- the call header page, with a Guest chip without its caret;
- the stage column page's "Three rows fit" drawing, with the thread cut
  at the head.
