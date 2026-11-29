# Components

The shared components and how they behave. Part of
[the visual design](README.md).

Status: the core components and the 37 composed components are approved
by the owner. They are drawn in
[the component library](components/README.md).

## Design

- **Every component is built from the [tokens](tokens.md) only.**
- **A component looks and behaves the same in every client.** Each client
  builds it in its own toolkit. The
  [A2UI catalog](../technical/a2ui.md) components are built from the same
  parts.
- **Glass is for components that float:** cards over a backdrop, bars,
  sheets and menus. Lists and other content are plain. See
  [glass](glass.md).
- **A card is a row by default.** A card is what an assistant or the
  system shows for one thing: a timer, a notification, a list, a question
  to approve. It is a compact row with an icon or the character, two
  lines of text and one or two small buttons, and several are shown as a
  list, one under another. This is "Row cards" on
  [the card board](examples/card-board.html).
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
- **A screen has one primary action,** in the accent. Other actions are
  quiet.
- **Focus is always visible,** as a ring in the accent, since the desktop
  is used with the keyboard.
- **Waiting, empty and out of reach are shown as quietly as possible,**
  the same way in every client:

| State | What is shown |
|---|---|
| Waiting for the server | A thin line in the accent under the top bar, shown only once the wait has lasted about half a second. What was last known stays on screen |
| Nothing in it | One sentence in secondary text where the content would be |
| Home cannot be reached | A banner under the top bar that says so, with the time of the saved copy and a button to try again. It wraps where it is narrow |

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
- **What needs home looks as usual while home cannot be reached.** A
  change is kept on the device and marked "Waiting to send", and the top
  bar counts the changes that wait. A timer runs on the device and is
  sent when home is back. An assistant that is opened says in one line
  that it cannot reach home. This is "Usable, sent later" on
  [the offline actions board](examples/offline-actions-board.html).
- **When two people changed the same thing, the first change to reach
  the server stands.** If the second change was sent at once, that
  person is told as an error. If it waited, the refusal is an item in
  Notifications under needs attention, with their own value and the one
  that stands. The rest of a batch is still applied.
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
  not go through the Save bar.
- **At rest, dangerous actions are quiet rows with their titles in the
  danger colour,** under the heading "Dangerous actions" with the
  sentence "These cannot be undone." A touch on a row makes it grow in
  place into a section of its own with an edge in the danger colour. It
  says what will happen and has a field "Type Reset to confirm", Keep,
  and the danger button, which works only once the word is typed.
- **When changes that waited have been sent, their marks and the count go
  away.** A refused change is the one exception: it is in Notifications.
- **The chat's history shows that a screen was composed, and which tools
  were used, only in an advanced mode.**
- **A sheet with unsaved input asks before it closes by a touch outside
  it.**
- **A card that was asked for stays large for 10 seconds.** The time is
  set for the household, and a device can differ. Its large form is the
  card grown large in place in its list or column, showing the content of
  its sheet. Nothing is dimmed and it is not modal. After the 10 seconds
  it folds back into a row. This is "A" of question 5 on [the first composed board](examples/composed-1-board.html).
- **While a timer rings, Stop is the one primary button,** on its card
  and in its sheet, in every client. This is option A of question 4 on
  [the second composed board](examples/composed-2-board.html).
- **A timer has three buttons in each state.** Running: Pause, +1 minute
  and Cancel. Paused: Resume, +1 minute and Cancel. Ringing: Stop, +1
  minute and Restart. Cancel and Restart are quiet buttons, and Restart
  starts the timer again at its full time (a reading).
- **A change that waits to be sent carries a second line with a crossed
  cloud and the words "Waiting to send",** on rows and on settings alike.
  On a setting it takes the place of the setting's second line while it
  waits. This is option B of question 6 on
  [the second composed board](examples/composed-2-board.html).
- **The checklist's sheet ends with a row "Add an item".** It has no
  button under the list, and there is no "Clear ticked" for now.
- **The composed level holds 37 components,** built from the core ones,
  with the cards of the A2UI catalog last (timer and alarm, checklist,
  note, email, approval prompt, device picker, feedback preview and media
  player). The launcher window, the three-column settings layout, the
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

- **The composed components are built and shown four at a time.** A batch
  is approved before the next is shown. The first twelve are approved as
  drawn: the card, the sheet, the leave sheet, the save bar, the top bar,
  the tab bar, the page head, the settings group, the all-areas sheet,
  the quiet states, the side bar and the list column.
- **The leave sheet names up to two changes and counts the rest:** "Wake
  word, Night dimming and 2 more have changed."
- **The dot of a change sits after the name of the setting and before its
  value, on every kind of line.** A heading does not carry the dot; only
  the changed setting does. A part that holds a changed setting out of
  sight does carry it, after its name: a group that is folded shut, and a
  row that leads to a page with a change inside.
