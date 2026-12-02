# A JavaScript front end over the Rust core

Research into drawing the clients with JavaScript or TypeScript while the
core stays in Rust. It follows
[UI toolkits for each client](ui-toolkits.md), which surveyed the Rust and
native toolkits. Nothing here is decided. The questions it raises are in
[the open questions](../open-questions.md).

Researched on 29 November 2026 from documentation, release notes, issue
trackers and engineering articles. Nothing was built or measured. A claim
is verified where a source is named, and assumed where it says so.

Since this research a household tablet is at most about four years old
(decision 700), so what it says about tablets on Android 8 to 11 no
longer weighs.

Since this research Tauri 2 was chosen as the shell, with Electron as a
possible fallback on the Linux desktop and no bundled Chromium by default
(decision 702).

## In short

- **React Native does not cover every platform.** It has no maintained
  way onto the Linux desktop, which is our first desktop. Its macOS port
  runs about five versions behind, and its web port is in maintenance
  only. In practice it is a toolkit for Android, iOS and Windows.
- **One web UI can draw every client.** A TypeScript and HTML UI runs in
  the browser for the admin panel and the voice page, in a shell on the
  desktop, and in the system web view on phones. Raycast 2.0 is built
  this way, over a Rust core, on macOS and Windows.
- **Long lists are not a reason to reject JavaScript,** as long as the
  data and the search stay in Rust and the UI holds only the visible
  rows. The one proven weak case is a React Native list of rich rows on
  cheap Android.
- **The character is not a reason either.** The browser is the most
  mature place to draw a VRM model today. React Native is the weak
  stack for a 3D figure and for glass over it.
- **The hard places are the Linux launcher and the old tablets,** the
  same two that are hard for every toolkit.

## React Native

| Platform | Route | State |
|---|---|---|
| Android | React Native 0.88, from Android 7 | Stable |
| iOS | React Native 0.88 | Stable |
| Windows | react-native-windows 0.85, by Microsoft | Maintained, about three versions behind. Office uses it |
| macOS | react-native-macos 0.83 | About five versions behind. Not in Expo |
| Web | React Native Web | Maintenance only since January 2026. React Strict DOM is experimental |
| Linux | react-native-gtkx 0.4, one maintainer | Draws GTK's own widgets, which is against our own look. The older Qt port is dead |

- **Linux would be a web page in Electron,** and the admin panel would be
  plain React. That is two UIs, not one.
- **Rust core:** `uniffi-bindgen-react-native` (MPL-2.0) generates the
  bindings, with calls both ways and Rust futures as promises. It also
  generates bindings for WebAssembly and Electron. Few apps ship on it.
- **Glass:** real blur needs Android 12, as with Compose. Earlier
  versions get the flat tint the design already has. The blur library
  cannot blur a GPU surface below it, so the character, the backdrop and
  the glass would be drawn in one scene of our own.
- **A 3D figure:** the React Three Fiber package for React Native says
  "do not use yet". `react-native-wgpu` is new. A 2D figure in
  `react-native-skia` is fine.
