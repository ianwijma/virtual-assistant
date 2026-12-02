# Household tablet

How the look applies to a tablet in a room, in kiosk mode. Part of
[the visual design](README.md). What it does is in
[the technical design](../technical/clients/household-tablet.md).

Status: agreed.

## Design

- **A household tablet is at most about four years old:** an iPad, or an
  Android tablet on Android 13 or later. Amazon Fire tablets are not
  supported. See
  [household tablet](../technical/clients/household-tablet.md) and
  [phone and tablet app](../technical/clients/mobile.md).
- **While nobody uses it, the tablet shows the wallpaper,** such as a
  family photo, with three things on it: a large clock, a few small
  glance bars, and the assistant's figure.
- **A slim glass shelf runs along the bottom of the screen.** The glance
  bars sit in it and the figure stands on it. The bars are at
  the right of the shelf and the figure stands on its left end. The clock
  is large at the top left, on the photo. The rest of the photo stays
  clear. This is "Shelf with bars, clock above" on
  [the third tablet idle board](examples/tablet-idle-board-3.html).
- **A glance bar is a small, flat rectangle** with one fact worth a
  glance: an alarm, a running timer, an urgent item, a chosen list. It
  is a [card](components.md) in its closed form.
- **A tablet with several assistants shows one figure at a time.** Small
  dots under it show that there are others. This is "One at a time" on
  [the idle figures board](examples/idle-figures-board.html).
- **The figure lives on the idle screen.** There is no written hint of
  how to call it, since a tablet can have several assistants, each with
  its own wake word.
- **The conversation closes after 20 to 30 seconds without speech,** and
  the idle screen returns. The time is set for the whole server, and
  may also be set per device.
- **When an assistant is active it stands on a stage.** See
  [assistant visuals](assistant-visuals.md).
- **In the dark the tablet follows the light in the room, on one
  screen.** The darker the room, the darker the same idle screen
  becomes: the photo is dimmed and the figure sleeps, and when the room
  is fully dark everything is black except the clock. The clock is
  always shown. It is one screen whose parts change, so the change is
  smooth.
- **An iPad may use its camera as a light meter.** This needs the camera
  permission, and the system's camera indicator shows while a photo is
  taken. See
  [household tablet](../technical/clients/household-tablet.md#dark).
- **How dark it gets can be set.** A tablet can be set to stop with the
  figure asleep and never go fully black, such as in a living room. What
  drives the darkening can be set too: the light in the room, or hours.
  This can be set per tablet. These are the two night screens on
  [the idle figures board](examples/idle-figures-board.html).
- **Low-power mode is that same screen at its darkest:** black, with a
  dim clock and no glass. See [glass](glass.md).
- **Nothing marks the pinned areas as set by an admin.** The pencil to
  change them is left out.
- **When home cannot be reached, a bar across the top of the screen says
  so.** The rest of the screen becomes a little smaller to make room.
- **A household tablet has the Overview, with the "Talk to Juno" card on
  top.** It shows household items only. An item may carry a person's name
  but no personal content. What a shared device may show is in
  [notifications and
  routing](../technical/server/notifications-and-routing.md#household-devices).
  The side bar has no pencil and no person at its foot. This is "A" of
  question 6 on [the overview and timeline width
  board](examples/overview-timeline-width-board.html).
- **The Timeline of a household tablet follows the same rule as its
  Overview:** it shows household items only, which may carry a person's
  name but no personal content.
- **The Overview of a household tablet has no Settled section.** It shows
  what needs attention and what is running.
- **Text is sized to be read from across a room.**
- The designs these came from are on
  [the tablet idle board](examples/tablet-idle-board.html) and
  [the tablet board](examples/tablet-board.html).
- **The figure on the idle screen changes by a touch on the dots.** It
  does not change by itself unless that is switched on, for the
  household or for one device, and then it
  changes every 10 to 15 minutes. This leaves a character free to play
  an idle animation. The assistant that was used last is shown first.
- **The clock shifts a little now and then,** to protect the screen.
- **A tablet that cannot measure the light uses the time of day,** with
  hours that can be set.
- **For the dark, a tablet's settings hold which of the two screens is
  used and the hours.**
- **The time before a conversation closes is 30 seconds at first.**
- **The character shows that the conversation is about to close,** by
  winding down.
- **The shelf holds up to three glance bars, the most pressing ones:**
  alarms first, then urgent items such as approvals and notifications
  that need attention, then one or two household lists chosen for this
  tablet. An admin can pin a bar for each device, and the household can
  set a default. The tablet shows its kinds, order and pinned bar as set
  for it.
- **The conversation column is empty until something is said,** with one
  quiet line. A muted microphone is slashed, in the danger colour on a solid
  ground, with the word Muted under it. The character goes darker, as if the
  lights went off, and stands still.
- **The column shows as many rows as fit and then scrolls.** A card has
  one primary action and at most one other; the rest is in its sheet.
- **A wrong match of a voice is reported by touch or by voice.** A touch
  on the chip with the name, or saying so, reports the match as wrong. It
  does not offer other people to choose from. See
  [speaker identification](../technical/voice/speaker-identification.md).
- **No countdown is shown before a conversation closes.** The character
  winding down is the sign.
- **A question to approve that is not answered** when the conversation
  stops counts silently as No if it is personal. Any other approval stays
  in Notifications, under what needs attention, until it is answered.
  See [approvals](../technical/server/approvals.md).
- **A voice that is not recognised carries on as a guest,** with a Guest
  chip, only when the assistant is a guest assistant and guests are
  allowed on that device and in the household. Otherwise the assistant
  says that it cannot help.
- **Anyone at the tablet can change the comfort settings:** volume,
  brightness, the size of the chat's text and how dark it gets. A
  recognised household member, not a guest, can also choose which
  household lists the glance bars show, by voice or in settings.
  Everything else is for an admin.
- **The shelf has the dots that switch between the figures at its left and
  up to three glance bars at its right.** A glance bar is a small flat
  card with an icon and two lines. What fills the last place stays open.
- **The stage has the captions button,** at the top right of the figure's
  side. The household tablet shows no count of waiting changes, only the
  banner.
- **The title of a glance bar is 17 and its second line 13.** The bar of a
  ringing timer carries a small Stop button. An urgent glance bar takes the
  accent, not the danger colour.
- **A tablet with one assistant shows no dots under the figure.** At night
  the shelf fades in steps as the room darkens and is gone at the darkest.
  These and the other details are in
  [components](components.md#the-composed-components).

## Open questions

- Should the tablet's welcome step have the languages and the language
  chip? The admin panel design says the language is chosen on the welcome
  step, but the tablet mockup has none. Drawn on [the set-up pane
  page](components/composed/setup-pane.html).
- What fills the last place of the idle tablet's shelf? The glance bar
  board shows three ways. Drawn on [the idle shelf
  page](components/composed/idle-shelf.html).
- How does a person get from the idle screen of a household tablet to its
  areas, such as the Overview?
- Which four areas does a household tablet have at first? The tablet
  mockup pins Juno, Lists, Timeline and Chat, and the admin mockup shows
  another four: Overview, Timers, Lists and Assistant.
- May a household tablet's Overview show a personal approval that waits
  for one person, by name and without its content, such as "Approval
  waiting for Alex"? The routing design lets a household device say who a
  personal notification is for. This design says a personal approval that
  is not answered counts as No, and that the tablet shows household items
  only. Two ways: show it by name, without content and without buttons; or
  show only approvals that anyone in the household may answer. Also in the
  [household tablet](../technical/clients/household-tablet.md#open-questions)
  design.