- **In the top bar the count of waiting changes is a chip.** At the root
  of an area it says "2 waiting"; drilled in it shows only the icon and
  the number.
- **On a narrow screen the page head is the sentence alone,** since the
  title is in the top bar.
- **In a settings group the sentence that explains the group sits under
  its heading, above the box.**
- **The tab bar's edit mode shows the four places as numbered slots with
  dashed edges,** and the chosen one with an accent edge.
- **A notification card at the top right has a header line with an icon,
  its title and the time, then one line of text.** It has no buttons: it
  is answered in Notifications. This is "A" of question 8 on [the first composed board](examples/composed-1-board.html).
- **On medium and wide screens there is no floating top bar.** The wait
  line, the banner and the count of waiting changes sit at the top of the
  page column, the count beside the page title. This is "A" of question 9
  on [the first composed board](examples/composed-1-board.html).
- **On a narrow screen the title of the top bar is centred,** and the back
  link names the level above. This is "A" of question 10 on [the first composed board](examples/composed-1-board.html).
- **The tab bar marks the open area without a ground.** Its icon and word
  are in the accent, with a short accent line under the word. The line
  moves to the newly opened area. This is "E" of [the tab bar highlight
  board](examples/tab-bar-on-board.html). The line stretches
  toward the new place, as in "B" of the film [Tab bar
  line](components/motion/tab-bar-line.html); the tokens are in
  [motion](motion.md).
- **At the top right three notification cards show.** Further ones lie
  behind the third as a deck, shown by their edges alone, with no count. A
  touch on the third opens them all as one long list that stays anchored
  at the top and runs off the foot of the screen, where it scrolls. While
  the list is open no card leaves by itself, and the 8 seconds start again
  when it folds back. Opening and closing are animated. This is "D" of the
  film [Notification stack](components/motion/notification-stack.html).
  One or two edges show behind the third card.
- **The chat bar is a glass pill above the tab bar** with the message
  field and a round send button in the accent, which carries an arrow
  pointing up. It grows upward, up to eight lines.
- **On a wide screen the list of Notifications has a head "Notifications"
  with a chip that counts what needs the person,** such as "3 need you".
  A snoozed item and a change that waits to be sent sit in Being worked
  on, the snoozed one dimmed. Settled items are dimmed.
- **The opened list of notification cards closes with a touch or click
  outside the list, with Esc on a keyboard, or with a small "Show less"
  pill above the first card.** There is no timeout. The pill stays in view
  while the list scrolls.
- **A snoozed notification says so in its second line,** as the kind of
  thing and the time, such as "Reminder snoozed until 8:00", with the
  small alarm icon in front. The same holds for every kind that can be
  snoozed: "Email snoozed until 8:00", "Question snoozed until 8:00". The
  kind is one word taken from its source, and the time follows the
  person's own clock format (a reading).
- **The Settled section of Notifications is open at every width,** with a
  label for each day. This is "C" of question 3 on
  [the second composed board](examples/composed-2-board.html).
- **The all-areas sheet shows every area as a tile, in three columns on a
  narrow screen.** The four areas on the tab bar are marked by a soft
  accent ground on their icon box. The header has Edit and an X while the
  person is browsing.
- **The banner for home out of reach says "Home cannot be reached. Showing
  the copy from 14:02." with the button Try again.** The banner goes at
  once when home is back. The thin wait line shows while the waiting
  changes are sent, and each "Waiting to send" mark goes when its change
  is sent.
- **The side bar is glass.** The chosen item has a soft ground, with its
  icon and word in the accent. The four pinned areas are not listed again
  under "All areas". The person is at its foot.
- **In the list column the group waiting for approval comes first.** An
  item shows its status as a coloured dot at its end, with the word first
  in its second line. The add button is a plain full-width button fixed at
  the foot. Before an item is chosen the page beside the list shows the
  destination's icon, its name and one sentence.
- **The text of the chat has three sizes,** small, medium and large, with
  medium at first. Small fits more on the screen; large can be read
  without glasses.
- **In a conversation the person's messages are at the right, in the
  accent, and the assistant's are at the left on a plain ground.** Cards
  sit in line between them, and a small word marks each day.
- **The stage column is a glass column at the right of the stage,** about
  a third of it: 30 percent, at least 320 and at most 400. It holds what
  was said in the small text size, then the cards as rows, and the field to
  type at its foot. It has no heading. The recognised person shows as a
  small chip under the figure.
- **The call header is the assistant's name, under it a dot and the state,
  and the chip of the person.** It is centred on a narrow screen and at the
  top left on a wide one. Muted has its dot in the danger colour.
