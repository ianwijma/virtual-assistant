# GPUI, and A2UI on it

Research into GPUI (<https://gpui.rs/>), the Rust UI framework from the
makers of the Zed editor, as a possible toolkit for the clients, and into
how A2UI fits it, with a look at what Discord builds on. It was done on
29 November 2026, online, from
documentation, source code, issues and pull requests. Nothing was built.

This page records findings. It decides nothing. The toolkits that are
decided are in [clients](../design/technical/clients/README.md), and the
questions this research raises are in
[open questions](../open-questions.md). A wider survey, which also looks
closer at the forks of GPUI, is in
[UI toolkits for each client](ui-toolkits.md).

"Zed main" below means the `main` branch of
<https://github.com/zed-industries/zed> on 29 November 2026. A number
with `#` is an issue or pull request in that repository.

## In short

- **There is no stable GPUI to build on.** The only official crate is
  0.2.2, from October 2025. What we would need is on Zed main only, which
  is before version 1.0 and changes without notice.
- **GPUI has no official Android support.** Zed closed the request as not
  planned. iOS and the browser have official backends, both experimental
  and not published.
- **No screen reader works with GPUI on a phone or in a browser.**
- **"Always fast" is not a guarantee.** GPUI draws only the visible rows
  of a long list, which is what the launcher needs. It also redraws the
  whole window on every frame of an animation, which is costly with a
  backdrop that always moves.
- **GPUI is better than Slint at two things we need:** blurring the real
  desktop behind the launcher, and drawing a screen that is described at
  run time, which is what A2UI is.
- **Slint is better than GPUI at four things we need:** a stable release,
  the blur behind a surface inside a window, showing our own
  GPU-drawn content such as a character, and a tray icon.

## What GPUI is today

Verified:

- The latest crate is 0.2.2, published on 22 October 2025. Nothing has
  been published since (crates.io).
- Its README says it is "still pre-1.0. There will often be breaking
  changes between versions." The site says "For the near future, GPUI is
  tied to Zed."
- It lives inside the Zed repository, as the crates `gpui`,
  `gpui_platform`, `gpui_wgpu`, `gpui_linux`, `gpui_macos`,
  `gpui_windows`, `gpui_ios` and `gpui_web`.
- A repository of its own, <https://github.com/zed-industries/gpui>,
  has existed since 2022. Its one commit, of 23 November 2026, is a
  README that says "See you in a few weeks."
- It is actively worked on: 301 commits from 97 authors to `crates/gpui`
  in the six months to 29 November 2026.
- Its documentation is thin: generated API pages, examples and two short
  documents. There is no guide from Zed.
- There are forks: gpui-ce, a community edition; gpui-fast from
  Longbridge, for speed; and others that republish snapshots of Zed.
- GPUI Kit from Longbridge, earlier named gpui-component, is the main
  component library: more than 75 components, a release about every
  week, version 0.11.0 on 23 November 2026. It pins an exact snapshot of
  GPUI, because new snapshots break it.
- About 100 applications are listed in
  <https://github.com/zed-industries/awesome-gpui>.

From a news report only, not confirmed at the source: Zed will move GPUI
into the new repository and publish a new crate in the coming weeks, with
no stated policy for releases or support.

## Licence

Verified from the `Cargo.toml` files on Zed main:

- `gpui` and every `gpui_*` crate are under Apache 2.0, and so are the
  Zed crates they depend on.
- Zed's own component crate, `ui`, is under GPL 3.0 or later. GPUI does
  not depend on it.
- GPUI bundles no fonts.
- GPUI Kit is under Apache 2.0.

Assumed:

- Apache 2.0 code can be part of a GPLv3 product that is sold in
  hardware. This is a reading of the licences, not legal advice.
- The other dependencies are under permissive licences. No licence check
  was run over the whole tree.

## Speed

Verified:

- GPUI draws with the GPU: wgpu on Linux, over Vulkan or OpenGL; Metal on
  macOS; Direct3D 11 on Windows.
- `uniform_list` draws only the visible rows of a list whose rows have
  one height. `list` does the same for rows of different heights.
- Without a usable GPU it falls back to drawing on the processor:
  llvmpipe on Linux, WARP on Windows.
- Longbridge measured upstream GPUI on Linux at 144 frames a second: one
  animated spinner used 85% of a processor core, and scrolling a list
  39%. Their fork used 11% and 6%. Upstream redraws the whole window on
  every frame. The numbers are the fork's own
  (<https://github.com/longbridge/gpui-fast>).
- On a mid-range phone, a pull request reports frames of 60 to 130 ms
  while a list lays out new rows (#67580).

Not found: measured start-up time, memory use, or use while idle. Zed
gives no figures and no guarantee.

## The desktop client

What the desktop client needs, on Zed main and in Slint 1.19.

| Need | GPUI | Slint |
|---|---|---|
| A stable release | No | Yes, 1.19.1 on 24 November 2026 |
| Blur behind a surface inside a window | No. Two pull requests were closed unmerged (#59026, #63780). The fork gpui-ce has it | Yes, with its Skia and FemtoVG renderers |
| Blur of the real desktop behind the window | Yes on Wayland, with `ext-background-effect` and KDE's protocol (#53746), on macOS and on Windows. Not on X11 | No. The request is still open (slint#2339). The window library under Slint has it on its main branch, not yet released |
| Wayland layer shell, to place a launcher | Yes (#35610) | Not found |
| Our own GPU-drawn content, such as the character | No. A pull request was closed unmerged (#60573). Pixels would be copied on every frame | Yes, from 1.19 |
| Animation and springs | Yes. Springs from August 2026 (#62778) | Yes |
| Reduced motion from the system | No, the application sets it | Yes on Windows and Android |
| Screen readers | AccessKit since May 2026 (#56065), on Linux, macOS and Windows, with open faults | AccessKit, longer in use |
| Text input in every language | Yes | Assumed |
| Tray icon | No. A pull request was closed unmerged (#44047) | Yes |
| Global shortcuts | No | Not found |
| Lists of 100,000 items | Draws visible rows only | Not confirmed; it is the first build task |

Assumed: a tray icon and global shortcuts can come from separate crates
with either toolkit.

Slint's licences, verified at <https://slint.dev/pricing>: GPLv3, a
royalty-free licence that excludes embedded systems, and a commercial
one. We use it under GPLv3.

## Phones and tablets

Verified:

- **Android has no official backend.** The request (#43207) was closed as
  not planned on 11 July 2026 and moved to the personal list of one Zed
  employee, under "Later". A community pull request for Android (#61057)
  was closed unread on 8 August 2026, as too large.
- **Android exists in community projects.** The main one is
  <https://github.com/itsbalamurali/gpui-mobile>, mostly the work of one
  person, at version 0.1.0, built on an unofficial snapshot of Zed. It
  needs Android 8 or later. It can sit inside an ordinary Android screen
  and can hold native views.
- **iOS has an official backend,** merged on 14 October 2026 (#63068). Its
  own description is "experimental … initial support, not full desktop or
  mobile feature parity". It is not published as a crate.
- **Screen readers do not work.** Neither the iOS backend nor the Android
  project connects to AccessKit. AccessKit itself supports Android and
  iOS, so the work is possible and not done.
- **There is no blur behind a surface,** and the window background on iOS
  is fixed to opaque.
- **No GPUI phone app was found in any store.**

Unclear: following the text size of the device; text selection handles;
whether a GPUI view can sit inside a SwiftUI app.

Either way the share target, notifications, the service that keeps voice
running and kiosk mode are written in native code.

## The browser

Verified:

- An official backend, `gpui_web`, has been on Zed main since 26 February
  2026 (#50228). It is not published as a crate.
- It draws into one canvas, with WebGPU or, failing that, WebGL 2. It has
  one window and no file pickers.
- It has no screen reader support.

Assumed: a page drawn into a canvas lacks the ordinary behaviour of text
in a browser, which matters for the admin panel.

## A2UI

### A2UI today

Verified:

- **Version 1.0 is the current specification,** since 6 November 2026.
  Google calls it "the first stable version". Version 0.9 is "previous"
  and 0.8 "deprecated".
- The project moved to <https://github.com/a2ui-project/a2ui>. Its
  licence is Apache 2.0.
- **The official Compose renderer for Android is an alpha,**
  `androidx.a2ui.compose` 1.0.0-alpha02 of 21 October 2026. It draws
  version 0.9.1 only; version 1.0 is "coming soon". It has the whole
  basic catalog and a way to add our own components.
- **The official SwiftUI renderer draws version 1.0.** It is at 0.12.0,
  before its own 1.0, with recent breaking changes.
- The basic catalog of version 1.0 has 18 components and 14 functions.
  The components: Text, Image, Icon, Video, AudioPlayer, Row, Column,
  List, Card, Tabs, Modal, Divider, Button, TextField, CheckBox,
  ChoicePicker, Slider, DateTimeInput.
- A renderer made by others is listed by a pull request to the project,
  and its maker signs Google's contributor agreement. The project asks
  for an open-source licence, "typically Apache 2.0 or MIT".

Unclear: whether a renderer under GPLv3 would be listed.

### A2UI in Rust

There is no official Rust library. Community work exists. Verified:

- <https://github.com/Liangdi/a2ui>, under MIT, last changed in July
  2026: one shared core and renderers for several toolkits, among them
  GPUI and Slint. It covers the basic catalog. Video and audio are
  placeholders in both.
- A second GPUI renderer exists, days old and without a licence.
- Three core libraries without a UI exist for version 1.0, under MIT or
  Apache 2.0, all changed in the last week of November 2026. One of
  them, <https://github.com/oku-theory/a2ui-rs>, passes part of the
  official conformance tests. Its Leptos renderer is planned and not
  started.

In that project the shared core is about three times the size of one
toolkit's renderer. Most of the work is the protocol, not the drawing.

### How a described screen fits each toolkit

- **GPUI builds its screen in Rust code from data, on every frame.** A
  described screen is data, so it maps on directly: a tree of any depth,
  state kept per component, and long lists that draw visible rows only.
  Both GPUI renderers work this way.
- **Slint compiles its screens ahead of time.** It has no component that
  can contain itself (slint#4218, open). The existing Slint renderer
  therefore flattens the tree and cuts off anything deeper than seven
  levels. Slint's interpreter can compile a screen at run time, but
  cannot add to a screen that is running. Its way of embedding a
  component at run time is still marked experimental.

Assumed: compiling a screen again on every update with the interpreter
loses what a person typed and adds delay. This was not measured.

Neither toolkit has video or audio playback. GPUI Kit has a dialog,
tabs, a date and time picker and Markdown.

### One toolkit on every platform

If one Rust toolkit drew every client, the official Compose and SwiftUI
renderers would not be used.

- **Gained:** one renderer and one build of our catalog in place of
  three, and no waiting for the Compose renderer to reach version 1.0.
- **Lost:** two renderers that Google maintains, with native components
  and the accessibility of each platform.
- **Then carried by the toolkit alone:** phone support and screen
  readers, which GPUI does not have today.

## What Discord does

The owner asked which library Discord used for its phone app, having
heard that Discord moved everything to Rust. Researched on 29 November
2026.

Discord's own posts on X could not be opened. What its chief technology
officer said is taken from press reports, mainly
<https://www.infoq.com/news/2026/11/discord-rust-rewrite-gpui-zed/> of
19 November 2026.

- **Today the phone apps are React Native,** and the desktop app is
  Electron with React. Verified from Discord's own blog, 5 March 2025,
  and from Software Mansion, 9 September 2026.
- **On 4 November 2026 Discord said it is rebuilding its whole client in
  Rust,** under the name "Phoenix": "Electron goes away, and so does
  React Native, mobile keeps native UI but shares app code with desktop
  via Rust."
- **On phones Rust does not draw the screen.** The screens stay native
  and the logic is shared Rust. Which native toolkit is not named.
- **On the desktop the screen is drawn by GPUI,** with Discord's own
  changes to it.
- **In the browser the page stays HTML,** with the logic compiled to
  WebAssembly.
- **Nothing has shipped,** and no date is given.
- Early figures from the same posts, not controlled measurements: on a
  cheap Android phone it loads in under 2 seconds, against about 5 for
  the current app.

This is the same shape as our decided plan for phones: one Rust core
under native screens. Element X and 1Password are built the same way.
The one phone app found whose screen is drawn by Rust is Robrix, on
Makepad, which is unfinished and has no release.

Lessons Discord published about its React Native app, 5 March 2025: on
cheap Android phones a general list component showed blank areas, so it
went back to a list of its own over Android's native one; and one screen
had to be built again natively, which left two codebases to keep up.

## What the findings point to

This is the researcher's reading. The owner decides.

- **Phones:** the findings do not support GPUI. Android is the first
  release and has no official backend, and screen readers do not work.
  Discord, the largest user of GPUI after Zed, keeps native screens on
  phones too.
- **Admin panel:** the findings do not support GPUI. A canvas has no
  screen reader support.
- **Desktop:** the findings are mixed. GPUI answers the launcher's blur
  and suits A2UI. Slint has the release, the glass inside the window,
  the character and the tray. GPUI's own repository and next crate are
  expected within weeks, and would change the first point. Discord
  building its desktop client on GPUI makes it likelier that GPUI is
  kept up for others.
- **Slint and A2UI:** the limit on nested screens is a risk to the
  decided plan, whatever is chosen. It can be tested in the first build
  task, beside the list of 100,000 items.
