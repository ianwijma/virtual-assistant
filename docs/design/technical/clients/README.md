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
- **It is never blocked by the server.** It writes locally first and syncs
  in the background. See [data and sync](../server/data-and-sync.md).
- **Without the server, local features keep working.** Whatever lives on
  the device itself still works, including data that was already synced.
  Anything that needs the assistant, voice or another device waits, and
  shows that it is waiting.
- **An action that needs the server shows that it is waiting.** It talks
  to the server and shows a loader or a similar sign until the answer
  arrives. The rest of the client stays usable meanwhile.
- **It shares one Rust core** with the other clients: protocol, sync,
  storage, system features and voice.
- **The UI layer is chosen per platform,** for the best integration with
  that platform and for speed.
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
  not measure the speed of the device. On an old tablet it is switched
  on by hand.
- **Sounds and vibration:** switched on per device. The sounds of a
  conversation start off, every other sound starts on, and vibration in
  a conversation starts off.
- **Accent:** also per household and per person. See
  [settings](../server/settings.md).

Text follows the text size that the device itself is set to, in the unit
of each platform. The chat's text has three sizes of its own on top of
that. The device's accessibility settings are followed too: reduced
transparency or increased contrast makes the glass solid.

## Glass

The material is the same in every client and is drawn by the client
itself. What differs is how a toolkit blurs what is behind it. Where it
cannot, the client shows a flat tint in the same colour and shape, which
is the same look with less effect. See
[glass](../../visual/glass.md) for the look and for what is verified.

| Client | Blur | State |
|---|---|---|
| Desktop launcher on Linux | Slint's own blur behind a rectangle from version 1.19, in two of its renderers; the desktop behind the window through our own Wayland code | Verified from documentation; not built. See [desktop](desktop.md) |
| Desktop on macOS and Windows | The `window-vibrancy` library asks the system | Verified from documentation; after the first release |
| Android | The Haze library for Jetpack Compose, on Android 12 and later | Verified from documentation. On Android 11 and earlier a flat tint |
| iOS | SwiftUI's own materials | Assumed |
| Browser | CSS `backdrop-filter` | Verified from documentation |

There are three glass levels per device: clear, thicker and solid. The
speed of the blur is not measured ahead. On a device where it is slow, a
person chooses a thicker or solid level. Whether the blur is fast enough
on an old tablet is assumed.

## States every client shows

The same three states look the same in every client. See
[components](../../visual/components.md).

- **Waiting for the server:** a thin line under the top bar, shown only
  once the wait has lasted about half a second. What was last known stays
  on screen.
- **Nothing in it:** one sentence where the content would be.
- **Home cannot be reached:** a slim bar under the top bar, with the time
  of the saved copy and a button to try again. On a household tablet the
  bar runs across the top and the rest of the screen becomes a little
  smaller.
- **Changes wait to be sent.** The client keeps a change made while home
  cannot be reached and marks it "Waiting to send". The top bar counts
  them. A timer runs on the device and is sent when home is back. When
  they have been sent, the marks and the count go away. If someone else
  changed the same thing first, the first change stands and the second
  person is told. See [data and sync](../server/data-and-sync.md).

## Saving settings

A changed setting is saved with a Save bar, the same in the admin panel,
the desktop settings and the app. A changed field carries a mark, and a
bar at the bottom says how many changes are not saved, with Discard and
Save. Leaving the page, or closing a sheet with unsaved input by a touch
outside it, asks first: Save, Discard or Stay. A dangerous action, such
as a reset, asks and then acts at once, outside the Save bar. A reset of
an app or a device is in its settings, in a section of its own for
dangerous actions, on every client. How a saved change is stored and sent
is in [settings](../server/settings.md).

## Talking to an assistant

Talking is one design that follows the width. On a narrow screen it is a
call: the figure has the screen, with three buttons, Mute, Chat and End.
Chat folds the call into a conversation as text, with a field to type
in, and the figure shrinks into a header. On a wide screen the call opens
out into the stage: the figure on one side and a column beside it with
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

## Toolkits

