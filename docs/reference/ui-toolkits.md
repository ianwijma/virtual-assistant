# UI toolkits for each client

A survey of the toolkits that could draw the desktop client, the phone
and tablet app, and the web pages, checked against what the design asks
of them. It was done on 29 November 2026, online, from documentation,
source code, issues and release notes. Nothing was built or measured.

This page records findings. It decides nothing. The toolkits that are
decided are in [clients](../design/technical/clients/README.md), and the
questions this survey raises are in
[open questions](../open-questions.md). The earlier research into GPUI
and A2UI is in [GPUI, and A2UI on it](gpui.md).

The owner's starting point: Rust as much as possible; a different
toolkit per platform is fine; every toolkit must support all of the
design.

## In short

- **No single toolkit can draw every client within the design.** The
  ones that reach every platform either draw in a web view, where blur
  is slow on Linux and on old tablets, or have no screen reader.
- **Desktop:** two real candidates, Slint and GPUI. GPUI through its
  community fork gpui-ce now has most of what upstream lacks. GTK 4 is a
  possible third. iced, the decided fallback, is weaker than all three.
- **Phones:** native screens over a shared Rust core is still the
  strongest route. More of the app can be Rust than planned, if the
  state of each screen is kept in the core. Slint is the one Rust
  toolkit that could draw the phone app, and it has no screen reader
  there yet.
- **Web:** a page built from ordinary HTML elements is needed, for
  screen readers and for the blur. Leptos is the healthiest Rust
  framework for that. A JavaScript framework over the Rust core compiled
  to WebAssembly also works, and starts faster.
- **The Rust core runs on all of them,** the browser included.

## What a toolkit must support

Taken from the design files. The numbers are used in the tables below.

1. **Glass inside the window:** a blur behind a rounded surface, over a
   backdrop that moves.
2. **Glass over the desktop** (desktop only): the real desktop blurred
   behind a transparent window.
3. **Our own GPU-drawn content:** the character, possibly in three
   dimensions, and the backdrop, with glass over them.
4. **Motion:** springs, a menu that grows out of its control, parts that
   stay on screen across a change.
5. **Long lists:** 100,000 items on the desktop, smooth on a phone.
6. **Screen readers,** and the system's settings for reduced motion,
   reduced transparency and text size.
7. **Text input in every language.**
8. **System features:** tray, global shortcuts and window placement on
   the desktop; share target, notifications, the voice service and
   kiosk mode on a phone.
9. **Screens described at run time** (A2UI), of any depth.
10. **A stable release, and a licence** that fits GPLv3 and hardware
    that is sold.

## Desktop

| Need | Slint 1.19 | GPUI, fork gpui-ce 0.3 | GTK 4.24 | iced 0.14 |
|---|---|---|---|---|
| 1 Glass inside the window | Yes | Yes, since June 2026 | Yes, CSS `backdrop-filter` | No |
| 2 Glass over the desktop | No, until it moves to winit 0.31 | Yes on Wayland, macOS, Windows | Yes on Wayland | Partly |
| 3 Our own GPU content | Yes | Yes on Linux; macOS by a switch; Windows not yet | Partly, through OpenGL only | Yes |
| 4 Motion | Yes | Yes | Yes | No springs |
| 5 Long lists | Draws visible rows; not measured | Draws visible rows | Not measured | No list that draws visible rows only |
| 6 Screen readers | Yes | Yes, with open faults | Yes | No |
| 8 Tray and shortcuts | Tray yes; shortcuts from a separate crate | Both from separate crates, as shipped apps do | Tray from a separate crate | Not checked |
| 8 Layer shell | Not found | Yes | Yes, not on GNOME | Yes, through a separate crate |
| 9 A2UI | Limited to seven levels in the one renderer | Natural; three renderers exist | No renderer | One renderer |
| 10 Release and licence | Stable; GPLv3 | A fork, before 1.0; Apache 2.0 | Stable, a C library with Rust bindings; LGPL | Last release December 2025; MIT |

Notes:

- **gpui-ce** is the only GPUI fork with both the blur inside a window
  and our own GPU content. About two people keep it up, and its last
  merge from Zed was on 3 September 2026. A launcher under GPLv3,
  `look`, ships on it. Whether it redraws only what changed is unclear,
  which matters with a backdrop that always moves.
