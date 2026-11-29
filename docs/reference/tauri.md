# Tauri 2 as the shell of the desktop client and the phone app

Research into one Tauri 2 project that holds the Rust core and a
TypeScript UI, built for the Linux desktop and for Android. It follows
[a JavaScript front end](javascript-front-end.md). Nothing here is
decided. The questions it raises are in
[the open questions](../open-questions.md).

Researched on 29 November 2026 from documentation, source code, release
notes and issue trackers. Nothing was built or measured. A claim is
verified where a source is named, and assumed where it says so.

The Android research was briefed with tablets on Android 8 to 11 in
scope. Since then a household tablet is at most about four years old
(decision 594), so those findings are kept short.

## In short

- **On Linux, most of the design language can be drawn, and not all of
  it as written.** Motion, colour, type and layout work. The glass and
  the figure work in a weaker form on some machines. Placing windows and
  the global shortcut are limited by the desktop, not by Tauri.
- **On Android, Tauri carries the screens and little else.** The voice
  service, kiosk mode, push without Google, the sound routing and the
  light sensor are Kotlin that we write, whichever shell is chosen.
- **The alpha Tauri runtime with its own Chromium is not the way out on
  Linux.** It draws better inside the window and makes the window itself
  worse.

## Linux: the design language in WebKitGTK

Tauri 2 on Linux draws with the system's WebKitGTK.