| Client | UI | Why |
|---|---|---|
| Desktop | Slint, in Rust | The most mature native Rust toolkit, with accessibility |
| Phone and tablet | Native shells (Jetpack Compose, SwiftUI) over the Rust core | Share actions, keyboards and notification extensions are normally written natively, and official A2UI renderers exist |
| Admin panel | Rust compiled to WebAssembly (Leptos) | Keeps the web in Rust |
| Voice page (later) | Not chosen. A small page that relays audio, or the shared core compiled for the browser | See [voice page](web-voice.md) |

The theme of each toolkit is generated from one set of tokens. See
[design tokens](../design-tokens.md).

A wrong toolkit choice affects the UI layer only. The core and the
system features are untouched.

## Open questions

- Which toolkit draws the desktop client: Slint, GPUI, or whichever
  does better when the first build task is made on both? GPUI through its
  community fork gpui-ce now has the blur inside a window and our own
  GPU-drawn content, and it blurs the real desktop and suits described
  screens. It is a fork kept up by about two people, before version 1.0.
  Slint is stable and under GPLv3, and needs our own code for the blur of
  the desktop, for placing the launcher and for global shortcuts. See
  [UI toolkits for each client](../../../reference/ui-toolkits.md).
- Do the phone and tablet app stay on native screens over the Rust
  core? No Rust toolkit can draw the phone app within the design today.
  Slint is the nearest, and has no screen reader on a phone yet. Flutter
  is the proven other way, with its UI in Dart.
- Is the state of each screen kept in the Rust core, so that the
  native side of the phone app only draws? This is the architecture of
  Crux. It makes more of the app Rust, and one core then serves the phones
  and the browser.
- Is the admin panel a TypeScript front end that talks straight to
  the server, with no Rust in the browser? The owner leans to this if
  the other clients move to a TypeScript UI. The admin panel is served
  by the server and is only used while the server is reachable, so it
  does not need the core's local storage and sync. The other ways are
  Leptos, as decided now, and a TypeScript front end over the Rust
  core compiled to WebAssembly, which a browser client that works
  without the server would need. It needs the message types generated
  from Rust into TypeScript.
- Is the UI layer one web UI in TypeScript over the Rust core, the
  same for the desktop, the phones, the admin panel and the voice page,
  in place of Slint or GPUI, native screens and Leptos? It is one UI in
  place of four, and the browser is the most mature place to draw a VRM
  figure. It costs more memory, and the look is drawn by a browser
  engine that differs per platform. See
  [a JavaScript front end](../../../reference/javascript-front-end.md).
- Is React Native ruled out as the one framework? It has no
  maintained way onto the Linux desktop, its macOS and web ports lag,
  and a 3D figure and glass over it are immature there. It would leave
  a second UI for Linux and the web.
- If the UI is a web UI, what holds it on the Linux desktop:
  Electron with its own Chromium, Tauri on the system's WebKitGTK, or a
  launcher kept in Rust with only the other windows as web? WebKitGTK
  blurs on the processor, is blank on recent NVIDIA cards and can draw
  WebGL slowly. Electron avoids that, but has no layer-shell and no
  way to blur the desktop behind the launcher without patching
  Chromium, and we carry its security updates on hardware that is
  sold.
- Which is the lowest version of Android the app supports, now that
  a household tablet is at most about four years old? Android 12 came
  out in 2021. With it as the lowest, the blur works on every tablet,
  the flat tint for Android 11 and earlier is no longer needed, and
  the system web view is still updated. It also decides whether the
  voice page still has to serve a tablet too old for the app.
- Is the first build task also made as a web UI before the choice:
  the launcher in a shell on Linux, and the talking screen with the
  figure and the glass on a tablet? No measurement of a list, a blur
  or a figure on a tablet was found for any JavaScript route.
- In which framework is the one component library written, if the
  UI is a web UI: React, Solid, Svelte, or web components with Lit? One
  library then serves every product, and every product must use the
  same framework. Official A2UI renderers exist for React, Lit and
  Angular. React has the most ready-made parts; Solid and Svelte redraw
  a row faster; web components work inside any framework.
- Is the core written from the first commit so that it can also run
  in a browser? That means it does no input or output itself: storage,
  network, clock and sound are interfaces that each platform fills in,
  there is one message interface for every UI, and CI builds the core
  for the browser. It costs some care now and keeps a browser client
  on the same core possible after the first release. See
  [the Rust core in a browser](../../../reference/core-in-the-browser.md).