- **The call controls are Mute, Chat and End at the foot, with their
  words.** The Captions button at the top right turns on a line of the
  assistant's words above the buttons. The folded call is a glass header
  with the small whole figure, the name and small Mute and End buttons.

- **The idle shelf is a slim glass shelf along the bottom of the idle
  tablet,** with the dots that switch between the figures at its left and
  up to three glance bars at its right. A glance bar is a small flat card
  with an icon and two lines. What fills the last place stays open.
- **The set-up pane is one pane for every device:** thick glass, with the
  dots of the steps on top, a back link, a round symbol, a title and a
  sentence, then the fields or choices, and Continue inside the pane.
- **In the accent picker the seven built-in accents carry their names
  under them,** and the chosen one a tick. Pairs that go together come with
  Shuffle, and the link reads "Make your own". A line says whether text
  stays readable. The device preview sits beside the picker, with small
  drawings of the phone, the tablet, the desktop and the admin panel in
  the chosen accent.
- **The colour wheel is one ring with two handles.** The two colours are
  shown under it with their names and no colour codes, and a switch "One
  colour only" gives a character a single colour.
- **The image gallery is a grid of pictures with an add tile at its
  end.** The devices that use the gallery show as chips. Removing a
  gallery is among the dangerous actions at the end of its page.
- **The character card is a glass card with the whole figure, the
  assistant's name, its wake phrase and a chip,** "Household assistant" or
  "Personal assistant". It stands beside the settings of the assistant and
  stays in view while they scroll.
- **The launcher's search line has a row of chips under it,** the person's
  four areas and All. The list shows "Running now" first, then every
  action with its keys at the end, and the highlighted row shows Enter.
  The foot has the person at its left and the keys of the view at its
  right.
- **The action panel is a menu of more actions in groups:** what every
  item can do, what this kind can do, and Delete last, in the danger
  colour. With a keyboard each action shows its Ctrl key; by touch it is
  the menu of a held row, without keys.
- **A clipboard item is a row with the icon of its kind, its first words
  and when it was copied,** and a pin on a pinned one. In the launcher a
  preview beside the list shows the whole content and where it came from.
- **The person picker shows people as large avatars in their rings.**
  Choosing one in the account switch asks for their passcode, with Show
  and Hide.
- **The Timeline is a rail with the times at its left.** What is coming is
  above a "Now" mark and what happened is below it, dimmed.
- **A request in the admin panel's log is an item of the list with a small
  strip of its steps under it, the slowest step in the accent.** The page
  of one request shows every step as a bar on a line of time, with its
  name and how long it took.
- **The audit log has one entry per change:** the person's avatar, what
  changed in plain words, the old value struck through and the new one,
  who and when, and Undo at its end or the reason where it cannot be
  undone. Filter chips above are for the person, the kind of thing and
  the time, and a label marks each day.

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
- **The whole character may stand out in a row.** It is taller and wider
  than the icons of the rows around it.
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
- **The Talk button of the voice page is a pill with the word.** It is
  the round button's one wide form, and as high as a control.
- **The dots of a set-up show three things:** a step that is done is
  filled, the step now is longer, and a step to come is an open ring.
- **A banner has a line in the colour of its kind under it.**
- **A person's chip draws its own small ring.** A photo in an avatar has
  a gap between it and the ring.
- **The text of the chat is 13, 15 or 17,** and 12, 13 or 15 when
  compact.
- **The mockups are drawn from the component library.** They were drawn
  again from it once the core components were approved, and the owner
  agreed to the redraw.

## A page for every shared element

Every element that is used across the clients gets its own drawn
example: each kind of button, field, toggle, chip, row, card, sheet,
menu, bar and so on, in each of its states. They are in
[the component library](components/README.md), which is built up in
three levels: the core components, the components composed from them,
and the screens. The core components are approved.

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

- Reading: batches of four means four components per review round, with
  their questions asked four at a time.
- Reading: where a client cannot blur what is behind a sheet, it shows
  the dim layer without the blur.
- Reading: the snoozed line names the kind of the notification in one
  word, taken from its source (Reminder, Email, Question, List), and the
  time in the person's own clock format.
- Reading: the owner wrote the timer's buttons as "Running: pause, +1
  minute, cancel; Paused: resume, +1 minute, cancel; Ringing: stop, +1
  minute, restart; of course capitalised the first character of the
  words." The reading: the button reads "+1 minute" with the plus sign,
  not "Add 1 minute"; Cancel and Restart are quiet buttons, and Restart
  starts the timer again at its full time.
- Reading: "a setting group that expands" means any part that hides a
  changed setting until it is opened: a folded group, and a row that
  leads to a page with the change inside. Each carries the dot after its
  name.
