# The component library

Every shared element, drawn on a page of its own in each of its states.
Part of [the visual design](../README.md). The rules the components
follow are in [components.md](../components.md).

Status: the owner has approved the 25 core components and the films.
The five mockups are redrawn from them, and the owner has agreed to the
redraw. Of the 37 composed components, sixteen are approved; the rest are
built four at a time.

## How it is built up

| Level | What it holds | State |
|---|---|---|
| 1. Core | The smallest parts: a button, a field, a toggle, a chip, a row | Approved |
| 2. Composed | Parts made from core components. The 37 are listed in [components.md](../components.md) | Sixteen of 37 approved; the rest are built four at a time |
| 3. Screens | The screens of each client, made from the two levels above. The [mockups](../mockups/README.md) are their layouts | Not started |

A level is started when the owner has approved the level under it.
The five mockups were drawn again from the approved core components,
to check that everything still fits.

## The core components

Open [index.html](index.html) in a browser for the whole set. A page
needs the internet once, to load the typeface.

| Component | Group | What it is | State |
|---|---|---|---|
| [Surface](core/surface.html) | Ground | What everything else sits on. | Approved |
| [Button](core/button.html) | Actions | Starts an action. | Approved |
| [Round button](core/round-button.html) | Actions | The buttons of a call | Approved |
| [Link](core/link.html) | Actions | Words that take you somewhere else. | Approved |
| [Text field](core/field.html) | Input | Where a person types a word, a name or a number. | Approved |
| [Search](core/search.html) | Input | Two forms. | Approved |
| [Code](core/code.html) | Input | Six boxes for the code that signs in a device. | Approved |
| [Select](core/select.html) | Input | A closed list of choices, for a setting with a few fixed answers, such as a model, a language or a wake word. | Approved |
| [Toggle](core/toggle.html) | Input | Turns one setting on or off. | Approved |
| [Checkbox](core/checkbox.html) | Input | The round tick of a list item | Approved |
| [Radio](core/radio.html) | Input | Chooses one of several answers. | Approved |
| [Segmented control](core/segmented.html) | Input | Chooses one of two to four short options, all in sight. | Approved |
| [Slider](core/slider.html) | Input | Sets a number between two ends | Approved |
| [Swatch](core/swatch.html) | Input | Chooses an accent. | Approved |
| [Icon](core/icon.html) | Display | A small picture that says what a control does. | Approved |
| [Chip](core/chip.html) | Display | A small round label. | Approved |
| [Badge](core/badge.html) | Display | The dot and the count | Approved |
| [Key](core/key.html) | Display | The hint of a keyboard key. | Approved |
| [Avatar](core/avatar.html) | Display | A person is a round photo, or their initial, inside a ring in their own accent. | Approved |
| [Label](core/label.html) | Display | The small pieces of text that give a screen its structure | Approved |
| [Progress](core/progress.html) | Feedback | Everything that shows waiting or how far | Approved |
| [Banner](core/banner.html) | Feedback | A message across the top of a screen or of a part | Approved |
| [Row](core/row.html) | Parts of a list, a menu and a chat | The list row, the part used most. | Approved |
| [Menu](core/menu.html) | Parts of a list, a menu and a chat | A short list of actions that opens over the screen, from a tray icon, a more button or a name. | Approved |
| [Bubble](core/bubble.html) | Parts of a list, a menu and a chat | The chat bubble. | Approved |

The points that were drawn with their options are decided and written
into [components.md](../components.md). What is still open is in
[the open questions](../../../open-questions.md).

## The composed components

Sixteen of 37 are approved, and four more are to review. The rest follow, four at a time.

