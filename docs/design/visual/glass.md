# Glass

The frosted glass material and where it is used. Part of
[the visual design](README.md).

Status: agreed.

## Design

- **Frosted glass is the design language.** Surfaces look like frosted
  glass: what is behind them shows through, blurred and softened.
- **Apple's Liquid Glass is the main inspiration,** as seen in the
  current versions of iOS and macOS. The look is clean and light.
- **It is the same in every client,** including on Linux, Android and the
  web, where the platform does not provide the material and we draw it
  ourselves.
- **It has a light and a dark form.**
- **The glass is thin and clear, with a bright edge.** What is behind a
  surface is blurred and its colour shows through strongly. A thin light
  edge and a soft shadow lift the surface. There is no bent light at the
  edges and there are no moving highlights. This is "More glass" on
  [the material board](examples/material-board.html).
- **Our own backdrop is strong in colour,** so that the glass has
  something to show.
- **A wallpaper comes from a gallery.** An admin makes a gallery of
  pictures and assigns it to one household device or to all of them. A
  wallpaper is only for a household device; every other screen shows
  our own backdrop.
- **Members of the household will be able to add pictures to a
  gallery,** when the admin allows it. Guests cannot. This comes close
  to the first release.
- **The glass has three levels of see-through,** as a setting. The speed
  of the blur is not measured ahead; on a device where it is slow, a
  thicker or solid level is chosen.
- **On Linux the launcher blurs the real desktop where the desktop can
  do it.** A small crate of our own asks the desktop for the blur:
  through `ext-background-effect-v1` on Wayland, through KDE's own
  protocol, and through the KDE property on X11. The fallbacks are in
  [the desktop client](../technical/clients/desktop.md#glass-over-the-desktop).
  Where the desktop cannot blur, such as under Sway, on most of
  X11 and on Pop!_OS 22.04 (GNOME 42 on X11), the launcher shows our own
  backdrop. There is also an option to make it see-through without blur.
- **On macOS and Windows the system's own material is used behind the
  window:** the macOS material and Windows Acrylic.
- **On Linux the glass is drawn by one canvas.** It draws our backdrop,
  the figure and the blurred area under each glass panel, on the graphics
  card. CSS `backdrop-filter` is not used for the glass in the Linux
  desktop client. Glass over page content, such as a menu over a list,
  gets a thicker tint and no blur, because a canvas cannot read the
  page's other content in WebKitGTK. Other clients are as described
  elsewhere in this file. See
  [desktop](../technical/clients/desktop.md).
- **Where the blur fails on Linux, the glass shows the flat tint.** This
  is accepted for now and looked at again after the first builds. The
  figure has no simpler form. Glass over the figure blurs the figure's
  canvas, like anything else behind it.
- **The launcher's glass stays as designed over any desktop.** Its text
  can be hard to read over some windows, and that is accepted for now.
  Thickening the glass by what is behind it is an idea for after the
  first release.
- **Our own backdrop moves.** Its fields of colour drift slowly, and it
  reacts to the assistant in two ways: with one calm movement for each
  state, such as listening, thinking and speaking, and with the sound of
  the voice on top of that. With
  reduced motion it is still or only drifts. See [motion](motion.md).
- **In dark the backdrop is calmer.** Its colour is about half as strong
  as in light, on a darker base, so that secondary text on thin glass
  stays readable. This is "Calmer dark backdrop" on
  [the dark text board](examples/dark-text-board.html).
- **The desktop launcher is clear glass:** about half see-through, so the
  desktop behind it is clearly there. This is "Clear glass" on
  [the launcher board](examples/launcher-board.html).
- **The glass itself is neutral.** It has no colour of its own. Colour
  comes from what is behind it and from the
  [accent](colour.md).
- **Glass is for what floats above the content:** bars, the launcher,
  sheets, menus, cards and controls. The content itself, such as a long
  list, a log or a page of text, is plain: it has no blur and lets only a
  little of the backdrop's colour through. This keeps text readable and
  keeps long lists fast.
- **Text on glass is kept readable without thickening the glass.**
  Secondary text is firmer than on a plain surface. A coloured word, such
  as a status, never sits straight on glass: it sits in a small solid
  chip. A link is underlined in the text colour, so it needs no chip. The backdrop of the Graphite accent is
  drawn from its grey, not from its near black or near white. This is
  "Thin glass, firmer text" on
  [the readability board](examples/readability-board.html).
- **A device that is too slow for the blur shows a simpler form:** a flat
  translucent tint in the same colour and shape, without the blur. It is
  the same look with less effect, not another theme.
- **The device's accessibility settings are followed.** With reduced
  transparency or increased contrast set on the device, glass becomes
  solid.
- **The low-power screen of a tablet has no glass.** It is black, with
  dim content on it. See
  [phone and tablet app](../technical/clients/mobile.md).
- **The three levels are clear, thicker and solid.** Clear is the glass as
  designed. The level is set per device.
- **The pictures of a gallery change by themselves,** every few minutes,
  with a slow fade.
- **With reduced motion the backdrop is still.**
- **The backdrop is still in low-power mode.**
- **Where the desktop cannot blur, our own backdrop is what the launcher
  shows at first,** and see-through without blur is switched on by the
  person.

## What is behind the glass

Glass only looks like glass when there is something behind it. A glass
panel over a plain white page looks like a plain white panel.

| Where | What is behind the glass |
|---|---|
| The desktop launcher | Whatever is behind its window: the person's desktop and open applications, blurred. Where a desktop cannot provide this, our own backdrop |
| A household tablet | A wallpaper, such as a family photo, shown in full while no assistant is active. When an assistant is active, our own backdrop takes its place as the stage for the character. See [assistant visuals](assistant-visuals.md) |
| Everywhere else | Our own backdrop: a soft field of colour that takes the [accent](colour.md), the same on every device |

## What it costs

Blurring what is behind a surface is work for the device, on every frame
in which that content moves. Two places are at risk:

- The desktop client must appear within 100 ms and stay fast over long
  lists. See [desktop](../technical/clients/desktop.md).
- A household tablet is a reasonably modern one, at most about four
  years old, and is on all day. See
  [phone and tablet app](../technical/clients/mobile.md).

A client that cannot afford the blur shows the simpler form of the
material.

## Verified and assumed

Verified on 28 November 2026, by calculation from the token values, over
the strongest part of our own backdrop for every accent:

- With "Thin glass, firmer text", main text on glass has a contrast of at
  least 8.6 to 1 in light and 4.7 in dark. Coloured words in solid chips
  have at least 5.0 in light and 5.4 in dark.
- Secondary text on glass has at least 5.8 in light. In dark it has at
  least 7.0 with the calmer backdrop; it was 3.8 before.
- In the launcher over a desktop that is not ours, main text falls to
  2.6 in dark over a white window, and to 4.6 in light over a black one.

Verified on 28 and 29 November 2026, from documentation, source code and
issue trackers:

- Our demos already write CSS `backdrop-filter` with the `-webkit-`
  prefix that WebKitGTK needs.
- In WebKitGTK, on Linux, the CSS blur runs on the processor (WebKit bug
  240865). Its cost is not measured.
- On a transparent window with an NVIDIA card, WebKitGTK is unreliable:
  crashes, black corners and stale pixels (Tauri issue 14924). The
  workaround for the blank window switches the blur off (WebKit bug
  303811), so the glass becomes the flat tint.
- A window can ask for the desktop behind it to be blurred on Wayland
  through the `ext-background-effect-v1` protocol, which GNOME 51, KWin
  6.7, COSMIC 1.11, Hyprland 0.57 and niri 26.04 offer, and Sway does
  not. Tauri does not offer it. One Tauri app, Waypoint (Apache-2.0),
  does it from Rust, through GTK's own Wayland surface (pull request 181,
  October 2026), and it is not confirmed as tested on KDE.
