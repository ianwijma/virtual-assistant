# Components

The shared components and how they behave. Part of
[the visual design](README.md).

Status: the core components are approved by the owner. They are drawn
in [the component library](components/README.md). The components
composed from them come next.

## Design

- **Every component is built from the [tokens](tokens.md) only.**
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
| Home cannot be reached | A banner under the top bar that says so, with the time of the saved copy, where there is one, and a button to try again. It wraps where it is narrow |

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
- **A dangerous action asks and then acts at once.** It does not go
  through the Save bar.
- **When changes that waited have been sent, their marks and the count go
  away.** A refused change is the one exception: it is in Notifications.
- **The chat's history shows that a screen was composed, and which tools
  were used, only in an advanced mode.**
- **A sheet with unsaved input asks before it closes by a touch outside
  it.**
- **A card that was asked for stays large for 10 seconds.** The time is
  set for the household, and a device can differ. Its large form is the sheet that a touch opens.
- **The next components are the composed ones:** a card, a sheet, the
  launcher's results, the tab bar and the side bar, the bar that saves
  settings, the chat bar, a table for logs, an image gallery, the accent
  picker, and each card of the A2UI catalog.
- **The text of the chat has three sizes,** small, medium and large, with
  medium at first. Small fits more on the screen; large can be read
  without glasses.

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

None at the moment.