- **gpui-fast,** Longbridge's fork, redraws only what changed and has our
  own GPU content, but has no blur inside a window.
- **Zed's own crate** is still 0.2.2. When a new one ships, an
  application on a fork would move to it.
- **Slint's gaps can be filled with our own code:** the Wayland blur and
  layer shell, global shortcuts through the `global-hotkey` and `ashpd`
  crates, and reduced motion read from the desktop.
- **winit,** the window library under Slint, iced and others, blurs the
  desktop on Wayland on its main branch since April 2026. It is in beta
  as 0.31. Slint gets the blur when it moves to that version.
- **GTK 4** would need our own look written in CSS, our own bridge
  between OpenGL and wgpu for the character, and our own A2UI renderer.
  It is weaker on macOS and Windows.

Weaker or unsuitable:

| Toolkit | Why |
|---|---|
| Freya | No way to show our own GPU content, no layer shell, one maintainer |
| egui | No real glass and no springs |
| Makepad | Screen readers closed as "not planned" on 23 November 2026 |
| Xilem | Calls itself experimental; no blur |
| Dioxus Native (Blitz) | Beta; blur with one renderer only. Worth watching |
| Qt from Rust (cxx-qt) | Calls itself early; most of the UI would be QML, not Rust |
| Tauri, and Dioxus on the desktop | A web view. On Linux that is WebKitGTK, where blur is slow and has open faults, and the window blur is unsupported |
| Flutter | No screen reader on the Linux desktop; the UI is Dart |
| Floem, Ribir | No recent release or activity |

## Phones and tablets

| Need | Compose now, SwiftUI later, over a Rust core | Compose Multiplatform on both, over a Rust core | Flutter over a Rust core | Slint |
|---|---|---|---|---|
| 1 Glass | Yes. Haze 2.1 on Android 12 and later, a tint before; materials on iOS | Yes, Haze on both | Yes; cost on old tablets not measured | Yes from 1.19; cost not measured |
| 3 The character, with glass over it | Partly. A GPU surface can be shown; Haze cannot blur one kind of surface, the other is unclear | Partly, the same | Partly; the bridge for wgpu is very young | Likely, not confirmed |
| 4 Motion | Yes | Yes | Yes | Springs yes; shared parts by hand |
| 6 Screen readers | Yes | Yes | Yes | No. The work is in review, partly merged |
| 6 Reduced transparency | Yes | On Android | Not offered; needs own code | Not found |
| 7 Text input | Yes | iOS still being fixed | Yes | Open faults |
| 8 System features | Native | Native | Native, through channels | Native code beside it |
| 9 A2UI | Official. Android draws 0.9.1 only; iOS draws 1.0 | No renderer | Official, draws 1.0 | The one renderer cuts off at seven levels |
| 10 Oldest Android | Android 6 or 7 | The same | Android 7 | Android 8 |
| Shipped with a Rust core | Element X, Bitwarden, Firefox, Proton Mail, 1Password | None found | RustDesk, GPLv3, on F-Droid | None |

Notes:

- **How much is Rust.** In every route the protocol, sync, storage,
  voice and the character are Rust, and the system features are native.
  With an architecture such as Crux (<https://github.com/redbadger/crux>,
  Apache 2.0, before 1.0) the state of each screen lives in the core as
  well, and the native side only draws. Bindings are generated by
  UniFFI, which Element X and Firefox use.
- **Compose Multiplatform** gives one Kotlin UI for both phones. It
  loses the official SwiftUI renderer for A2UI and has none of its own.
- **Flutter** has the only official renderer that draws A2UI 1.0 on
  Android. Its UI and its A2UI code are Dart.
- **Slint** is closer to phones than our earlier research said: it has
  the blur on Android and reads the system's text size. No phone app
  built on it was found in a store.

Unsuitable:

| Toolkit | Why |
|---|---|
| Makepad | No screen reader, closed as "not planned" |
| Dioxus, Tauri | A web view; blur is costly on old tablets; no official share or voice-service parts |
| egui, Xilem, Freya | No glass, or experimental on Android |
| GPUI | See [GPUI, and A2UI on it](gpui.md) |
| React Native | Blur is slow before Android 12; no gain over native screens |

