# Design tokens and bundled assets

How the design tokens are kept and turned into a theme for each
toolkit, and which fonts, icons and sounds ship with every client. Part
of [the technical design](README.md). What the tokens look like is in
[the visual tokens](../visual/tokens.md).

Status: draft.

## One source

One set of tokens is the single source of colour, type, spacing, shape,
motion and assistant visuals. No client holds a colour, a size or a
timing of its own, and a component uses tokens only. See
[components](../visual/components.md).

- **The source is in the Design Tokens format** of the W3C community
  group. A token that has a light and a dark value is kept in that form.
- **A small generator of our own, written in Rust, is a build step.** It
  reads the source and writes the theme of each toolkit. No existing
  tool writes Slint.
- **The generator is published as a crate** if others can use it, as
  [the overarching design](../README.md) says of anything we build that
  does not exist yet.
- **The first token values are agreed** and are tuned when real screens
  are built. They are listed in [the visual tokens](../visual/tokens.md),
  which holds the values until the source file exists. The web form
  [tokens.css](../visual/examples/tokens.css) is kept in step by hand
  until then.

## Outputs

| Toolkit | Used by | Output |
|---|---|---|
| Slint | The desktop client | A Slint theme |
| Jetpack Compose | The Android app | A Compose theme |
| SwiftUI | The iOS app | A SwiftUI theme |
| CSS | The admin panel and the voice page | A style sheet of custom properties |

- **Every colour token has a light and a dark value,** and each output
  carries both.
- **Density has a roomy and a compact value** for the tokens that depend
  on it, and each output carries both. Which one a device uses is a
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
  tokens, and each client builds the same components in its own toolkit.
  The catalog components of [A2UI](a2ui.md) are built from the same
  parts.

## Tokens made from the accent

A token made from the accent, such as the soft colour of the ring around
a person's photo, is worked out wherever the accent changes. The accent
can change at run time, on a device as well as on the server: a person
chooses another accent, a household tablet takes the accent of the
person it recognises, and an accent is previewed before it is saved. So
the working out is not only a build step. The same rule gives the same
colour in every toolkit.

## Bundled assets

Every client carries these. Every one must allow use in hardware that
is sold. See [licensing and hardware](licensing-and-hardware.md).

| Asset | Used for | Licence, as far as it is checked |
|---|---|---|
| Inter | All interface text, in every client | SIL Open Font License |
| JetBrains Mono | Logs and timelines | SIL Open Font License |
| Phosphor icons, outlined | Every icon | MIT |
| Our own icons, in Phosphor's style | Where the set lacks an icon | Ours; the licence to give them is not chosen |
| The logo, and its solid small form | The apps, the tray icon, the web pages | Ours; the mark is a candidate |
| Our own sounds, plain tones | Feedback, timers, notifications | Ours; the tones are replaced later |

- **No client uses the font of its platform.** Text looks the same on
  every device. Text still follows the text size set on the device.
- **The tray icon is the solid small form of the logo,** in one colour.
- **The sounds are plain tones for now,** made by us, and are replaced
  later or before the first release.
- **The licence of our own icons, logo and sounds** is a question in
  [licensing and hardware](licensing-and-hardware.md#open-questions).

## Verified and assumed

Verified on 28 November 2026:

- The Design Tokens format reached its first stable version, 2025.10,
  in October 2025. Its resolver module can hold a light and a dark value
  for one token.
- Style Dictionary, under the Apache 2.0 licence, has no output for
  Slint.
- The text and accent colours of the first values reach a contrast of at
  least 4.5 to 1, by calculation. See
  [the visual tokens](../visual/tokens.md).

Assumed:

- That the format's alias and extension rules carry what the generator
  needs, such as a colour made from the accent.

## Open questions

- Where do the token source, the generator and the bundled fonts, icons,
  sounds and logo live in the repository? Options: the existing
  `design/tokens/` folder for the source, with the generator as a crate
  under `crates/`, and the assets in a folder beside the tokens; or
  everything under one `design/` folder. Recommendation: the source and
  assets under `design/`, the generator as a crate, since it is Rust
  code.
- Where does the code live that works out a token from the accent, since
  it must run on the server or on every client at run time as well as at
  build time? Options: one Rust function in a shared crate that the
  clients call, and that the generator calls too; or the server works
  out the tokens and sends them to the devices. Recommendation: one
  shared crate, so every device agrees and works without the server.
  The native shells then reach it through the generated bindings.
- Should the build check that text on each accent, status colour and
  background has a contrast of at least 4.5 to 1? The values were
  checked by calculation once. Recommendation: yes, as one of the few
  tests in CI.
- Do Inter and JetBrains Mono, and the Phosphor set, come in a form that
  each of the four toolkits can bundle without conversion that their
  licences forbid? This is for research.
