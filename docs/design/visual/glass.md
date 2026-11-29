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
  do it,** through the Wayland protocol for it, with a small piece of
  our own code. Where the desktop cannot blur, such as under Sway and on
  most of X11, the launcher shows our own backdrop. There is also an
  option to make it see-through without blur.
- **Where the blur fails on Linux, the glass shows the flat tint,** and
  the figure has a simpler form, as a setting. This is accepted for now
  and looked at again after the first builds.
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

- The glass is CSS `backdrop-filter` in every client. Our demos already
  write it with the `-webkit-` prefix that WebKitGTK needs.
- In WebKitGTK, on Linux, the blur runs on the processor (WebKit bug
  240865). Its cost is not measured.
- On a transparent window with an NVIDIA card, WebKitGTK is unreliable:
  crashes, black corners and stale pixels (Tauri issue 14924). The
  workaround for the blank window switches the blur off (WebKit bug
  303811), so the glass becomes the flat tint.
- A window can ask for the desktop behind it to be blurred on Wayland
  through the `ext-background-effect-v1` protocol, which KDE, GNOME,
  Hyprland, COSMIC and niri support, and Sway does not. Tauri does not
  offer it. One Tauri app does it from Rust, through GTK's own Wayland
  surface (Waypoint pull request 181, October 2026), and it is not
  confirmed as tested on KDE.
- On Android the screens are drawn by the system web view, which blurs
  with `backdrop-filter`.

Assumed:

- Glass over the figure, drawn in a canvas, looks right in Chromium and
  Safari. No source was found.
- The blur is fast enough on a tablet and within the 100 ms of the
  launcher. Nobody has measured this.
- X11 can blur behind a window only under KDE.

Not looked into: how the blur is drawn on macOS, Windows 11 and iOS.

## Open questions

- Can the launcher find out how bright the windows behind it are? This
  is to be looked into for after the first release.
- Whether glass drawn with CSS looks right over the figure, which is
  drawn in a canvas, in the Android web view and in WebKitGTK.
- Can the glass be blurred on the graphics card in another way than CSS
  on Linux? The owner asked whether a canvas under or inside a glass
  component could draw the blur itself. That can only blur what we draw
  into the canvas ourselves, such as our own backdrop and the figure; a
  canvas cannot read the page's other content. WebGL on WebKitGTK can
  itself fall back to software drawing. Neither was researched. The other
  way is a shell with its own Chromium: the Tauri runtime with Chromium
  is in alpha and runs through XWayland only, and Electron is the
  fallback already named.