- **Lists:** FlashList and Legend List publish no figures for low-end
  devices. Discord found that FlashList showed blank rows on a cheap
  phone, and moved its chat list and emoji picker to native lists
  (Discord's blog, 5 March 2025).
- **Still native code:** the microphone service, kiosk mode and
  notification actions. Notifee, the usual notification library, was
  archived in April 2026.
- **A2UI:** no official React Native renderer. Two small community ones
  draw version 0.8 and 0.9.
- **Licences:** MIT, MPL-2.0 and Apache-2.0. All fit.

## One web UI in a shell

| Shell | Linux desktop | Android | macOS and Windows | iOS |
|---|---|---|---|---|
| Tauri 2.12 | Stable, on WebKitGTK, with the faults below | Works from Android 7; share and background parts are community plugins | Mature | Works |
| Tauri 3 with CEF | Alpha since September 2026; adds hundreds of megabytes | No | Alpha | No |
| Electron 45 | Stable; Wayland by default | No | Mature | No |
| Capacitor 8 | No | Works from Android 7 | No | Works |

Wails 3 has the same WebKitGTK faults as Tauri. Verso, the Servo shell,
was archived in October 2025.

**WebKitGTK is the weak engine.** It is what Tauri uses on Linux.

- Blur behind a surface is done on the processor (WebKit bug 240865,
  open). Version 2.54.2 fixed a fault with stacked blurs, and
  distributions ship it late.
- On recent NVIDIA cards the window is blank, and the workaround switches
  the blur off (WebKit bug 303811, open).
- WebGL can fall back to slow software drawing with no error, and it has
  no WebGPU. Tauri's own documentation advises a fallback without WebGL.

**Bundling Chromium removes those faults and adds duties.** Electron
bundles it. The app grows, uses about 150 to 300 megabytes at rest
(assumed), and we carry Chromium's security updates for hardware that is
sold. Raycast 2.0 uses 350 to 450 megabytes.

**The launcher's system features come from no shell.**

| Need | Tauri on Linux | Electron on Linux |
|---|---|---|
| Blur of the desktop behind the window | Not offered. Our own Wayland code could reach the GTK window (assumed) | Not offered. It would mean patching Chromium |
| Layer-shell | A community plugin over gtk-layer-shell | None found |
| Global shortcut on Wayland | Its own library is X11 only; the portal through another library (assumed) | Uses the portal |
| Tray icon | Yes | Yes |
| Transparent window | Yes | Yes, fixed in March 2026 |

**Old tablets.** The web view on Android 8 and 9 stays on version 138
and gets no more security updates (verified for Chrome; assumed for the
web view). Android 10 and 11 are still updated (assumed). WebGPU needs
Android 12, so the character would be drawn with WebGL 2.

**The bridge to the core.** Tauri has commands and channels, Electron
uses napi-rs or a second process, and the browser uses WebAssembly. One
message interface on the core, with a thin adapter per shell, serves all
three (assumed).

**Screen readers** work through the web view: Orca supports both engines
on Linux. TalkBack and VoiceOver are assumed to work.

## Long lists

- **A virtual list draws only the visible rows.** TanStack Virtual
  mounts a list of 100,000 items in 4.5 ms (its own figures, May 2026),
  and since May 2026 keeps a chat pinned to the end while rows stream
  in.
- **The framework matters little once the list is virtual.** About 50
  rows are redrawn per keystroke. Solid and Svelte are faster than React,
  which shows on a weak tablet and on a streaming row more than on the
  desktop.
- **Crossing into Rust is cheap.** A Tauri call costs about half a
  millisecond, and 50 rows are about 5 kilobytes.
- **The blur costs more than the list.** A browser measured 24 ms of GPU
  time per frame with a blur over scrolling content against 2 ms without,
  on weak phone GPUs (Mozilla bug 1732817).
- **Not found:** any measurement of a web view or React Native list on
  an Android 8 to 11 tablet. This needs a real device.

Rules that keep it fast: search in Rust and send only the visible rows;
fixed row heights where the design allows; stable keys and one streaming
row in a chat; no moving backdrop under a scrolling list on a tablet.

## The character

| Figure | Browser or web view | React Native |
|---|---|---|
| VRM model | three.js with `@pixiv/three-vrm` 3.6 (MIT). Mature, used by open assistant apps | Immature |
| Layered 2D parts moved by our code | PixiJS 8 (MIT) or a plain canvas | `react-native-skia` (MIT) |
| dotLottie | `dotlottie-web` (MIT), with state machines and numeric inputs | `dotlottie-react-native`, state machines not confirmed |

- **One Rust renderer of our own is proven in the browser only,**
  compiled to WebAssembly and drawing into a canvas. That canvas also
  works inside a web view. A native GPU surface under a web view is an
  experiment in Tauri and in Electron, and Tauri's example does not run
  on Wayland.
- **Glass over the figure** is CSS `backdrop-filter` over the canvas. It
  is assumed to look right in Chromium and Safari; no source was found.
  On the owner's Linux machine (WebKitGTK) it blurs the figure's canvas.
  In the Linux desktop client the glass is drawn by one canvas instead. See
  [desktop](../design/technical/clients/desktop.md#glass-over-the-desktop).
- **Rive:** the runtimes are MIT, the editor is closed, and the free plan
  now adds a splash screen to what it exports.
- **Not found:** the frame rate or the power use of one figure on an old
  tablet, in any stack.

## What the findings point to

This is the researcher's reading. The owner decides.

- **React Native is not the one framework for every platform.** It would
  still leave a second UI for Linux and the web.
- **If the UI moves to JavaScript, it is one web UI in TypeScript,** the
  same for the admin panel, the voice page, the desktop and the phones.
  That is one UI in place of four.
- **On Linux that means bundling Chromium** rather than WebKitGTK, and
  writing the launcher's Wayland parts ourselves, as with Slint. The blur
  of the desktop behind the launcher is the part with no clear way in
  Electron.
- **A test on real devices settles the rest:** the launcher in a shell on
  Linux, and the talking screen with the figure and the glass on an old
  tablet.