- In the accent picker, is “Follow the household” a radio choice or a
  chip? Drawn on [the accent picker
  page](components/composed/accent-picker.html).
  Suggested answer: A radio choice.
- Are the account switch, the “Not Alex?” menu and the person and device
  pickers of A2UI one component, the person picker? Drawn on [the person
  picker page](components/composed/person-picker.html) as one component in
  two forms; the other reading is three components: an account switch, a
  person menu and a card chooser for people and devices. The device boxes
  are drawn as a variant of the same row; a device is not a person, so it
  could be a component of its own.
  Suggested answer: Yes, in two forms: a row of photos, and a menu.
- Email, note, device picker, feedback preview and media player cards of
  A2UI have no design. They need previews approved before anyone builds
  them. What do they look like?
- Should the tablet's welcome step have the languages and the language
  chip? The admin panel design says the language is chosen on the welcome
  step, but the tablet mockup has none. Drawn on [the set-up pane
  page](components/composed/setup-pane.html).
- How large is the character in a card?
  Suggested answer: The whole figure is about 36 high, and about 29 when
  the card is compact.
- What ground does a card have inside a glass column?
  Suggested answer: The ground of a control with a hairline, not glass
  on glass.
- How does a card sit inline in a chat?
  Suggested answer: On a plain surface, at most 80% of the width, like a
  bubble.
- Does the large card carry a soft tint of the accent?
  Suggested answer: Yes, over the backdrop. In a glass column it has the
  column's plain ground.
- How large is the number of a large timer?
  Suggested answer: The display size, 34.
- How strong is the outline a lifted card leaves?
  Suggested answer: A little stronger than a hairline, since the dim
  layer lies over it. Still faint, especially in dark.
- How wide is a sheet?
  Suggested answer: A card sheet at most 384, a form sheet at most 448,
  and the leave sheet at most 320. On a narrow screen it keeps 12 from
  both edges.
- Does the lower sheet with a grab handle also have an X?
  Suggested answer: Yes, both.
- What is a sheet where glass cannot be blurred?
  Suggested answer: Solid, not see-through, because rows showing through
  clash with its text.
- How high above the bottom does a sheet sit during a call?
  Suggested answer: Above the call buttons, about 112 from the bottom,
  set by the screen.
- How high can the lower sheet grow?
  Suggested answer: At most 85% of the screen, then it scrolls inside.
- Does a touch outside the leave sheet, Esc or a swipe down mean Stay?
  Suggested answer: Yes.
- How does a page make room for the save bar?
  Suggested answer: The bar takes no room when hidden. While it is
  shown, the page gets room at its foot as high as the bar, so the last
  setting can scroll clear of it.
- What does the save bar say while home cannot be reached?
  Suggested answer: The count, with a second line “Save keeps them on
  this device”. After Save the bar goes, and each changed setting
  carries the “Waiting to send” mark.
- What happens to Discard while saving?
  Suggested answer: It is dimmed, and the count stays until saving is
  done.
- What sits at the end of the top bar when a person has drilled in?
  Suggested answer: One small quiet action such as Edit. When there is
  also a count of waiting changes, the count wins and the action moves
  into the page.
- Where does the wait line sit on a narrow screen?
  Suggested answer: Under the pill, as wide as the pill less 20 at each
  side.
- Does the banner push the content down or lie over it?
  Suggested answer: It pushes the content down.
- The avatar and the back link in the top bar are 32 high, under the 44
  of a touch control. Is that right?
  Suggested answer: 32 drawn, with the whole end of the bar as the touch
  area. That last half is the lead's suggestion and was not on the
  drawing.
- Is the tab bar thick or thin glass?
  Suggested answer: Thick, as in the phone mockup. The save bar above it
  is thin.
- Is the tab bar bright or dimmed while it is being changed?
  Suggested answer: Bright, above the dim layer, so the slots can be
  seen and touched.
- What if an area has a count and also a dot?
  Suggested answer: Each button shows its own mark. A count replaces a
  dot on the same button.
- How long may the name of an area be on the tab bar?
  Suggested answer: One line, cut with dots.
- How far is the tab bar from the edges?
  Suggested answer: 8 at the sides and 12 under it. The bar is 62 high.
- Does a narrow screen keep the icon box, avatar or character of the
  page head?
  Suggested answer: No.
- How large is the title of a page?
  Suggested answer: 34 when roomy, 22 when compact.
- How large is what stands in front of the title of a page?
  Suggested answer: 44.
- How are “Follows the household” and “Later” shown on a setting?
  Suggested answer: A small chip after the name, the first with a house
  icon.
- When does a settings group lay its fields in two columns?
  Suggested answer: Only a group that asks for it, and only while it is
  520 wide or more. Toggles, sliders and rows that drill in always take
  the full width.
