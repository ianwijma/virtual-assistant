# Components

The shared components and how they behave. Part of
[the visual design](README.md).

Status: started. The example components are agreed as the base for the
rest. The core components are drawn in
[the component library](components/README.md) and wait for review.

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
  dimmed, like a modal. The sheet floats over the middle of the list and has a
  button to close it. It has room for the whole content, such as every
  item of a list, and for larger buttons. The row it came from leaves a
  faint outline, so that it is clear where the sheet came from. This is
  "List of rows, sheet in the middle" on
  [the third card board](examples/card-board-3.html).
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
| Home cannot be reached | A slim plain bar under the top bar that says so, with the time of the saved copy and a button to try again |

- **A changed setting is saved with a Save button.** A changed field
  carries a small dot in the accent. A bar at the bottom of the page
  says how many changes are not saved, with Discard and Save. This holds
  in the admin panel, the desktop settings and the app. This is "A Save
  button" on [the saving board](examples/saving-board.html).
- **Leaving a page with unsaved changes asks first.** A small sheet
  offers Save, Discard and Stay.
- **The count of changes will open a list of them,** each with its value
  before and after. This comes after the first designs, possibly before
  the first release.
- **What needs home looks as usual while home cannot be reached.** A
  change is kept on the device and marked "Waiting to send", and the top
  bar counts the changes that wait. A timer runs on the device and is
  sent when home is back. An assistant that is opened says in one line
  that it cannot reach home. This is "Usable, sent later" on
  [the offline actions board](examples/offline-actions-board.html).
- **When two people changed the same thing, the first change stands.**
  The second person is told that someone else changed it, as an error.
- **The app stays usable while home cannot be reached.** It works from
  its saved copy. What needs the server does not work, and the rest does.
  This is "As quiet as possible" on
  [the states board](examples/states-board.html). See
  [clients](../technical/clients/README.md).
- **Resetting an app or a device is in its settings, in a section of its
  own for dangerous actions.** This holds for every client, the voice
  page included.
- **A dangerous action asks and then acts at once.** It does not go
  through the Save bar.
- **When changes that waited have been sent, their marks and the count go
  away.** Nothing else is said.
- **The chat's history shows that a screen was composed, and which tools
  were used, only in an advanced mode.**
- **A sheet with unsaved input asks before it closes by a touch outside
  it.**
- **A card that was asked for stays large for 10 seconds.** The time is
  set for the household, and a device can differ. Its large form is the sheet that a touch opens.
- **The next components are the ones the mockups need:** the launcher's
  search and results, a sheet, a menu, the tab bar and the side bar, a
  table for logs, the chat, and each card of the A2UI catalog.
- **The text of the chat has three sizes,** small, medium and large, with
  medium at first. Small fits more on the screen; large can be read
  without glasses.

## A page for every shared element

Every element that is used across the clients gets its own drawn
example: each kind of button, field, toggle, chip, row, card, sheet,
menu, bar and so on, in each of its states. They are in
[the component library](components/README.md), which is built up in
three levels: the core components, the components composed from them,
and the screens. The core components are drawn and wait for review.

## The examples

They are on [the example components page](examples/components.html), in
light and dark, built from [components.css](examples/components.css).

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

- What does a slider look like: a thin track with a round knob, a thick
  track that fills, or a thin track with its steps marked? The three
  are on [the slider page](components/core/slider.html);
  the page uses the first.
- Is there also a square checkbox for choosing several things in
  settings, or is the round tick the only one, or does each option get
  a toggle? See [the checkbox
  page](components/core/checkbox.html).
- How is the chosen accent swatch marked: a ring in the text colour, a
  ring in its own accent, or a small tick? See [the swatch
  page](components/core/swatch.html).
- How is the swatch for an own colour drawn: a plus, or a ring of hues?
  See [the swatch page](components/core/swatch.html).
  
- Is a link underlined in the text colour, or in the accent at a
  heavier weight? The mockups draw both. See [the link
  page](components/core/link.html).
- Is the back link plain text with an arrow, a small pill with a
  ground, or an arrow alone in the accent? The mockups draw all three.
  See [the link page](components/core/link.html).
  
- Does a menu have thin lines between its items, as on the phone's
  mockup, or none, as on the desktop's? See [the menu
  page](components/core/menu.html).
- On a phone, does a select open as a menu under its field, or as a
  sheet from the foot of the screen? See [the select
  page](components/core/select.html).
- How does a value that can be read and copied but not changed look: a
  dashed outline, plain text, or a solid ground? See [the text field
  page](components/core/field.html).
- How does a muted microphone look: a pressed button with a slash and
  the word Muted, an accent fill with the word Unmute, or a slash in
  the danger colour? See [the round button
  page](components/core/round-button.html).
- How are the dots of a set-up drawn: done, now and to come; only the
  step now drawn long; or only the step now in the accent? The mockups
  draw all three. See [the progress
  page](components/core/progress.html).
- Does a banner have a line in the colour of its kind under it, as on
  the phone's mockup, or only its dot, as on the tablet's and the
  desktop's? See [the banner
  page](components/core/banner.html).
- Does a person's chip draw its own small ring, or hold the smallest
  avatar and grow to fit it? See [the chip
  page](components/core/chip.html).
- Does a photo in an avatar have a gap between it and the ring, as on
  the phone's mockup, or none, as in the account switch? See [the
  avatar page](components/core/avatar.html).
- Are these new tokens agreed: a small control of 32 (24 when compact),
  a large control of 52 (40), and a small icon of 18 (14)? They are
  used on [the button page](components/core/button.html)
  and by most components.
- Do the sizes that the components had to work out become tokens as
  drawn: the toggle, the slider's track and knob, the swatch, the
  avatars of 24, 32, 44 and 64, the large round button of 76 (64 when
  compact), the least width of a menu of 200, and the half second
  before the waiting line shows? Each page lists its own under
  Measures.
- Are the three sizes of the chat's text 13, 15 and 17 (12, 13 and 15
  when compact)? See [the bubble
  page](components/core/bubble.html).
- Is the Talk button of the voice page a pill with a word, as in its
  mockup, or a round button with a microphone, as on [the round button
  page](components/core/round-button.html)?
- Over a photo, does the word under a round button get a small glass
  ground so that it can be read? It is drawn that way on [the round
  button page](components/core/round-button.html).
  
- Does a choice drawn as a card show a radio as well as its outline, so
  that the choice is not shown by colour alone? It is drawn that way on
  [the radio page](components/core/radio.html).
  
- Does a password field show and hide its value with the words Show and
  Hide, or with an eye icon? It is drawn with the words on [the text
  field page](components/core/field.html).
- Does the knob of a toggle widen a little while it is pressed? It is
  drawn that way on [the toggle
  page](components/core/toggle.html).
- Are the mockups drawn again from the component library once it is
  approved, so that the first example components can go?
