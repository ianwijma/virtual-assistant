# Visual design

How the system looks and feels. The vision and principles are in
[the overarching design](../README.md).

Status: agreed for the first release, apart from the character, which
has a thread of its own. The core components, the 38 composed
components and the four cards of the A2UI catalog are approved. The mockups of each client are drawn from them
and agreed. The screens (level 3 of the component library) have begun with the lists and timers areas. The Overview, the Timeline, and the assistant, call, stage and chat screens are approved; the other screens are still to come.

## What is being designed

One look for every screen the system has:

| Screen | Where it runs | What it must suit |
|---|---|---|
| [Desktop client](../technical/clients/desktop.md) | A launcher over the desktop, and a settings window | Speed, keyboard use, long lists |
| [Phone app](../technical/clients/mobile.md), personal | A person's phone | Touch, notifications, a quick talk to an assistant |
| [Phone app](../technical/clients/mobile.md), household | A tablet or a phone in a room, in kiosk mode | Reading from across a room, anyone using it, guests included |
| [Admin panel](../technical/clients/web-admin.md) | A browser | Many settings, logs and timelines |
| [Web app](../technical/clients/web-voice.md) | A browser | The same as the phone app, personal or household |
| [Described screens](../technical/a2ui.md) | Inside every client | Screens that an assistant composes |

Every client is drawn from one component library, written in React and
TypeScript. See [clients](../technical/clients/README.md).

## Decided

- **One look everywhere.** The experience is the same across the desktop
  client, the phone and tablet app, the admin panel and the web app,
  and in any screen added later.
- **A design is reused across clients.** Where two clients do the same
  thing, they use the same design and the same controls. The web app
  talks to an assistant the way the phone app does, and a card is the
  same card everywhere.