- What ground does a settings group have inside glass?
  Suggested answer: The ground of a control, with its fields on the
  solid glass ground.
- Should a bar over text be more solid where glass cannot be blurred?
  Drawn: the usual flat glass, through which the settings under the bar
  show faintly.
- What does the all-areas sheet do while the tab bar is being changed?
  Suggested answer: Done and no X while changing the bar. A touch on the
  dimmed area closes the sheet while browsing and does nothing while
  changing.
- What happens when an area is put in a slot of the tab bar?
  Suggested answer: The old area loses its accent ground at once and the
  new one gains it.
- Is the wait line shown while home cannot be reached?
  Suggested answer: No, the banner replaces it.
- How does a conversation say that home cannot be reached, when the
  banner already does?
  Suggested answer: One line in the danger colour after the last bubble,
  “Juno cannot reach home right now.”, with the chat bar off.
- Does the household tablet show the count of waiting changes?
  Suggested answer: No, only the banner.
- What do empty places say?
  Suggested answer: One short sentence each, such as “No timers yet.”
- How is the chosen row of the list column shown?
  Suggested answer: The chosen row keeps its word in the text colour.
- Are the list column and the page plain, not glass?
  Suggested answer: Yes, plain.
- How wide is the side bar?
  Suggested answer: 240 when roomy and 216 when compact. The rail of
  icons is 64 and 56. An item is as high as a control.
- What does the search do in the rail of icons?
  Suggested answer: It is an icon. A touch opens the full side bar with
  the search field in focus.
- What is shown of the person at the foot of the side bar?
  Suggested answer: The avatar, name and role in the admin panel. In the
  app only the avatar and name.
- Does a locked item of the list column open?
  Suggested answer: Yes, with a small lock at its end. Its page can be
  read but not changed.
- How wide is the list column?
  Suggested answer: 272 when roomy and 248 when compact.
- In the side bar of a personal device, the four areas a person pins are
  marked with a pencil, but no mockup draws it. How does editing them
  work there?
  Suggested answer: The pencil turns into Done and each of the four gets
  a number, like the slots of the tab bar. A touch on one chooses it,
  and a touch on an area under All areas puts it there.
- How does a card at the top right show that it needs an answer?
  Suggested answer: A small warning-coloured chip “Needs an answer”
  where the time would be. The card stays on screen.
- What does an expired notification look like?
  Suggested answer: A chip “Expired” and the whole card dimmed.
- How large is a notification card?
  Suggested answer: 340 wide and 72 high, 68 when compact, 8 apart. The
  edges of the deck are 12 apart.
- How is a new notification marked in the Overview on a narrow screen?
  Suggested answer: A chip “New” at the end of its row, on a soft accent
  ground.
- What ground do the items of Notifications have?
  Suggested answer: Plain cards on the page on a wide screen, glass
  cards over the backdrop on a narrow one.
- How wide is the list of Notifications on a wide screen?
  Suggested answer: At most 640, at the left of the page.
- What does Notifications say when it is empty?
  Suggested answer: “You are all caught up, and nothing is running.” An
  empty section says “Nothing needs you right now.”
- How are the days of Settled named?
  Suggested answer: Today, Yesterday, then the date, such as “Friday 27
  November”.
- How does a person move a notification by hand?
  Suggested answer: A menu on the row (held, or right-clicked): Snooze
  until later, Mark as settled, Move to..., which lists the three
  sections.
- How is a refused change shown in Notifications?
  Suggested answer: A large card in Needs attention: “Milk was not
  changed. Sam changed it first, so Sam's value stands.”, with the two
  values “Yours” and “Stands” side by side and the buttons “Keep Sam's”
  and “Use mine”.
- What does the head of Notifications on a wide screen hold besides the
  title and the chip that counts what needs the person?
  Suggested answer: A bell in front of the title, and the sentence
  “Questions, reminders and what is running.”
- Does the word typed to confirm a dangerous action have to match in
  capitals?
  Suggested answer: No, “reset” works.
- When does the field of a dangerous action say the word is wrong?
  Suggested answer: Only once a whole wrong word is typed.
- What does the danger button look like when it works?
  Suggested answer: Filled in the danger colour, and grey while it does
  not work yet. (The core danger button is coloured words only.)
- May only one dangerous action be open at a time?
  Suggested answer: Yes. Opening another closes the first.
- What does the chat bar do while home cannot be reached?
  Suggested answer: The field and send are off, and the field says
  “Cannot reach home right now”.
- Does the chat bar have a microphone button that starts a call?
  Suggested answer: Yes, a small round button at the start of the bar,
  not in the accent.
