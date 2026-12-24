# Clients

The overview of the devices, apps and web pages that connect to the
server. Part of [the technical design](../README.md).

Status: draft.

## The clients

| Client | Document | Kind of device | First release |
|---|---|---|---|
| Desktop client | [desktop.md](desktop.md) | Personal | Linux; macOS and Windows after |
| Phone and tablet app | [mobile.md](mobile.md) | One app, set up as personal or as household | Android; iOS after, planned for |
| Household tablet | [household-tablet.md](household-tablet.md) | The app in kiosk mode, in a room | Android; iOS after |
| Admin panel | [web-admin.md](web-admin.md) | A web application | Yes |
| Voice page | [web-voice.md](web-voice.md) | The app's talking screen in a browser | No, after the first release |

## Rules for every client

- **It is a device of the server.** It holds one connection, sends events
  up and offers abilities down. See [protocol](../server/protocol.md).
- **A client with local storage is never blocked by the server.** The
  desktop client and the phone and tablet app write locally first and
  sync in the background. See [data and sync](../server/data-and-sync.md).
- **Without the server, their local features keep working.** Whatever
  lives on the device itself still works, including data that was already
  synced. Anything that needs the assistant, voice or another device
  waits, and shows that it is waiting.
- **The admin panel has no local storage of data.** It loads from the
  server on every visit and works only while the server is reachable. See
  [admin panel](web-admin.md#what-it-keeps-in-the-browser).
- **An action that needs the server shows that it is waiting.** It talks
  to the server and shows a loader or a similar sign until the answer
  arrives. The rest of the client stays usable meanwhile.
- **It shares one Rust core** with the other clients: protocol, sync,
  storage, system features and voice. The core does all the logic and
  does no input or output itself: storage, network, clock and sound are
  interfaces that each platform fills in, for example Kotlin for the
  microphone and the wake word on Android, and the browser's own features
  in a page. There is one message interface for every UI, and CI builds
  the core for the browser.
- **The UI is one web UI in TypeScript,** drawn with one shared component
  library written in React, the same in every client. It is a
  presentation layer. See [the UI](#the-ui).
- **What a screen shows is kept in the Rust core:** the data, what is
  selected, what is loading, and where the person is in the app. Only
  what is purely of the moment stays in TypeScript: scroll position,
  hover, an open menu, an animation, and text not yet sent. As much as
  possible lives in the core.
- **It has our own look,** the same on every client. No client imitates
  the look of the desktop or the phone it runs on, and there are no
  themes. See [the visual design](../../visual/README.md).
- **It has "Report a bug" and "Suggest a feature".** See
  [feedback](../server/feedback.md).
- **It can be a voice device.** See [voice](../voice/README.md).

## Layout follows the width

The layout follows the width of the screen, not the kind of client. A
browser window made narrow, or the phone app on a tablet, gets the layout
of its width.

| Width | Columns | A notification |
|---|---|---|
| Below 600 | One, each level takes the screen in turn | Enters the top of the Overview's list |
| 600 to 1000 | Two | A card at the top right |
| Above 1000 | Three | A card at the top right |

The columns are levels: a screen shows as many levels as fit. The
Overview and the Timeline have one level, so from 600 they are the side
bar (or its rail below 900) and one page, at every width up to 2560.

The desktop launcher is the one window that does not fold. It has its own
sizes. See [desktop](desktop.md).

The areas follow the width too. A person has four areas of their own,
set per device, on that device. On a narrow screen they are the four
buttons of the bar, beside a fixed "All" button that opens every area.
On a wider screen the side bar lists every area, with the four at the
top and no "All" button. In the launcher they are chips under the search
field, with an "All" chip. A household tablet's four are set by an
admin. Where the four are stored is in [settings](../server/settings.md).

## Settings, per device

These are set on the device itself or in the [admin panel](web-admin.md),
and each device keeps its own value. Which scope wins, and how a change
is stored, is in [settings](../server/settings.md).

- **Light and dark:** follow the device, always light, always dark, by
  the time of day, or by the light in the room. A phone and a desktop
  start on "follow the device". A household tablet starts on the light
  in the room. Nothing else about the look can be chosen except the
  accent.
- **Density:** compact or roomy. The desktop client and the admin panel
  start compact, the phone and the tablet roomy.
- **Glass level:** clear, thicker or solid, per device. See the table
  below.
- **Reduced motion:** a setting only, switched on by a person for the
  device or by the device's own accessibility setting. The client does
  not measure the speed of the device. On a slow device it is switched
  on by hand.
- **Sounds and vibration:** switched on per device. The sounds of a
  conversation start off, every other sound starts on, and vibration
  starts off. See [motion](../../visual/motion.md#sound-and-vibration).
- **Accent:** also per household and per person. See
  [settings](../server/settings.md).

Text follows the text size that the device itself is set to, in the unit
of each platform. The chat's text has three sizes of its own on top of
that. The device's accessibility settings are followed too: reduced
transparency or increased contrast makes the glass solid.

## Glass

The material is the same in every client and is drawn by the client
itself. What differs is how the web engine of each platform blurs what is
behind it. Where it cannot, the client shows a flat tint in the same
colour and shape, which is the same look with less effect. See
[glass](../../visual/glass.md) for the look and for what is verified.

The blur is CSS `backdrop-filter`, except on the Linux desktop, where one
canvas draws our backdrop, the figure and the blurred area under each
glass panel, on the graphics card. See
[desktop](desktop.md#glass-over-the-desktop).

| Client | Blur | State |
|---|---|---|
| Desktop launcher on Linux | Inside the window, one canvas that blurs on the graphics card, not CSS `backdrop-filter`, which WebKitGTK draws on the processor and which on a transparent window with an NVIDIA card is unreliable. The desktop behind the launcher is blurred by a crate of our own that asks the desktop for it; one Tauri app does this, and we have not built it | Verified from documentation, and on the owner's machine for the trial; the launcher is not built. See [desktop](desktop.md) |
| Desktop on macOS and Windows | Tauri's built-in window effects: a blurred material on macOS, Acrylic on Windows 11 | After the first release |
| Android | The system web view | Verified from documentation; not built |
| iOS | Not yet looked into | After the first release |
| Browser | The browser | Verified from documentation |

There are three glass levels per device: clear, thicker and solid. The
speed of the blur is not measured ahead. On a device where it is slow, a
person chooses a thicker or solid level. Whether the blur is fast enough
on a tablet is assumed.

## States every client shows

The same three states look the same in every client. See
[components](../../visual/components.md).

- **Waiting for the server:** a thin line under the top bar, shown only
  once the wait has lasted about half a second. What was last known stays
  on screen.
- **Nothing in it:** one sentence where the content would be.
- **Home cannot be reached,** on a client with local storage: a slim bar
  under the top bar, with the time of the saved copy and a button to try
  again. On a household tablet the
  bar runs across the top and the rest of the screen becomes a little
  smaller.
- **Changes wait to be sent.** A client with local storage keeps a
  change made while home cannot be reached and marks it "Waiting to
  send". The top bar counts them. A timer runs on the device and is sent when home is back. When
  they have been sent, the marks and the count go away. If someone else
  changed the same thing first, the first change stands and the second
  person is told. See [data and sync](../server/data-and-sync.md).
- **The package "Quiet states in the apps" of stage 5 puts these states
  into the screens** of the desktop app, the phone app, the household
  tablet and the admin panel (decision 1623).

## Saving settings

A changed setting is saved with a Save bar, the same in the admin panel,
the desktop settings and the app. A changed field carries a mark, and a
bar at the bottom says how many changes are not saved, with Discard and
Save. Leaving the page, or closing a sheet with unsaved input by a touch
outside it, asks first: Save, Discard or Stay. A dangerous action, such
as a reset, asks in place, in a section that its row grows into, where
the person types the name of the action to confirm; it then acts at once,
outside the Save bar. A reset of
an app or a device is in its settings, in a section of its own for
dangerous actions, on every client. How a saved change is stored and sent
is in [settings](../server/settings.md).

## Talking to an assistant

Talking is one design that follows the width. On a narrow screen it is a
call: the figure has the screen above the tab bar, with three buttons,
Mute, Chat and End. Chat folds the call into a conversation as text,
with a field to type in, and a small view framed on the character's
face, animated and talking, takes the figure's place in the header. From
600 wide the call opens out into the stage: the figure on one side and a column beside it with
what was said and any card. The column is shown at first, and Chat hides
it so that the figure has the whole stage. A household device has the
same controls as a personal one. See
[assistant visuals](../../visual/assistant-visuals.md) and
[the phone app](mobile.md).

## Notifications

Notifications is the one place for everything that needs a person, on
every device. The model, the sections and the routing are in
[notifications and routing](../server/notifications-and-routing.md). A
client shows a new one as a card at the top right from 600 wide, and at
the top of the Overview's list below that. An unanswered question stays
until it is answered.

## The UI

Every client's UI is TypeScript, drawn with the shared component library,
which is written in React. React Native was ruled out. One reason for
React is that an official A2UI renderer exists for it. Another is that
one shared implementation means accessibility work, upkeep and fixes are
done once for every client. A third is that React's ecosystem means less
has to be built by the project. What differs is
what holds the UI.

| Client | Shell |
|---|---|
| Desktop | Tauri 2. The Rust core runs natively inside it |
| Phone and tablet | Tauri 2, in the same project as the desktop client: one project that builds for Linux and Android, and for macOS, Windows and iOS later. On Android the screens are drawn by the system web view |
| Admin panel | A web application, served by the server. The Rust data layer runs in the page, compiled to WebAssembly, and speaks the message interface to the server over a WebSocket |
| Voice page (later) | A web page that runs the same Rust core in the browser as the admin panel. See [voice page](web-voice.md) |

- **The UI reaches the core through the bridge,** the one message
  interface. See [the bridge](bridge.md).
- **Every client shares the same Rust data layer.** In the apps it runs
  inside Tauri. In the admin panel it runs as WebAssembly in the page, so
  the browser build of the core is part of the first release. See
  [the Rust core in a browser](../../../reference/core-in-the-browser.md).
  The admin panel keeps no household data or system setting in the
  browser, only session-related things in the tab's temporary storage.
  Through it the first
  release proves that the core builds and runs in a browser.
- **The lowest version of Android the app supports is 13.** Amazon Fire
  tablets are not supported.
- **Electron is a possible fallback on the Linux desktop.** It can still
  run the Rust core.
- **Some parts of the Android app stay native Kotlin,** whatever draws
  the screens. See [phone and tablet app](mobile.md).
- **The figure is drawn in the web UI** with three.js and
  `@pixiv/three-vrm`, on a canvas, the same in every client. The Rust
  core decides its pose. See [the figure framework](../figure/README.md).
- **The theme is generated from one set of tokens,** as CSS. See
  [design tokens](../design-tokens.md).
- **The research** behind this is in
  [a JavaScript front end](../../../reference/javascript-front-end.md) and
  [Tauri 2 as the shell](../../../reference/tauri.md).

A wrong choice of shell affects the shell only. The core and the
component library are untouched.

## Open questions

- Do changes the device makes by itself count in the number of waiting
  changes? `clipboard.copied` (each copied item) and
  `timer.rang_on_device` go through the outbox too. (Built: they count.)
  Suggested answer: no. Both are left out, so the count is what a person
  changed.
- A waiting alarm loses its time, as its time is on the second line, which
  the "Waiting to send" mark takes. Is that right? (Built: the mark takes
  the second line.)
  Suggested answer: no. An alarm keeps its time and shows the mark after
  it.
- From 600 wide, where does the Lists area show the count of waiting
  changes when there are no lists at all? (The first list is always opened,
  and the count sits beside its title. With no lists, for example when the
  last list was removed while home could not be reached, no count shows.)
  Suggested answer: beside the title "Lists" of the list column.
- Who brings the quiet states to the settings pages? (They show no bar and
  no count, and the desktop settings still say "Waiting to send: ..." in
  one banner instead of a mark per setting. They were left alone, as other
  threads change those screens now.)
  Suggested answer: a small follow-up, once those threads are merged.