| Component | Group | What it is | State |
|---|---|---|---|
| [Card](composed/card.html) | Containers | The glass card that holds one piece of content. | Approved |
| [Sheet](composed/sheet.html) | Containers | A panel that opens over the screen. | Approved |
| [Leave sheet](composed/leave-sheet.html) | Containers | The sheet that asks what to do with unsaved changes. | Approved |
| [Save bar](composed/save-bar.html) | Containers | The bar that saves or discards the changes on a settings page. | Approved |
| [Top bar](composed/top-bar.html) | Navigation | The floating glass pill at the top of a narrow screen, with the title, the back link and the count of waiting changes. | Approved |
| [Tab bar](composed/tab-bar.html) | Navigation | The floating glass bar at the foot of a narrow screen: four chosen areas and All. | Approved |
| [All-areas sheet](composed/all-areas-sheet.html) | Navigation | The sheet that the All button of the tab bar opens on a narrow screen: every area as a tile, the four on the bar marked, and an Edit button for the bar's four places. | Approved |
| [Side bar](composed/side-bar.html) | Navigation | The first column on medium and wide screens: a search field, the destinations or the areas, and the person who is signed in. | Approved |
| [List column](composed/list-column.html) | Navigation | The second column: a heading, a plain list of what the chosen destination holds, and an add button at its foot. | Approved |
| [Page head](composed/page-head.html) | Settings | The top of a settings page: the path, the title and one sentence. | Approved |
| [Settings group](composed/settings-group.html) | Settings | A section of setting lines under a heading, on a plain surface. | Approved |
| [Quiet states](composed/quiet-states.html) | States | The one pattern for waiting, nothing in it and home cannot be reached, built from the approved wait line, banner, count chip and empty sentence. | Approved |
| [Notification card](composed/notification-card.html) | Notifications | The card that appears at the top right of a screen 600 wide and up, and the stack of them: a header line and one line of text, no buttons. | Approved |
| [Notification list](composed/notification-list.html) | Notifications | The hub "Notifications", with three sections: Needs attention, Being worked on and Settled. Every item is a card. | Approved |
| [Danger section](composed/danger-section.html) | Settings | The end of a settings page, "Dangerous actions": quiet danger-coloured rows that grow in place into a section asking for the action's word to be typed. | Approved |
| [Chat bar](composed/chat-bar.html) | Talking | The message field with its send button, in a floating glass pill at the foot of a chat. | Approved |
| [Conversation](composed/conversation.html) | Talking | The chat thread: the person's and the assistant's bubbles, cards in line between them, a line while the assistant listens or thinks, a bubble that was not sent, and one sentence when nothing has been said. | To review |
| [Stage column](composed/stage-column.html) | Talking | The narrow glass column beside the figure on a wide screen: what was said, the cards in their plain form, and the chat bar at the foot. | To review |
| [Call header](composed/call-header.html) | Talking | The assistant's name, a state line under it, and the chip of the person it is talking to, at the top of a call and of the stage. | To review |
| [Call controls](composed/call-controls.html) | Talking | The round buttons at the foot of a call: Mute, Chat and End, with the captions button and the line of captions. The folded call, which shows the call above a chat, is part of this page. | To review |

## How the core components move

Six films show the components being used: what a press, a choice, a
drag and an opening look like, with the timing tokens at work named
under each. A film is a page that plays by itself, over and over. Add
`?reduced` to its address to see it with reduced motion. The rules they
follow are in [motion.md](../motion.md).

| Film | Shows | State |
|---|---|---|
| [Controls](motion/controls.html) | Button, round button, toggle, checkbox, radio, segmented control, slider, chip | Approved |
| [Fields and menus](motion/fields-and-menus.html) | Text field, message field, search, code, select and menu, swatch, link | Approved |
| [Menu opening](motion/menu-opening.html) | Four ways a menu can open, each also four times slower, chosen from | Chosen from |
| [Lists and feedback](motion/lists-and-feedback.html) | Row, a row lifting into a sheet, bubble, banner, progress, badge and avatar | Approved |
| [Tab bar line](motion/tab-bar-line.html) | Four ways the line under the open area of the tab bar moves, each also three times slower, chosen from | Chosen from |
| [Notification stack](motion/notification-stack.html) | The deck of cards, its opening into a list and four ways to close it | Chosen from |

The sheet in the film Lists and feedback is drawn for the film only. It becomes a
composed component of its own. [lib/film.js](lib/film.js) and
[lib/film.css](lib/film.css) play a film.

## What a component is made of

- **`core/<name>.css`** is the component, built from the
  [tokens](../examples/tokens.css) only. [core.css](core/core.css) links
  them all.
- **`core/<name>.html`** is its example page: its kinds, its states, its
  sizes in both densities, on glass and on a plain surface, in use, its
  measures as a table of tokens, and where it is used.
- **Composed components** live in `composed/<name>.css` and
  `composed/<name>.html`, built from the core components.
  `composed/composed.css` links them all and brings the core with it.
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
example components, from before this library. The mockups no longer
use them. They are kept as they were.

## Open questions

The questions are in [components.md](../components.md).