- How does the chat bar's shape change when it grows past one line?
  Suggested answer: Its fully round ends become large round corners, and
  send stays at the foot.
- How does a conversation show that the assistant listens?
  Suggested answer: A quiet ear icon and “Listening…” under the person's
  last bubble.
- How is a message shown that was not sent?
  Suggested answer: The bubble, the note “Not sent” and a small Try again
  button under it, at the person's side.
- How wide is a large card in a conversation?
  Suggested answer: The full width of the thread.
- What does an empty conversation say?
  Suggested answer: “Say something, or type below.”
- Does a long conversation fade at the top where it scrolls away?
  Suggested answer: Yes, over 20.
- How does the advanced mode show that a screen was composed and which
  tools were used?
  Suggested answer: A small line under the assistant's bubble: “Screen
  composed. Tools: timers, clock”.
- How much of the column may cards take?
  Suggested answer: At most 45 percent of its height, then they scroll.
- Does the call header have a ground?
  Suggested answer: A small glass ground only over a wallpaper, none over
  our own backdrop.
- Which colour has the dot of the state line?
  Suggested answer: The accent while listening, speaking, thinking and
  asking; grey while closing; the danger colour while muted.
- Which states show the time of the call?
  Suggested answer: Only Listening.
- How large is the call header on a tablet?
  Suggested answer: The name in the title size and the state line in the
  body size.
- Which size have the round buttons on each screen?
  Suggested answer: Regular on a phone and on the voice page, large on a
  tablet, small in the folded call. The captions button is the same size
  as the others on its screen.
- Which call buttons work while home cannot be reached?
  Suggested answer: Only Chat. Mute, End and Captions are off.
- How high is the folded call?
  Suggested answer: 62, with the whole figure 44 high and small Mute and
  End buttons. It takes the place of the top bar.
- What does the line of captions look like?
  Suggested answer: On a small glass ground between the figure and the
  buttons, at most 320 wide, the words of the moment in full strength
  and the words already said lighter.
- What does a touch on the person's chip during a call offer? The tablet
  design says a wrong match is only reported. Two ways are drawn: a list
  of the other people and Guest to choose from, or one item “Carry on as
  a guest”.
- Does the stage of the household tablet have the captions button, and
  where is it?
  Suggested answer: Yes, since the household has the same controls, at
  the top right of the figure's side.
- How large is the text of a glance bar?
  Suggested answer: The title is 17 and the second line 13.
- What does the bar of a ringing timer carry?
  Suggested answer: A small Stop button.
- How does an urgent glance bar look?
  Suggested answer: It takes the accent, not the danger colour.
- Does a tablet with one assistant show the dots under the figure?
  Suggested answer: No. One assistant shows no dots.
- How does the idle shelf behave at night?
  Suggested answer: It fades in steps as the room darkens and is gone at
  the darkest.
- How wide and how thick is the set-up pane?
  Suggested answer: One pane for every client, 384 wide (320 compact),
  thick glass, inset 12 from the edges on a phone.
- Does the welcome count among the dots of the set-up steps?
  Suggested answer: Yes. The welcome is the first of five dots.
- When can Continue be pressed on the code step?
  Suggested answer: Continue is off until all six code boxes are filled.
- Where does the preview of the accent picker sit?
  Suggested answer: Beside the picker from 620 wide, and under it when
  narrower.
- What does the accent picker do when text may be hard to read in the
  chosen colours?
  Suggested answer: It shows a warning the person may keep: “Text may be
  hard to read in these colours. You can keep them.”
- Reading: when an own colour is set, the link under the pairs of the
  accent picker says “Change your own” in place of “Make your own”.
- How large is the ring of the colour wheel?
  Suggested answer: 176 across (136 compact), on every screen.
- How far do the arrow keys move a handle of the colour wheel?
  Suggested answer: 5 degrees, or 20 with Shift.
- How large are the drawings of the device preview?
  Suggested answer: One size everywhere: the phone 72 by 128 and the other
  three 128 by 92.
- Does the list of requests mark a request that composed a screen?
  Suggested answer: Yes, a small sparkle in the accent after the name on
  the row, and a line with a link on the page of the request.
- How does a failed request show in the log of requests?
  Suggested answer: The word Failed in the danger colour.
- What does a change that was undone look like in the audit log?
  Suggested answer: It stays in the list, dimmed, with the word Undone,
  and a new entry says “Alex undid: …”.
- Can an undo in the audit log itself be undone?
  Suggested answer: No. The entry of the undo has no button. To go back,
  the person makes the change again, as a new change with its own Undo.
- In the image gallery, how is a picture removed or put first?
  Suggested answer: With a pointer, pointing at a picture or giving it
  focus shows a small round remove button on its corner. On touch, holding
  a picture opens a small menu: Move first, Remove. Removing asks no
  question: the picture goes at once and a line under the grid offers
  Undo. There is no drag to reorder, since the pictures change by
  themselves.