- On Android the screens are drawn by the system web view, which blurs
  with `backdrop-filter`.

Verified on 2 December 2026, on the owner's machine (Pop!_OS 22.04,
GNOME 42 on X11), from his screenshot of release candidate v0.0.1-rc.2:

- A see-through (transparent) Tauri window works there: the desktop shows
  around the launcher.
- CSS `backdrop-filter` blurs the figure's WebGL canvas there.
- That page ran at 60 frames per second (95th percentile frame time
  17 ms), and the trial read 624 ms from the start of the program to just
  after its first frame.

Verified on 2 December 2026, on the same machine, with release candidate
v0.0.1-rc.3:

- With the see-through background on, the applications behind the trial
  stayed sharp in both ways of drawing. Only what the window itself
  draws was blurred.
- The owner found that the canvas glass looks better than the CSS glass
  on our own elements.

Assumed:

- The speed of the canvas glass on a real graphics card is not measured.
  Which graphics card the owner's machine has is not known; WebKit hides
  its name.
- Glass over the figure looks right in Chromium and Safari. No source was
  found.
- The blur is fast enough on a tablet and within the 100 ms of the
  launcher. Nobody has measured this.
- X11 can blur behind a window only under KDE.
- A blur of the desktop behind the launcher works through the crate that
  follows Waypoint. Nobody has confirmed it, so the first build shows it.

On macOS and Windows 11 the blur is Tauri's built-in window effects, after
the first release. Acrylic on Windows 11 redraws badly while a window
changes size. iOS was not looked into.

## Open questions

- Can the launcher find out how bright the windows behind it are? This
  is to be looked into for after the first release.
- Reading: "the canvas effect looks way better on our own elements"
  means that the owner chose the canvas for the glass on Linux. "If the
  operating system supports blurring behind the window, we should be
  see-through; where it does not, we show our own background" is what
  the design already says, so nothing changed there.
