# Tokens

The full set of design tokens. Part of [the visual design](README.md).

Status: the first values are agreed as a start, and are tuned when real
screens are built.

## Design

- **The tokens are the single source** of every colour, size, shape and
  timing. The theme is generated from them as CSS, for every client.
- **The source is kept in the Design Tokens format** of the W3C
  community group. A small build step of our own generates the CSS
  from it.
- **The Rust core gives the accent and tells the UI when it changes.**
- **A token made from the accent is worked out in the UI with CSS,
  wherever the accent changes,** so that a part of a screen in another accent, such as the
  ring around a person's photo, gets the right soft colour.
- **A component uses tokens only.** It never holds a colour or a size of
  its own.
- **A size is shared between components where it can be.** A component
  that needs a size of its own has it as a token named after the
  component.
- **Every colour token has a light and a dark value.**
- **The web form exists already,** as
  [examples/tokens.css](examples/tokens.css). It is used by the example
  pages and the mockups. The source in `packages/tokens/src` holds the
  values; this document and that file are kept in step with it by hand.
  Where this document words a value differently from what is drawn,
  such as a line of "black at 10%" that is drawn as the text colour at
  10%, the source follows what is drawn.

## Neutral colours

| Token | Light | Dark | Used for |
|---|---|---|---|
| `bg` | `#F4F5F7` with 3% of the accent | `#0B0D10` with 3% of the accent | Behind everything, under the backdrop |
| `surface-tint` | 5% of the accent running to 5% of its second colour | The same | Laid over every plain panel |
| `surface` | White at 62% | `#17191E` at 55% | Plain content: lists, logs, text. It lets a little of the backdrop through and has no blur |
| `surface-2` | `#F4F5F7` | `#1E2127` | A plain area inside plain content |
| `text` | `#14161A` | `#F2F4F7` | Primary text |
| `text-2` | `text` at 80% | `text` at 82% | Secondary text |
| `text-3` | `text` at 42% | `text` at 40% | Disabled text and placeholders |
| `line` | Black at 10% | White at 10% | Dividers and borders |

## Glass

| Token | Light | Dark | Used for |
|---|---|---|---|
| `glass` | White at 32% | `#22252D` at 28% | Bars and cards |
| `glass-thick` | White at 50% | `#1E2128` at 46% | The launcher, sheets and menus |
| `glass-flat` | White at 80% | `#1E2128` at 80% | Glass on a device that cannot blur |
| `glass-solid` | `#FFFFFF` | `#23262E` | Glass with reduced transparency |
| `glass-edge` | White at 85% | White at 14% | The thin light edge |
| `glass-blur` | 16 | 16 | The blur of what is behind |
| `glass-saturate` | 200% | 200% | How much colour comes through |
| `backdrop-1`, `backdrop-2` | 64%, 42% | 32%, 21% | How strongly our backdrop takes the accent |
| `control` | Black at 6% | White at 9% | A control resting on glass |
| `shadow-1`, `-2`, `-3` | Soft, dark blue-grey | Soft, black | A control, a card, a sheet |

## Accents

Each has a main colour, a second colour for the backdrop, and the colour
of text on it. The contrast of text on the main colour is at least 4.5 to
1 in both forms.

| Accent | Light | Dark | Second, light | Second, dark |
|---|---|---|---|---|
| Tide | `#0772B6` | `#4DB4FF` | `#19B8B0` | `#27CFC3` |
| Ember | `#C2421D` | `#FF8A5C` | `#F5A13A` | `#FFB347` |
| Blossom | `#C43370` | `#FF86B0` | `#F4A77A` | `#F7B48E` |
| Cherry | `#CD313A` | `#FF6B72` | `#F07A9A` | `#FF93B0` |
| Aurora | `#5B43E0` | `#A594FF` | `#22C1E6` | `#3FD0F2` |
| Moss | `#39733F` | `#86CF94` | `#A9C46C` | `#B9D67D` |
| Graphite | `#1B1D21` | `#F2F4F7` | `#8A9099` | `#6B717B` |

Text on a built-in accent is white in light and `#0E1014` in dark.

Text and icons on an own accent, a pair or one made on the wheel, are
white or `#0E1014`: for light and for dark each, whichever has the higher
contrast on the main colour (decision 2105).

Words and icons drawn in the accent take `accent-text`, the readable form
of the main colour (decisions 2110 and 2111). See
[colour](colour.md#the-accent). For an own accent it is worked out; for a
built-in accent it is a value of its own:

| Accent | Words, light | Words, dark |
|---|---|---|
| Tide | `#0063A0` | `#4DB4FF` |
| Ember | `#B13104` | `#FF8A5C` |
| Blossom | `#B21F62` | `#FF86B0` |
| Cherry | `#BB1B2B` | `#FF7277` |
| Aurora | `#5B43E0` | `#A594FF` |
| Moss | `#336D39` | `#86CF94` |
| Graphite | `#1B1D21` | `#F2F4F7` |

## Status

| Token | Light | Dark |
|---|---|---|
| `success` | `#167C42` | `#4CD787` |
| `warning` | `#9A5B00` | `#FFB84D` |
| `danger` | `#C7352B` | `#FF6B5E` |

## Type

The typeface is Inter. The scale is in [typography](typography.md).

## Space

Spacing goes in steps of 4: 4, 8, 12, 16, 20, 24, 32, 40, 48 and 64.
There is also a step 0. Another size is written out in the class, such as
`pb-[96px]`: a step the scale lacks makes no style rule.

## Shape

| Token | Roomy | Compact | Used for |
|---|---|---|---|
| `r-xs` | 6 | 6 | Tags and keys |
| `r-sm` | 10 | 8 | Controls |
| `r-md` | 14 | 10 | Large controls and fields |
| `r-lg` | 20 | 14 | Cards and panels |
| `r-xl` | 28 | 20 | The launcher, sheets and windows |
| `r-full` | Half the height | Half the height | Toggles and avatars |

A corner inside another follows its curve: the inner corner is the outer
one less the space between them.

## Density

| Token | Roomy | Compact |
|---|---|---|
| Height of a control | 44 | 32 |
| Height of a small control | 32 | 24 |
| Height of a large control | 52 | 40 |
| Height of a row | 52 | 36 |
| Padding | 16 | 12 |
| Icon | 22 | 16 |
| Small icon, beside a word in a control | 18 | 14 |

Roomy is for touch and for the tablet. Compact is for the desktop client
and the admin panel.

## Motion

The timings are in [motion](motion.md).

## Verified and assumed

Verified on 2 December 2026, by the check in the build:

- Text on each accent, each accent as text on `bg`, each status colour,
  `text` and `text-2` on `bg` and on a plain panel all have a contrast
  of at least 4.5 to 1, in light and in dark, under each of the seven
  accents. `bg` is measured with its 3% of the accent and the panel with
  its tint. Four light values were darkened a little for this: Blossom,
  Cherry, Tide and `success`. The logo keeps the Tide it was drawn in,
  `#0B74B8`, until it is drawn properly.

Verified on 28 November 2026:

- Text on glass was measured too. The outcome is in [glass](glass.md).
- The Design Tokens format of the W3C community group reached its first
  stable version, 2025.10, in October 2025, and its resolver module can
  hold a light and a dark value for one token. Style Dictionary, under
  the Apache 2.0 licence.

Assumed, needing a check on real screens:

- Text on glass over a photo wallpaper stays readable.

## Open questions

None at the moment.