- **A design choice is made for every client at once.** A choice about
  how something looks, moves or behaves belongs to the design language,
  not to the client it was first drawn for. A client differs only where
  the choice cannot work on it, or where the device itself asks for
  something else. See [where clients differ](#where-clients-differ).
- **The layout follows the width of the screen, not the kind of client.**
  Every screen is responsive. A narrow screen shows one column at a
  time, a wider one two, and a wide one three. The three levels are the
  same at every width, and a screen shows as many as fit: with two
  columns, going into the third level turns the first into a rail of
  icons, and with one column each level takes the
  screen in turn. A browser window that is
  made narrow, or the phone app on a tablet, gets the layout of its
  width. This is "The layout follows the width" on
  [the width board](examples/width-board.html).
- **Every area is listed where there is room, and four are a person's
  own.** A person chooses four areas. On a narrow screen they are the
  four buttons of the bar, with the fixed "All" button beside them. On a
  medium or wide screen the side bar lists every area, with the person's
  four pinned at the top above a thin line and a small pencil to change
  them; there is no "All" button. In the desktop launcher the four are
  chips under the search field, with an "All" chip, and the list is
  below. These are the wide screen of "The side bar is the overview" and
  the launcher of "Four and All everywhere" on
  [the all areas board](examples/all-areas-board.html).
- **Talking to an assistant is one design that folds.** On a narrow
  screen, below 600, it is the call. From 600 wide the call opens out
  into the stage: the figure on one side and a glass column beside it
  with what was said and any card. On a personal screen the side bar is
  not shown on the stage; a button at the top left slides it in over the
  stage. Detail is in [the talking screens](talking-screens.md). These
  are "One design that folds" and its form
  for a shared device on
  [the stage and call board](examples/stage-call-board.html), mixed. A
  household device shows the same controls as a personal one: Mute, Chat,
  End and the field to type. On a wide screen the column is shown at
  first, and Chat hides it, so that the character has the whole stage;
  Chat shows it again.
- **The four areas are set per device,** on that device.
- **A notification is the same card, placed by the width of the
  screen.** This follows the width and not the kind of device. On a wide screen it is a glass card at the top right, and
  three show at the top right. Further ones lie behind the third as a deck,
  shown by their edges alone, with no count. A touch on the third opens
  them all as one long list that stays anchored at the top and runs off
  the foot of the screen, where it scrolls. While it is open no card
  leaves by itself, and the 8 seconds start again when it folds back. It
  closes with a touch outside, Esc, or a "Show less" pill; on the desktop
  with "Show less", or by itself 8 seconds after the pointer left it.
  Opening and closing are animated. On a narrow screen it enters the top of the Overview's list.
- **The notification centre is the hub for everything that needs a
  person:** notifications, reminders, approvals and questions from an
  assistant. The hub is called "Notifications", and in the phone and
  tablet app its area is called Overview. It has three
  sections: what needs attention, what is being worked on, and what is
  settled. In the phone and tablet app the area is the Overview, at every
  width. It holds Notifications: the same three sections, with the card
  of the assistant on top. A household tablet's Overview has no Settled
  section; see [the tablet](tablet.md). See [desktop](desktop.md).
- **A thing moves between the sections by itself and by hand.** What is
  answered, acknowledged or finished goes to settled. What an assistant
  or a person has started goes to being worked on. A snoozed thing
  returns to needs attention. A person can also move any item.
- **Within a section, what needs an answer is first, then the newest.**
- **Settled things are shown per day,** open at every width, with a label
  for each day.
  These are the tablet of "The same stack, at the top" and the phone of
  "Into the Overview" on
  [the app notification board](examples/app-notification-board.html).
- **The designs are drawn and checked at four sizes:** a phone of 390
  wide, a tablet of 1280 by 800 on its side, a laptop of 1440 by 900 and
  a monitor of 2560 by 1440.
- **Settings pages are made by hand,** so that they belong together. A
  page generated from a feature's description is allowed where making
  one by hand is not worth it.
- **Recognisable as ours.** The design is distinctive, so that anyone can
  tell it is this product.
- **Frosted glass is the design language.** Apple's Liquid Glass is the
  main inspiration. See [glass](glass.md).
- **One set of design tokens** is the single source: colour, type, spacing,
  motion and assistant visuals. The theme is generated
  from it as CSS.
- **Described screens follow it too.** [A2UI](../technical/a2ui.md)
  catalog components use the same tokens.
- **Assistants have a visual.** Each assistant is a character with its own
  look. See [assistants](../technical/voice/assistants.md).
- **The product name is "Heem".** It is the accepted name.
- **On a narrow screen a new notification puts a dot on the Overview's
  button** while another area is open.
- **The layout changes at 600 and at 1000:** one column below 600, two
  from 600 to 1000 and three above. A notification becomes a card at the
  top right from 600, always, also while the Overview is the open page.
  In the app the side bar is a rail of icons from 600
  to 900 and the full side bar from 900. The columns are levels, and a
  screen shows as many levels as fit. The Overview and the Timeline have
  one level, so from 600 they are the side bar (or its rail) and one page,
  at every width up to 2560.
- **The desktop launcher is the one window that does not fold.** It has
  its own sizes.
- **A household tablet has four pinned areas, set by an admin.**
- **Settled things are kept for a month at first,** and the household can
  change that.
- **A notification card at the top right leaves by itself after about 8
  seconds.** One that needs an answer stays until it is answered, or until
  its deadline passes and it is marked expired. Either way it is in
  Notifications afterwards.

## A fresh start

The identity starts fresh. Nothing visual is reused from the earlier voice
assistant: not its characters, not its colours, not its surfaces.

## Our own look, everywhere

Every client has our own look. No client imitates the look of the desktop
or the phone it runs on, and there is no theme that does. This replaces
the desktop brief's request to mimic the host desktop by default.

This holds on Apple's devices too. The look is inspired by Apple's, but it
is our own, and it is the same on Linux, Android and the web.

## Where clients differ

A difference between clients needs a reason that lies in the device. These
are the reasons that count:

| Reason | What may differ | Example |
|---|---|---|
| Room on the screen | Density, spacing, and how many columns are in view | The compact density on the desktop and in the admin panel, the roomy one on a phone |
| How it is operated | The size of what is touched, and what the keyboard does | Keyboard shortcuts on the desktop, larger targets for a finger |
| How far away it is read | The size of text | Text on a tablet is read from across a room |
| What the device cannot do | A simpler form of the same design | A flat tint where glass cannot be blurred |
| What only that device has | A part with no counterpart elsewhere | The launcher over other windows, the idle screen of a tablet that is always on |

Taste, habit and the order in which the clients were drawn are not
reasons. A choice that was made on one client holds on the others, in the
form that fits their screen.

The file of a client holds what is particular to it. A choice that holds
everywhere is written in the file of its subject, such as
[components](components.md) or [motion](motion.md).

## Light and dark, and no themes

- There is one look, in a light and a dark form. Each client follows the
  light or dark setting of the device it runs on, unless the device is
  set otherwise. See [colour](colour.md).
- A person cannot choose a theme.

## The order of the work

1. **The high level:** the feel, the glass, and the colours. This is
   done; the candidates were on
   [the direction board](examples/direction-board.html).
2. **The design language:** colour, type, shape, spacing and motion,
   written as [tokens](tokens.md). The first values are agreed.
3. **Components:** every shared element drawn on a page of its own, in
   [the component library](components/README.md). The core components,
   the 38 composed components and the four cards of the A2UI catalog are
   approved. See
   [components](components.md). The third level, the screens, has begun with the lists and timers areas.
4. **Low-fidelity mockups** of each client. They show layout and content,
   not polish, so that an agent can combine them with the design language.
   The five are agreed, and are drawn from the core and the composed
   components of the library. See [mockups](mockups/README.md).

## How the work is done

- **Several designs of one thing come first.** Before many screens are
  drawn, one thing is drawn in several different ways, such as more
  glass, less glass and calmer, and the owner chooses. Only then are more
  screens drawn in the chosen way.
- **Every design question comes with an example** that shows what each
  answer would look like.
- **An example is shown one screen at a time,** so that nothing is cut
  off.
- The boards with these designs are in [examples/](examples/).

## Map of the documents

| Document | Covers | Status |
|---|---|---|
| [identity.md](identity.md) | The name, the feel, and what makes it recognisable | Started |
| [glass.md](glass.md) | The frosted glass material and where it is used | Started |
| [colour.md](colour.md) | The colours, in light and dark | Started |
| [typography.md](typography.md) | The typeface and the type scale | Started |
| [shape-and-spacing.md](shape-and-spacing.md) | Corners, density, spacing and icons | Started |
| [motion.md](motion.md) | How things move, and sound | Started |
| [assistant-visuals.md](assistant-visuals.md) | How an assistant appears and reacts to speech | Started |
| [tokens.md](tokens.md) | The full set of tokens | A first set |
| [components.md](components.md) | The shared components and how they behave | Started |
| [components/](components/README.md) | The component library: every shared element on a page of its own | Core and composed components approved |
| [desktop.md](desktop.md) | The desktop client | Started |
| [phone.md](phone.md) | The phone app | Started |
| [tablet.md](tablet.md) | The household tablet | Started |
| [lists-and-timers.md](lists-and-timers.md) | The lists area and the timers area | Started |
| [talking-screens.md](talking-screens.md) | The assistant, call and chat screens at every width | Started |
| [admin-panel.md](admin-panel.md) | The admin panel | Started |
| [voice-page.md](voice-page.md) | The web app | Started |
| [voice-enrolment.md](voice-enrolment.md) | The screens where a person records or deletes their voice | Started |
| [mockups/](mockups/README.md) | The low-fidelity mockups of each client | Agreed |
| [examples/](examples/) | The boards, to open in a browser. See the list below | |

The boards in `examples/`:

| Board | Shows | State |
|---|---|---|
| [direction-board.html](examples/direction-board.html) | Colour directions, glass strengths, backdrops and corners | Chosen from |
| [typeface-board.html](examples/typeface-board.html) | Four typefaces | Chosen from |
| [components.html](examples/components.html) | The example components, from [tokens.css](examples/tokens.css) and [components.css](examples/components.css) | Replaced by [the component library](components/README.md) |
| [material-board.html](examples/material-board.html) | Four designs of the material: as first drawn, more glass, calmer, closer to Apple | Chosen from |
| [launcher-board.html](examples/launcher-board.html) | The desktop launcher at four levels of see-through | Chosen from |
| [tablet-board.html](examples/tablet-board.html) | Five arrangements of the tablet around the character, and one without a figure | Chosen from |
| [name-and-logo-board.html](examples/name-and-logo-board.html) | Six name directions and six logo marks | Chosen from; the name shown is now "Heem"; logo to a second round |
| [tablet-idle-board.html](examples/tablet-idle-board.html) | Five designs of the tablet while nobody is using it | Chosen from; a second round follows |
| [phone-home-board.html](examples/phone-home-board.html) | Five designs of the first screen of the phone app | Chosen from; a second round follows |
| [phone-talk-board.html](examples/phone-talk-board.html) | Five designs of the phone while talking to an assistant | Chosen from; a second round follows |
| [admin-layout-board.html](examples/admin-layout-board.html) | Five layouts of the admin panel, each on the Devices page | Chosen from; a second round follows |
| [admin-form-board.html](examples/admin-form-board.html) | Four designs of a settings page, each editing an assistant | Chosen from |
| [launcher-layout-board.html](examples/launcher-layout-board.html) | Five shapes of the desktop launcher | Chosen from |
| [card-board.html](examples/card-board.html) | Four designs of the card an assistant shows | Chosen from; a second round follows |
| [tablet-idle-board-2.html](examples/tablet-idle-board-2.html) | The idle tablet with glance bars and the figure, in several arrangements | Chosen from |
| [phone-screens-board.html](examples/phone-screens-board.html) | Several ways to join the main screens of the phone app | Chosen from |
| [phone-talk-board-2.html](examples/phone-talk-board-2.html) | The figure, the pop-up sheet and the switch to chat, in several designs | Chosen from |
| [admin-layout-board-2.html](examples/admin-layout-board-2.html) | Several forms of the Settings layout for the admin panel, with search | Chosen from |
| [card-board-2.html](examples/card-board-2.html) | Several ways for a row card to open | Chosen from |
| [tablet-idle-board-3.html](examples/tablet-idle-board-3.html) | The idle tablet with a bottom shelf, in several arrangements | Chosen from |
| [phone-talk-board-3.html](examples/phone-talk-board-3.html) | Talking to an assistant as a call, in several designs | Chosen from |
| [admin-layout-board-3.html](examples/admin-layout-board-3.html) | The admin panel between the Mac's Settings and three columns | Chosen from |
| [card-board-3.html](examples/card-board-3.html) | Closed cards as rows or pills, lifting into a sheet | Chosen from |
| [figure-style-board.html](examples/figure-style-board.html) | The assistant's figure in five drawing styles | Chosen from |
| [character-style-board.html](examples/character-style-board.html) | The character in twenty-three art styles | To choose from |
| [character-design-board.html](examples/character-design-board.html) | Fifty-five designs of the character, cute and not, in any of the art styles | To choose from |
| [character-face-board.html](examples/character-face-board.html) | Twelve faces on the same head | To choose from |
| [character-proportion-board.html](examples/character-proportion-board.html) | Eight builds of the same figure, at one scale | To choose from |
| [character-first-figures-board.html](examples/character-first-figures-board.html) | The three figures of the first release, the bee, the axolotl and the butterfly, with every option of each | To choose from |
| [character-viewer.html](examples/character-viewer.html) | One character at a time on the whole screen, in any art style, light or dark, to turn round and look at closely | A sketching tool |
| [chibi-kit.js](examples/chibi-kit.js) | With `chibi-designs-2.js` to `-4.js`, which hold the later designs: the kit that draws the character boards from simple three-dimensional parts, with [character-board.css](examples/character-board.css). It loads three.js from the network | A sketching tool |
| [logo-board-2.html](examples/logo-board-2.html) | Four variants each of two logo marks, with the name and as app icons | Chosen from |
| [voice-page-board.html](examples/voice-page-board.html) | Four designs of the voice page for a guest | Dropped: a browser is always set up first (decision 2583) |
| [desktop-notification-board.html](examples/desktop-notification-board.html) | Five ways a notification appears on the desktop | Chosen from |
| [admin-log-board.html](examples/admin-log-board.html) | Four designs of the request timeline in the admin panel | Chosen from |
| [setup-board.html](examples/setup-board.html) | Four designs of the first-run setup | Chosen from; a second round follows |
| [setup-board-2.html](examples/setup-board-2.html) | The first-run setup after Apple's, with the steps on top | Chosen from |
| [readability-board.html](examples/readability-board.html) | The measured contrast of text on glass, and four ways to mend it | Chosen from |
| [overview-timeline-width-board.html](examples/overview-timeline-width-board.html) | The Overview and the Timeline at medium and wide width: the assistant's card, the name of the area and the medium layout | Chosen from |
| [desktop-settings-board.html](examples/desktop-settings-board.html) | Four places for the settings of a device on the desktop | Chosen from; a second round follows |
| [desktop-settings-board-2.html](examples/desktop-settings-board-2.html) | Four ways the launcher becomes the settings view | Chosen from |
| [phone-areas-board.html](examples/phone-areas-board.html) | Four ways to reach the lists, the clipboard and the settings on the phone | Chosen from; a second round follows |
| [phone-bar-board-2.html](examples/phone-bar-board-2.html) | Four designs of the overview of all areas and of changing the bar | Chosen from |
| [states-board.html](examples/states-board.html) | Waiting, empty and out of reach, as four families | Chosen from |
| [motion-board.html](examples/motion-board.html) | Three ways a row lifts into a sheet, as stills and as a live loop | Chosen from |
| [dark-text-board.html](examples/dark-text-board.html) | Four ways to keep secondary text readable on dark glass | Chosen from |
| [icon-board.html](examples/icon-board.html) | Three open icon sets in four styles, in a tab bar, a side bar and a row | Chosen from |
| [name-board-2.html](examples/name-board-2.html) | Six names that mean home, most of them Dutch, with what a quick check found | Chosen from |
| [accent-start-board.html](examples/accent-start-board.html) | The phone's Overview in each of the five accents, light and dark | Chosen from |
| [width-board.html](examples/width-board.html) | The settings laid out by the width of the screen, or by the kind of client | Chosen from |
| [assistant-colour-board.html](examples/assistant-colour-board.html) | Whose colour a shared screen takes: the person's or the assistant's | Chosen from |
| [accent-picker-board.html](examples/accent-picker-board.html) | Three designs for choosing an accent, with the preview on four devices | Chosen from |
| [saving-board.html](examples/saving-board.html) | A changed setting applied at once, with a Save button, or both | Chosen from |
| [offline-actions-board.html](examples/offline-actions-board.html) | Four ways to show what needs the server while home cannot be reached | Chosen from |
| [app-notification-board.html](examples/app-notification-board.html) | Three ways a notification appears inside the phone and tablet app | Chosen from |
| [all-areas-board.html](examples/all-areas-board.html) | The overview of all areas on a narrow screen, a wide screen and in the launcher | Chosen from |
| [stage-call-board.html](examples/stage-call-board.html) | Talking to an assistant as one design at every width, or as two | Chosen from |
| [white-board.html](examples/white-board.html) | Four whites for the plain surfaces in light | Chosen from |
| [tint-board.html](examples/tint-board.html) | Four ways the two colours of the accent tint the plain surfaces | Chosen from |
| [call-controls-board.html](examples/call-controls-board.html) | Muting and a line of text on the call screen, in four designs | Chosen from |
| [talk-widths-board.html](examples/talk-widths-board.html) | The assistant screen, the call, the stage and the chat at a medium and a wide width | Chosen from |
| [talk-details-board.html](examples/talk-details-board.html) | Several assistants, the person's chip and the tab bar during a call | Chosen from |
| [idle-figures-board.html](examples/idle-figures-board.html) | Several assistants on the idle screen of a tablet, and the screen at night | Chosen from |
| [welcome-board.html](examples/welcome-board.html) | Four designs of the welcome of the first-run setup | Chosen from |
| [core-follow-ups-board.html](examples/core-follow-ups-board.html) | Six follow-up questions on the core components, each with its options drawn | Chosen from |
| [validate-1-board.html](examples/validate-1-board.html) to [validate-4-board.html](examples/validate-4-board.html) | A small drawing of each of the fifty decisions the agent made, in four groups | Approved, with five changes |
| [pink-red-board.html](examples/pink-red-board.html) | Three pinks and three reds for the built-in accents | Chosen from |
| [glance-bar-board.html](examples/glance-bar-board.html) | What fills the last place of the idle tablet's shelf, in three ways | Chosen from |
| [composed-1-board.html](examples/composed-1-board.html) | Ten questions on the first composed components, each with its options drawn | Chosen from |
| [tab-bar-on-board.html](examples/tab-bar-on-board.html) | Five ways the tab bar shows which area is open | Chosen from |
| [composed-2-board.html](examples/composed-2-board.html) | Eight questions on notifications, timers and marks, each with its options drawn | Chosen from |
| [lists-area-board.html](examples/lists-area-board.html) | Four designs of the lists area on the phone | Chosen from |
| [timers-area-board.html](examples/timers-area-board.html) | Four designs of the timers area on the phone | Chosen from |

No board is waiting to be made. New ones are added here as subjects come
up.

## What this means for the technical design

The technical design is brought in step in a thread of its own, after
this work is merged. These decisions reach into it:

| Decision here | Touches |
|---|---|
| The web app is part of the first release, and is the phone and tablet app in a browser | [web app](../technical/clients/web-voice.md), [clients](../technical/clients/README.md) |
| Notifications is the hub for everything that needs a person, with three sections, snooze and actions | [notifications](../technical/server/notifications-and-routing.md) |
| The first change stands when two people change the same thing; changes wait to be sent while home is out of reach | [data and sync](../technical/server/data-and-sync.md) |
| Settings per device, some following the household: density, light and dark, glass level, sounds, reduced motion, accent | [clients](../technical/clients/README.md), [identity and sharing](../technical/server/identity-and-sharing.md) |
| Wallpaper galleries made by an admin, where members add pictures only in a gallery the admin allows | [data and sync](../technical/server/data-and-sync.md) |
| A person has a photo and an accent; a character has no colours to set: a person picks its figure and the figure's kind, colour or pattern | [identity and sharing](../technical/server/identity-and-sharing.md), [assistants](../technical/voice/assistants.md), [character](../technical/voice/character.md) |
| Only admins open the request timeline; the audit log offers Undo for every change that can be undone | [admin panel](../technical/clients/web-admin.md) |
| The launcher's views, chips, action panel and keys; the tray icon; one minute of memory | [desktop](../technical/clients/desktop.md) |
| A screen that an assistant composed is recorded in the chat's history and the request timeline | [A2UI](../technical/a2ui.md) |
| The tokens in the W3C format with our own generator; the blur in each client and on Linux | [repository](../technical/repository.md), [desktop](../technical/clients/desktop.md) |
| Settings pages made by hand, a generated page allowed | [A2UI](../technical/a2ui.md) |
| The catalog of described screens also holds base components, the core components, so an assistant can ask a person for input inside a card | [A2UI](../technical/a2ui.md) |
| The character as a system of its own, with the whole screen as its room | [assistants](../technical/voice/assistants.md) |

## Open questions

Each subject's questions are in its own document.