| Need | State | Note |
|---|---|---|
| Springs, View Transitions, `@starting-style`, scroll-driven animation | Yes | In every distribution below |
| A menu unfolding out of its control | Yes | Our demos use `clip-path` and `@property`. `interpolate-size` is missing and not needed |
| OKLCH, `color-mix`, relative colours, `light-dark()`, an accent made at run time | Yes | |
| Bundled variable fonts, tabular figures | Yes | |
| Container queries, anchor positioning, popover, dialog, `:has`, subgrid | Yes | Anchor positioning from WebKitGTK 2.50 |
| Glass: blur and raised colour, three levels | Weaker | Only with the `-webkit-` prefix, which our demos already write. The blur runs on the processor (WebKit bug 240865). Its cost is not measured |
| Glass on a transparent window with an NVIDIA card | Unreliable | Crashes, black corners and stale pixels (Tauri issue 14924). The workaround for the blank window switches the blur off (WebKit bug 303811), so the glass becomes the flat tint |
| Blur of the real desktop behind the launcher | With our own code | One Tauri app does it from Rust: it takes GTK's own Wayland surface and asks through `ext-background-effect-v1`, KDE's protocol and the KDE X11 property (Waypoint pull request 181, October 2026). Not confirmed as tested on KDE |
| The figure in WebGL 2 | Weaker | It can fall back to software drawing with no error, and the page cannot read which card it has. A simpler figure has to be a setting |
| A window shadow | With a workaround | Not supported on Linux; drawn in CSS inside a padded window (assumed) |
| Placing a window, always on top | Not on GNOME | Wayland lets no window place itself. Layer-shell does it on KDE, COSMIC, Hyprland, niri and Sway. GNOME has no layer-shell |
| Focus when the shortcut shows the launcher | With a workaround | Focus-stealing prevention gets in the way (Tauri issue 6310) |
| A global shortcut on Wayland | Not on COSMIC, nor on GNOME before 48 | Tauri's own plugin is X11 only. The portal works on GNOME 48, KDE and Hyprland. The fallback is a command the person binds in the desktop's own settings |
| Text size and dark mode follow the system | With a workaround | Rust reads the setting and passes it on |
| Reduced motion | Yes | |
| Increased contrast, reduced transparency | Partly, and no | Our own settings cover both |
| Microphone | With a workaround | Captured in Rust, and the level is sent to the page |
| Tray icon | Yes | Click events are not sent on Linux. GNOME needs an extension (assumed) |
| Clipboard | Weaker on GNOME | It falls back to the X11 clipboard |
| Screen reader | Yes (assumed for Tauri) | Orca works with WebKitGTK |
| Start-up and memory | Not measured for us | An empty Tauri app on Linux: 0.7 s and about 250 MB at its peak (Tauri's benchmark) |

Placing windows and the global shortcut are limits of each desktop. They
are expected to hold for any toolkit; that was not checked here. The open
questions hold them for the desktop client.

**What each distribution ships.** The newest WebKitGTK is 2.54.3. The
faster compositor and the fix for stacked blurs came in 2.54.

| Distribution | WebKitGTK | Updates |
|---|---|---|
| Ubuntu 24.04 and 26.04 | 2.52.6 | New versions as security updates, some months behind |
| Pop!_OS 22.04, the owner's machine | 2.50.4 | Looks frozen |
| Debian 13 | 2.54.3 | As security updates |
| Fedora 43 and 44 | 2.54.2 and 2.54.3 | As updates |
| Arch | 2.54.3 | Rolling |

**The runtime with its own Chromium** (Tauri 3 with CEF, alpha) blurs on
the graphics card and draws WebGL 2 reliably. It runs through XWayland
only (Tauri issue 16480), so it has no layer-shell, shows a black screen
when transparent (issue 15718), and loses typing after the window is
hidden (issue 16251).

## Android

Tauri is at 2.13.0, with a patch every one to three weeks. The team has
published no plan for mobile, and about 90 issues on Android are open.
Apps built with it are in Google Play and in F-Droid. None found builds
reproducibly for F-Droid.

| Need | State | Note |
|---|---|---|
| The screens | Built in | The system web view. An app cannot bring its own engine |
| Microphone while the app is open | Built in | In the page, or in Rust through `cpal` |
| Listening for the wake word with the screen off | Kotlin of our own | A foreground service of the microphone kind. One community plugin exists, with one maintainer |
| The core running without the screens | Kotlin of our own | A service started at boot or for a sync never starts Tauri, so the core needs its own entry point |
| Sound focus and Bluetooth routing | Kotlin of our own | |
| Notifications with buttons and a reply | Official plugin | A reply while the web view is closed is not handled (assumed) |
| Push without Google's service | Kotlin of our own | No plugin found |
| Receiving a share | Community plugin | One maintainer |
| Links into the app, clipboard, fingerprint, vibration | Official plugins | |
| Kiosk mode | Kotlin of our own | The Tauri team does not plan to work on it (issue 12634) |
| The light in the room | Kotlin of our own | |
| Finding the server on the network | Community plugin | One maintainer. Android 17 needs a new permission for the local network |
| Sync in the background | Kotlin of our own | |
| The back gesture | Built in, since 2.13 | |

- **A process that outlives its screens is new ground for Tauri.** An
  app swiped away while its service ran came back as a blank screen
  until 2.13.0, released the day before this research. Tauri also ends
  the process when the last window closes unless the app prevents it
  (issue 15671, still open).
- **The Kotlin is the same work in any shell.** Capacitor has more
  plugins, each with one or two maintainers, and its voice service would
  be our own Kotlin too. A rough size for it is 1,000 to 2,000 lines
  (assumed).
- **A device-owner app,** which a kiosk tablet is, is exempt from some
  limits on starting a microphone service. Whether it may start one at
  boot was not confirmed.
- **The web view:** Android 10 and later still gets new versions. Text
  follows the system's size. Dark mode needs a meta tag. TalkBack works,
  and adds the word "WebView" to the title.
- **Size:** about 40 MB for one kind of processor.

## iOS, in brief

Tauri is still adding basics on iOS. The microphone in the web view goes
silent in the background, which matches the design: an iPad listens only
while the app is open.

## What the findings point to

This is the researcher's reading. The owner decides.

- **Tauri 2 is sound for the screens on both platforms,** and one
  project builds both.
- **On Android the voice service is its own piece,** in Kotlin over the
  Rust core, and should be designed as such from the start.
- **On Linux the glass and the figure need their weaker forms ready,**
  as settings a person can switch, since the app cannot tell when it
  needs them.
