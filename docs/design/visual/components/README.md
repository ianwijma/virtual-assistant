# The component library

Every shared element, drawn on a page of its own in each of its states.
Part of [the visual design](../README.md). The rules the components
follow are in [components.md](../components.md).

Status: the core components are drawn and wait for the owner's review.
None is approved yet. The pull request that adds this library is merged
once the core components are approved, the mockups are redrawn from them
and the questions on the core components are answered.

## How it is built up

| Level | What it holds | State |
|---|---|---|
| 1. Core | The smallest parts: a button, a field, a toggle, a chip, a row | Drawn, to review |
| 2. Composed | Parts made from core components: a card, a sheet, the tab bar, the side bar, the bar that saves settings, the chat bar, the launcher's results, a table for logs, an image gallery, the accent picker | Not started |
| 3. Screens | The screens of each client, made from the two levels above. The [mockups](../mockups/README.md) are their layouts | Not started |

A level is started when the owner has approved the level under it.
Once the core components are approved, the five mockups are drawn again
from them, to check that everything still fits.

## The core components

Open [index.html](index.html) in a browser for the whole set. A page
needs the internet once, to load the typeface.

| Component | Group | What it is | State |
|---|---|---|---|
| [Surface](core/surface.html) | Ground | What everything else sits on. | To review |
| [Button](core/button.html) | Actions | Starts an action. | To review |
| [Round button](core/round-button.html) | Actions | The buttons of a call | To review |
| [Link](core/link.html) | Actions | Words that take you somewhere else. | To review |
| [Text field](core/field.html) | Input | Where a person types a word, a name or a number. | To review |
| [Search](core/search.html) | Input | Two forms. | To review |
| [Code](core/code.html) | Input | Six boxes for the code that signs in a device. | To review |
| [Select](core/select.html) | Input | A closed list of choices, for a setting with a few fixed answers, such as a model, a language or a wake word. | To review |
| [Toggle](core/toggle.html) | Input | Turns one setting on or off. | To review |
| [Checkbox](core/checkbox.html) | Input | The round tick of a list item | To review |
| [Radio](core/radio.html) | Input | Chooses one of several answers. | To review |
| [Segmented control](core/segmented.html) | Input | Chooses one of two to four short options, all in sight. | To review |
| [Slider](core/slider.html) | Input | Sets a number between two ends | To review |
| [Swatch](core/swatch.html) | Input | Chooses an accent. | To review |
| [Icon](core/icon.html) | Display | A small picture that says what a control does. | To review |
| [Chip](core/chip.html) | Display | A small round label. | To review |
| [Badge](core/badge.html) | Display | The dot and the count | To review |
| [Key](core/key.html) | Display | The hint of a keyboard key. | To review |
| [Avatar](core/avatar.html) | Display | A person is a round photo, or their initial, inside a ring in their own accent. | To review |
| [Label](core/label.html) | Display | The small pieces of text that give a screen its structure | To review |
| [Progress](core/progress.html) | Feedback | Everything that shows waiting or how far | To review |
| [Banner](core/banner.html) | Feedback | A message across the top of a screen or of a part | To review |
| [Row](core/row.html) | Parts of a list, a menu and a chat | The list row, the part used most. | To review |
| [Menu](core/menu.html) | Parts of a list, a menu and a chat | A short list of actions that opens over the screen, from a tray icon, a more button or a name. | To review |
| [Bubble](core/bubble.html) | Parts of a list, a menu and a chat | The chat bubble. | To review |

The points that were drawn with their options are decided and written
into [components.md](../components.md). What is still open is in
[the open questions](../../../open-questions.md).

## How the core components move

Three films show the components being used: what a press, a choice, a
drag and an opening look like, with the timing tokens at work named
under each. A film is a page that plays by itself, over and over. Add
`?reduced` to its address to see it with reduced motion. The rules they
follow are in [motion.md](../motion.md).

| Film | Shows | State |
|---|---|---|
| [Controls](motion/controls.html) | Button, round button, toggle, checkbox, radio, segmented control, slider, chip | To review |
| [Fields and menus](motion/fields-and-menus.html) | Text field, message field, search, code, select and menu, swatch, link | To review |
| [Menu opening](motion/menu-opening.html) | Four ways a menu can open, each also four times slower, chosen from | Chosen from |
| [Lists and feedback](motion/lists-and-feedback.html) | Row, a row lifting into a sheet, bubble, banner, progress, badge and avatar | To review |

The sheet in the third film is drawn for the film only. It becomes a
composed component of its own. [lib/film.js](lib/film.js) and
[lib/film.css](lib/film.css) play a film.

## What a component is made of

- **`core/<name>.css`** is the component, built from the
  [tokens](../examples/tokens.css) only. [core.css](core/core.css) links
  them all.
- **`core/<name>.html`** is its example page: its kinds, its states, its
  sizes in both densities, on glass and on a plain surface, in use, its
  measures as a table of tokens, and where it is used.
- **A state has a class** as well as its real form, so that a page can
  show it as a still: `is-hover`, `is-pressed`, `is-focus`,
  `is-disabled`, `is-on`, `is-selected`, `is-changed`, `is-error` and
  `is-waiting`. See [base.css](core/base.css).
- **The pages are examples, not the implementation.** Each client builds
  the component in its own toolkit from the same tokens, and the page is
  what it is checked against.

## The frame of a page

[lib/page.css](lib/page.css) and [lib/page.js](lib/page.js) draw each
example in light and in dark, and give a page its switches for the accent
and the density. [lib/icons.js](lib/icons.js) holds the Phosphor icons
the pages use. They were collected from the mockups, and twenty of them
are held under two names; one name each is chosen when the icons get
their own source.

## How a page is approved

The owner reviews a page and says what to change. When a page is
approved, its state in the table above and on the page becomes
"Approved".

## What stays as it is for now

[examples/components.css](../examples/components.css) and
[examples/components.html](../examples/components.html) are the first
example components. The mockups are drawn with them, so they stay until
the mockups are drawn again from this library.

## Open questions

The questions are in [components.md](../components.md).