Found along the way, whatever is chosen:

- The ready-made models of the wake word detector openWakeWord are
  under a non-commercial licence.
- On Android 15 a service that uses the microphone cannot start by
  itself when the device starts; a person starts it.
- A real kiosk lock needs the app to be the owner of the device.

## Web

A page for the admin panel must be built from ordinary HTML elements.
That gives screen readers, the browser's own text behaviour, and CSS
`backdrop-filter` for the glass.

| Route | State | For | Against |
|---|---|---|---|
| Leptos, Rust in the browser | 0.8.23 stable; 0.9 at release candidate | Rust; small for a Rust framework; all browser features reachable | One main maintainer; component libraries are thin; no kept-up list for very long tables; starts about five times slower than the fastest JavaScript framework |
| Dioxus, Rust in the browser | 0.7 stable | Rust; accessible parts including a long list; better tools | Twice Leptos's size; its team now works mainly on its native renderer |
| A JavaScript framework over the Rust core in WebAssembly | Svelte 5, Solid 2, React 19 and Lit 3 are all stable | Fast start; mature accessible parts and lists; the official A2UI renderers | The UI is not Rust |
| Rust drawing into a canvas (Slint, egui, Makepad, Blitz) | Works | Rust; one look with the desktop | No screen reader, no browser text behaviour, large downloads. Slint's own guide advises against it for web applications |

Notes:

- **Yew** is in maintenance and **Sycamore** is one person's project.
- **The core compiles for the browser.** `wasm-bindgen` is maintained.
  Storage works through SQLite in the browser: `rusqlite` builds for it
  since November 2026. This answers the open question on the voice page
  in part; it was not built.
- **A2UI on the web.** The official renderers are for Lit, React and
  Angular, and draw version 1.0. Their basic components are plain web
  components, so they can sit in a page built with any framework.
  Assumed: that includes a Leptos page. No A2UI renderer for Leptos
  exists. One is planned in <https://github.com/oku-theory/a2ui-rs>,
  and not started.
- **The voice page** has to start fast on an old tablet and to capture
  sound. Sound capture from Rust needs some hand-written JavaScript.
- **Old tablets.** A Rust page needs Chrome 96 or Safari 15 at least; a
  Svelte page runs on Chrome 87 and Safari 14. Android 8 and 9 stay on
  Chrome 138, which has the blur. The character needs WebGL 2, because
  WebGPU is missing on most old tablets. Start-up time on a tablet was
  not measured for either.

## One toolkit everywhere

| Toolkit | Desktop | Phones | Web | Biggest gap |
|---|---|---|---|---|
| Slint | Yes | No screen reader yet | Canvas only | Screen readers on phones and in the browser |
| GPUI | Fork or unreleased | Android unofficial | Canvas only | Phones |
| Dioxus | Web view | Web view | Yes | Blur in the web view on Linux and old tablets |
| Tauri | Web view | Web view | The same UI | The same, and no tray or shortcuts on phones |
| Makepad | Yes | Yes | Canvas only | No screen reader, by decision |
| Flutter | No screen reader on Linux | Yes | Canvas, screen reader by a switch | The UI is Dart |

## What the findings point to

This is the researcher's reading. The owner decides.

- **Desktop:** build the first task twice, once on Slint and once on
  GPUI, and choose from the result. The task would be the launcher
  window with glass over a moving backdrop, the list of 100,000 items, a
  nested described screen and a GPU-drawn picture. Until Zed's crate
  ships, GPUI means the fork gpui-ce.
- **Desktop fallback:** GPUI or Slint, whichever is not chosen, in place
  of iced.
- **Phones:** stay with native screens, and keep the state of each
  screen in the Rust core. Test early whether glass can be drawn over
  the character. Look at Slint again once its screen reader work on
  Android is released.
- **Web:** Leptos for the admin panel, with A2UI drawn by the official
  web components if that works in a test. For the voice page the
  findings favour a small JavaScript page over the Rust core, for its
  start-up time and its reach on old tablets. It can be decided later.
