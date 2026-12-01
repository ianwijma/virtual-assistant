# Design tokens and bundled assets

How the design tokens are kept and turned into CSS, and
which fonts, icons and sounds ship with every client. Part of [the
technical design](README.md). What the tokens look like is in [the
visual tokens](../visual/tokens.md).

Status: draft.

## One source

One set of tokens is the single source of colour, type, spacing, shape,
motion and assistant visuals. No client holds a colour, a size or a
timing of its own, and a component uses tokens only. See
[components](../visual/components.md).

- **The source is in the Design Tokens format** of the W3C community
  group. A token that has a light and a dark value is kept in that form.
- **A small generator of our own, written in Rust, is a build step.** It
  reads the source and writes CSS.
- **The token source and the assets are kept together,** apart from the
  code. Where each lives is settled with the layout of the repository.
  See [repository](repository.md).
- **The build checks the contrast.** Text on each accent, status colour
  and background must reach a contrast of at least 4.5 to 1. It is one
  of the few tests in CI, a small calculation that guards every later
  change of a colour. It measures on what is really drawn: `bg` with
  its 3% of the accent, and a plain panel with its tint, under each of
  the seven accents, in light and dark.
- **The first token values are agreed** and are tuned when real screens
  are built. The source holds them. [The visual tokens](../visual/tokens.md)
  describe them, and the web form
  [tokens.css](../visual/examples/tokens.css) stays for the example
  pages, kept in step with the source by hand.

Where it lives:

| Part | Place |
|---|---|
| The source | `packages/tokens/src`: one resolver file, and one token file for each theme, density, motion form and accent |
| The generator | `xtask/src/tokens`, run with `cargo run -p heem-xtask -- tokens` |
| The output | `packages/tokens/generated`: `tokens.css`, the Tailwind theme `tailwind.css`, and `motion.ts` with the timings for Motion |

- **The output is kept in git.** A test in CI fails when it is not
  current with the source.
- **What CSS works out from the accent is described in the source,** in
  an extension of a token, and the generator writes the `color-mix`.
- **A page chooses with classes:** `light` or `dark` to force one,
  `compact` for the compact density, `accent-` and a name for an accent,
  and `reduced-motion`. Without a class it follows the device, is roomy
  and uses Tide.
- **A build must leave `light-dark()` as it is.** A tool that rewrites
  it for older browsers works it out once for the whole page, and a
  part that is forced light or dark then keeps the wrong colours.

## Output

The output is one theme, a style sheet of CSS custom properties, used by
every client: the desktop client, the phone and tablet app, the admin
panel and the voice page.

The components are styled with Tailwind CSS. From the same source the
generator also writes a Tailwind theme that points at the custom
properties, so a Tailwind class resolves to a token. The glass and the
few styles Tailwind cannot express stay as hand-written CSS on the same
custom properties.

- **Component animations use Motion** (once Framer Motion, MIT), with
  the timings from the motion tokens.
- **The approved component pages stay in `docs/` as reference.** They
  are HTML with hand-written CSS on the tokens. Each component is
  checked against its page, and the pages are not shipped.

- **Every colour token has a light and a dark value,** and the output
  carries both.
- **Density has a roomy and a compact value** for the tokens that depend
  on it, and the output carries both. Which one a device uses is a
  setting of the device. See [clients](clients/README.md).
- **The seven built-in accents are part of the token set,** by name:
  Tide, Ember, Aurora, Moss, Blossom, Cherry and Graphite. Each has a
  main colour, a second colour and the colour of text on it, in light
  and dark. A new household starts with Tide.
- **An accent of a person's own is not in the token set.** It is two
  colours stored with the setting it was chosen for, and the tokens made
  from it are worked out as below.
- **The example components are the base for the components.**
  [components.css](../visual/examples/components.css) is built from the
  tokens, and the shared component library builds the same components
  for every client.
  The catalog components of [A2UI](a2ui.md) are built from the same
  parts.

## Tokens made from the accent

A token made from the accent, such as the soft colour of the ring around
a person's photo, is worked out wherever the accent changes. The accent
can change at run time, on a device as well as on the server: a person
chooses another accent, a household tablet takes the accent of the
person it recognises, and an accent is previewed before it is saved. So
the working out is not only a build step. The same rule gives the same
colour on every device.

The Rust core gives the accent, and pushes a change of the accent to the
UI. Every colour made from the accent is worked out in the UI with CSS,
since that is presentation. Relative colours and `color-mix` work in
WebKitGTK, which is verified from documentation in
[Tauri 2 as the shell](../../reference/tauri.md).

## Bundled assets

Every client carries these. Every one must allow use in hardware that
is sold. See [licensing and hardware](licensing-and-hardware.md).

| Asset | Used for | Licence, as far as it is checked |
|---|---|---|
| Inter | All interface text, in every client | SIL Open Font License 1.1, no Reserved Font Name |
| JetBrains Mono | Logs and timelines | SIL Open Font License 1.1, no Reserved Font Name |
| Phosphor icons, outlined | Every icon | MIT |
| Our own icons, in Phosphor's style | Where the set lacks an icon | CC BY-SA 4.0 |
| The logo, and its solid small form | The apps, the tray icon, the web pages | The owner's trademark. See [licensing and hardware](licensing-and-hardware.md) |
| Our own sounds, plain tones | Feedback, timers, notifications | CC BY-SA 4.0; the tones are replaced later |

- **The fonts and the icons are bundled as they are,** through the
  packages `@fontsource-variable/inter`,
  `@fontsource-variable/jetbrains-mono` and `@phosphor-icons/react`.
  Because the fonts have no Reserved Font Name, a subset may keep the
  names.
- **Every app has a "Licences" screen under About,** generated at build
  time, with each copyright line and licence text.

- **No client uses the font of its platform.** Text looks the same on
  every device. Text still follows the text size set on the device.
- **The logo is kept in one place,** `packages/assets/logo`, which the
  clients bundle and the README shows.
- **The tray icon is the solid small form of the logo,** in one colour.
- **The sounds are plain tones for now,** made by us, and are replaced
  later or before the first release. There are three: a notification,
  an alarm that also serves a timer, and the tone when an assistant
  starts to listen. A script in `packages/assets` makes them.

## Verified and assumed

Verified on 30 November 2026: Inter and JetBrains Mono are under the SIL
Open Font License 1.1 with no Reserved Font Name.

Verified on 28 November 2026:

- The Design Tokens format reached its first stable version, 2025.10,
  in October 2025. Its resolver module can hold a light and a dark value
  for one token.
- Style Dictionary is under the Apache 2.0 licence.

Verified on 2 December 2026, by the generator's check:

- Every checked pair reaches a contrast of at least 4.5 to 1, after
  four light values were darkened a little. The lowest is Cherry as
  text on `bg`, at 4.50. See [the visual tokens](../visual/tokens.md).

Assumed:

- That the format's alias and extension rules carry what the generator
  needs.

## Open questions

- How do the type sizes follow the text size set on the device? The
  sizes are in pixels, as on the approved pages, which a larger default
  text size in a browser does not change. They could be written in
  `rem`, or each client could scale them from the device's setting.
- Reading: the first set of sounds is three plain tones: a
  notification, an alarm that also serves a timer and is repeated while
  it rings, and the tone when an assistant starts to listen. "Feedback"
  names no event of its own yet, so it has no sound.
- Reading: now that the token source exists, it holds the values. The
  source follows `tokens.css` where the visual tokens document words a
  value differently. The font families are named as the bundled fonts
  name themselves, "Inter Variable" and "JetBrains Mono Variable".