- In the image gallery, how does the progress of an upload show?
  Suggested answer: A tile of its own after the pictures and before the
  add tile, with the picture dimmed, the word “Adding” and the thin line
  filling as it goes. A picture that fails stays as a tile that says
  “Could not add it” with Try again.
- What does an empty image gallery show?
  Suggested answer: The add tile alone with one sentence beside it (under
  it on a narrow page): “No pictures yet. Add some, and the devices that
  use this gallery will show them.” A device that uses an empty gallery
  shows the plain backdrop until a picture is added.
- What does the character card show while its assistant talks?
  Suggested answer: The idle figure always, and while the assistant talks
  somewhere one extra line, “Talking now on Kitchen tablet”, with a green
  dot. The line goes when the talk ends.
- How large is the character card beside the settings?
  Suggested answer: 280 wide (248 compact), top-aligned with the first
  group, and 16 from the top while it stays in view as the settings
  scroll.
- Where does the character card sit on a narrow page?
  Suggested answer: Above the settings, full width and lying across: the
  figure at the start (40 wide), and the name, phrase and chip beside it,
  about 100 high.
- How does the keyboard travel between the search line, the area chips
  and the list of the launcher? Drawn on [the launcher head
  page](components/composed/launcher-head.html).
  Suggested answer: The keyboard stays in the line while Up and Down
  move the highlight in the list, and they work from a chip too. Tab
  goes from the line to the first chip and on through them, and from the
  last chip, All, back to the line. Left and Right move between the
  chips, with no wrap. Enter on a chip opens the area and the keyboard
  goes back to the line. Esc steps back one level at a time: it clears
  the words, then leaves the area, then closes the launcher.
- What does the launcher show when a typed word matches nothing? Drawn
  on [the launcher results
  page](components/composed/launcher-results.html).
  Suggested answer: One sentence, “Nothing matches “zxq”.”, and under it
  one highlighted row, Ask Juno with the words and Enter on it, so the
  keys do not change. The other choice is the sentence alone, saying
  that Enter asks the assistant. When home cannot be reached the row is
  off and says it needs home.
- Which hints does the foot of the launcher show in the settings and in
  talking, and does Esc in talking go back to the search or close the
  launcher? Drawn on [the launcher foot
  page](components/composed/launcher-foot.html).
  Suggested answer: In the settings: Enter Open and Esc Back, and while
  a search is typed Esc Clear. In talking: Enter Send and Esc Back, to
  the search, as the earlier mockup says. A new line in the field (Shift
  with Enter) gets no hint.
- Where does the count of changes waiting to be sent go in the launcher
  while home cannot be reached? Drawn on [the launcher foot
  page](components/composed/launcher-foot.html).
  Suggested answer: In the foot, right after the person's name, as a
  warning chip with a crossed cloud and “3 waiting”, so the person and
  their state sit together and the hints keep the end. The other choice
  is the same chip at the end of the search line in the head. The count
  cannot be pressed and has no hint of its own; the words of a single
  waiting change stay on its row.
- What happens to the hints of the launcher's foot when the window is
  too narrow for all of them? Drawn on [the launcher foot
  page](components/composed/launcher-foot.html).
  Suggested answer: They drop from the end, the least important first:
  Esc, then Ctrl K, and Enter stays last. The name is cut with dots
  before any hint drops. The other choice is to shorten a hint to its
  key alone.
- Does a search inside an area of the launcher, such as the clipboard,
  fall back to asking the assistant when nothing matches? Drawn on [the
  launcher results page](components/composed/launcher-results.html).
  Suggested answer: No. It says “Nothing on the clipboard matches
  “zxq”.” and offers no row. Only the main search falls back to the
  assistant.
- What does the banner for home out of reach say in the launcher? Drawn
  on [the launcher head page](components/composed/launcher-head.html).
  Suggested answer: The shortened “Home cannot be reached. Copy from
  14:02.” with Try again, since the launcher is narrow. The other
  clients say “Showing the copy from 14:02.”
- Does the action panel have a search line? Drawn on [the action panel
  page](components/composed/action-panel.html).
  Suggested answer: Only where it holds more than eight actions, such as
  a text with the actions that modules add: a line at the top, where
  typing narrows the list and the first match is highlighted. With eight
  or fewer there is no line. By touch the line is left out. The other
  choice is a search line always.
- How does the action panel show an action that cannot work now, such as
  while home cannot be reached? Drawn on [the action panel
  page](components/composed/action-panel.html).
  Suggested answer: The action is dimmed, cannot be reached with the
  arrow keys and its key does nothing, and a second line under its name
  says why, with a crossed cloud: “Home cannot be reached”. The other
  choice is the dimmed action alone, with no reason.
- Which keys do the timer's own actions have in the action panel? Drawn
  on [the action panel page](components/composed/action-panel.html).
  Suggested answer: Ctrl and Space for Pause, which also resumes; Ctrl
  and the plus sign for Add 1 minute; and Cancel the timer takes Ctrl
  and Backspace, as Delete does. The wording of Cancel follows the timer
  card.
- How wide is the action panel? Drawn on [the action panel
  page](components/composed/action-panel.html).
  Suggested answer: 320 wide, and the menu of the tray icon, which is
  the same menu, 256.
- What happens to a long action name in the action panel? Drawn on [the
  action panel page](components/composed/action-panel.html).
  Suggested answer: By touch a long name wraps onto a second line. With
  a keyboard it is cut with dots on one line.
- How does the sheet of a clipboard item look while home cannot be
  reached? Drawn on [the clipboard item
  page](components/composed/clipboard-item.html).
  Suggested answer: Send to a device is dimmed, since it needs home. The
  reason is given in the action panel; the sheet only dims the button.
  Everything else works on this phone.
- Is an item copied from a password manager hidden? Drawn on [the
  clipboard item page](components/composed/clipboard-item.html).
  Suggested answer: Yes. Its row shows a lock and the word “Hidden”, and
  the preview and the sheet show dots with Show and Hide at the end of
  the field. Show lasts while the item is open. The item says it is kept
  on that computer only and is not synced. The other choice is to show
  every item as it is.
- Where do pinned clipboard items sit in the list? Drawn on [the
  clipboard item page](components/composed/clipboard-item.html).
  Suggested answer: They stay in time order and carry the pin mark. The
  other choice is a Pinned group above the newest.
- Which actions does the sheet of a clipboard item hold? Drawn on [the
  clipboard item page](components/composed/clipboard-item.html).
  Suggested answer: Six, in this order: Copy (the primary button), Open,
  Save to a file, Pin, Send to a device and Delete.
- How many lines does the row of a clipboard item have? Drawn on [the
  clipboard item page](components/composed/clipboard-item.html).
  Suggested answer: Two on a phone: the text, and under it where and
  when it came from. In the launcher one.
- How does the person picker hold many people and long names? Drawn on
  [the person picker page](components/composed/person-picker.html).
  Suggested answer: The row wraps, three to a line, in the window and in
  the card. After three lines it stops growing and scrolls inside, with
  a fade at the cut. A name that is too long is cut with dots on one
  line. A search field for a very long list is left out for now.
- How does a card that asks for a person or a device take its answer?
  Drawn on [the person picker
  page](components/composed/person-picker.html).
  Suggested answer: Always with a Done button (Send for a device), which
  is off until one is chosen, so a wrong touch can be undone and one and
  several behave the same. Several chosen look like one chosen, with the
  line “Choose one or more” and no tick. A guest is offered as the last
  choice, only where guests are allowed. The passcode is asked after a
  person is chosen, in the same window and every time in the account
  switch, even for the person who signed in a moment ago; where no
  passcode is used, as on a tablet or in a call, the row alone is the
  choice. The “Signed in” line is only in the account switch.
- How wide is the person picker on a narrow and on a wide screen? Drawn
  on [the person picker page](components/composed/person-picker.html).
  Suggested answer: The account switch is a window 320 wide everywhere,
  three people to a line. On a narrow screen the picker of a card is in
  the lower sheet and wraps three to a line; on a wide screen it is in
  the centred card sheet, with the row centred. A wide sheet does not
  grow to hold five people on a line.
- What does the Timeline show on an empty day? Drawn on [the timeline
  page](components/composed/timeline.html).
  Suggested answer: The Now mark stays, with one sentence under it:
  “Nothing has happened today, and nothing is coming.” With only the
  past empty the sentence under Now says “Nothing has happened yet
  today.” With only what is coming empty, nothing is said. The other
  choice drops the Now mark and shows the sentence in the middle of the
  screen.
- How does the Timeline sit on a wide screen? Drawn on [the timeline
  page](components/composed/timeline.html).
  Suggested answer: As one column of at most 640 on a plain page beside
  the side bar, with the cards plain and a page head above; the rail and
  the times stay the same. Two days side by side are left out.
- Where does the Timeline open, in which order does it run within each
  side of the Now mark, and how is a day marked? Drawn on [the timeline
  page](components/composed/timeline.html).
  Suggested answer: It opens at Now. Each side runs newest first. A day
  is marked by a label in the card column, and the rail runs on. The
  other choices are oldest first, opening at the top, and a label across
  the whole width.
