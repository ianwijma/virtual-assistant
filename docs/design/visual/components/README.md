# The component library

Every shared element, drawn on a page of its own in each of its states.
Part of [the visual design](../README.md). The rules the components
follow are in [components.md](../components.md).

Status: the owner has approved the 25 core components and the films, and
all 38 composed components (the folded call counts as its own, drawn on
the Call controls page) and the four cards of the A2UI catalog that had no
design (email, note, feedback preview and media player), which the owner
chose from previews. The five mockups are drawn from both levels, and
the owner has agreed to the redraw. Level 3, the screens, has begun with
the lists and timers areas, the Overview and the Timeline, and the
assistant, call, stage and chat screens. The Overview and the Timeline
are approved, at phone, medium and wide width and on the household
tablet. The assistant, call, stage and chat screens are approved. The
other screens are designed in their own threads. The
base components inside a card are designed in a thread of their own. The
films of the composed components beyond the two made are still to come.

## How it is built up

| Level | What it holds | State |
|---|---|---|
| 1. Core | The smallest parts: a button, a field, a toggle, a chip, a row | Approved |
| 2. Composed | Parts made from core components. The 37 and the four cards of the A2UI catalog are listed in [components.md](../components.md). The base components inside a card, and the films of the composed components beyond the two made, are still to come | Approved |
| 3. Screens | The screens of each client, made from the two levels above. The [mockups](../mockups/README.md) are their layouts, drawn from the two levels above and agreed. The lists, timers, Overview, Timeline, assistant, call, stage and chat screens are approved, see [the screens](#the-screens). The other screens are designed in their own threads | Started |

A level is started when the owner has approved the level under it.
The five mockups were drawn again from the approved core components and
again from the approved composed components, to check that everything
still fits. The owner agreed to both redraws.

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

All 37 are drawn (the folded call counts as its own component, drawn on the Call controls page) and approved. The four cards of the A2UI catalog follow them at the end of the table.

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
| [Approval view](composed/approval-view.html) | Notifications | What an approval shows for a tool without a read-back of its own: the tool's description as the heading, one row per value with its name as a small label, long text cut after four lines with Show more, the tool's technical name, then Approve and Deny. | Approved |
| [Notification list](composed/notification-list.html) | Notifications | The hub "Notifications", with three sections: Needs attention, Being worked on and Settled. Every item is a card. | Approved |
| [Danger section](composed/danger-section.html) | Settings | The end of a settings page, "Dangerous actions": quiet danger-coloured rows that grow in place into a section asking for the action's word to be typed. | Approved |
| [Chat bar](composed/chat-bar.html) | Talking | The message field with its send button, in a floating glass pill at the foot of a chat. | Approved |
| [Conversation](composed/conversation.html) | Talking | The chat thread: the person's and the assistant's bubbles, cards in line between them, a line while the assistant listens or thinks, a bubble that was not sent, and one sentence when nothing has been said. | Approved |
| [Stage column](composed/stage-column.html) | Talking | The narrow glass column beside the figure on a wide screen: what was said, the cards in their plain form, and the chat bar at the foot. | Approved |
| [Call header](composed/call-header.html) | Talking | The assistant's name, a state line under it, and the chip of the person it is talking to, at the top of a call and of the stage. | Approved |
| [Call controls](composed/call-controls.html) | Talking | The round buttons at the foot of a call: Mute, Chat and End, with the captions button and the line of captions. The folded call, which shows the call above a chat, is part of this page. | Approved |
| [Idle shelf](composed/idle-shelf.html) | Tablet idle | The slim glass shelf along the foot of the household tablet's idle screen: up to three glance bars, each a card in its closed form, and the dots that switch between the assistants' figures. It follows the light of the room and fades with it. | Approved |
| [Set-up pane](composed/setup-pane.html) | Set-up | One step of the first-run set-up, the same on the admin panel, a new device, the phone app and the voice page: the dots of the steps, a back link, a round symbol, a title, a sentence, then fields, choices or the six code boxes, and Continue as the one primary button. | Approved |
| [Accent picker](composed/accent-picker.html) | Accent | Chooses the accent of the household, of a device or of a person: seven swatches with names, pairs that go together, a link to make your own, a line on readability and a small preview. | Approved |
| [Colour wheel](composed/colour-wheel.html) | Accent | Makes your own accent: one ring of hues with two handles, for the main and the second colour, and the two colours as wells with their names. It works by touch, mouse and the arrow keys; there is no field to type a value in. | Approved |
| [Device preview](composed/device-preview.html) | Accent | Small drawings of the phone, the tablet, the desktop launcher and the admin panel in the chosen accent, in light and dark, so that a person sees the accent at work before saving. | Approved |
| [Request timeline](composed/request-timeline.html) | Admin | The admin panel's log of requests: each request is a row with a small strip of its steps, and the page of one request shows each step as a bar on a shared time axis. Only admins open it. | Approved |
| [Audit log](composed/audit-log.html) | Admin | The admin panel's list of every change of a setting: who changed what, from which value to which, and when, with Undo at the end or a short reason where it cannot be undone, and filter chips above. | Approved |
| [Image gallery](composed/image-gallery.html) | Admin | The pictures of a wallpaper gallery: a grid of 4:3 pictures with an add tile, the small strip of them on a device's page, and a gallery as an item of a list. | Approved |
| [Character card](composed/character-card.html) | Admin | A glass card that presents an assistant's character: the whole figure, its name, the phrase that wakes it and a chip for its role. It sits beside the settings on an assistant's page and is the "Character" of the A2UI catalog. | Approved |
| [Launcher head](composed/launcher-head.html) | Desktop launcher | The top of the desktop launcher: the search line, and under it the row of area chips (the person's four and All). It has no ground of its own, since the window is clear thick glass. It is used with the keyboard, in the compact density. It also has the wait line under it, and the banner for home out of reach. | Approved |
| [Launcher results](composed/launcher-results.html) | Desktop launcher | The list under the head of the desktop launcher. Before anything is typed it shows what is running now, then every action. While typing it shows the results in small groups, with the typed words marked. Each row has an icon, a title, a quiet second part on the same line, and at its end the key of its main action. Compact, used with the keyboard. | Approved |
| [Launcher foot](composed/launcher-foot.html) | Desktop launcher | The bottom bar of the desktop launcher. At its start the signed-in person, a small avatar and the name, which opens the account switch. At its end the key hints of the view that is open, such as Enter, Ctrl K and Esc. Compact, used with the keyboard. | Approved |
| [Action panel](composed/action-panel.html) | Desktop launcher | The more actions of the highlighted thing, as one menu. With a keyboard it opens with Ctrl and K and every action ends in its key. By touch or right click it is the same actions as the menu of a held row, with no keys. The tray icon's menu is this same menu. It also serves the phone, as the menu of a held row. | Approved |
| [Clipboard item](composed/clipboard-item.html) | Desktop launcher | One thing that was copied, in three places: a row in the list, a preview beside the list in the desktop launcher, and a sheet on touch devices. The row shows what it is and where and when it came from. A touch or Enter copies it and the row says Copied for a moment. The preview and the sheet show the whole content. It also serves the phone, as the row and the sheet. | Approved |
| [Person picker](composed/person-picker.html) | People | People shown as avatars in their own accent rings, to choose one. A row of large avatars is the desktop's account switch, which asks for a passcode, and the choice in the cards of an assistant: Who is this for? and Send to which device?. A menu with small avatars is the person at the foot of the side bar. Drawn here as one component in two forms; it is one component (decision 692). | Approved |
| [Timeline](composed/timeline.html) | Phone | The Timeline area: the day's stream of what happened and what is coming, on a vertical rail with the times at its side and a Now mark. Every item is a card in its row form. What is coming is at full strength, what happened is dimmed like the settled things of the notification list. A touch lifts an item into its sheet. On the phone it is one of the four areas of the tab bar; at a wider width it is a page beside the side bar. | Approved |
| [Email card](composed/email-card.html) | A2UI cards | A new email as a row and as a sheet: the sender, the subject, the plain text cut after four lines, a chip for attachments, and the actions. Copy code comes first where a sign-in code was found. | Approved |
| [Note card](composed/note-card.html) | A2UI cards | A note as a row and as a sheet: the title, the lines on one plain block, who changed it and when, with Edit and Send to a device. Edit turns the sheet into fields, with Note and Checklist as its kind. | Approved |
| [Feedback preview](composed/feedback-preview.html) | A2UI cards | A bug report or a suggestion as the issue will be, for the admin who reviews it: the person's words, what is attached automatically, the recent logs, and Create issue. Attached facts and logs can be removed first. | Approved |
| [Media player](composed/media-player.html) | A2UI cards | Audio and video as a row and as a sheet: the picture, a time slider, Previous, play or pause and Next, and a volume slider. A touch on the left or right half of the picture skips 10 seconds. | Approved |

## The screens

Level 3. A page holds the screens of one area, each in a frame, with a
note for whoever builds it.

| Page | What it holds | Previews | State |
|---|---|---|---|
| [Lists](screens/lists.html) | The lists area: fourteen screens, on the phone, at tablet width and in the desktop launcher. See [lists and timers screens](../lists-and-timers.md) | On the page | Approved |
| [Timers](screens/timers.html) | The timers area: eleven screens, on the phone, at tablet width and in the desktop launcher. See [lists and timers screens](../lists-and-timers.md) | On the page | Approved |
| [Voice enrolment](screens/voice-enrolment.html) | Recording your voice, adding a wake word, recording again and deleting: eighteen screens, on the phone and in the desktop app. See [voice enrolment](../voice-enrolment.md) | [previews/voice-enrolment-1-light.png](screens/previews/voice-enrolment-1-light.png) to 18 | Approved |
| [Overview](screens/overview.html) | The area of what needs the person, what is running and what is settled, with the "Talk to Juno" card on top, at phone, medium and wide width and on the household tablet. | [phone](screens/previews/overview-phone.png), [medium](screens/previews/overview-medium.png), [wide](screens/previews/overview-wide.png), [household tablet](screens/previews/overview-tablet.png) | Approved |
| [Timeline](screens/timeline.html) | The day's stream of what happened and what is coming, at phone, medium and wide width and on the household tablet. | [phone](screens/previews/timeline-phone.png), [medium](screens/previews/timeline-medium.png), [wide](screens/previews/timeline-wide.png), [household tablet](screens/previews/timeline-tablet.png) | Approved |
| [Assistant](screens/assistant.html) | The assistant screen at every width. See [the talking screens](../talking-screens.md) | [1](screens/previews/assistant-1.png), [2](screens/previews/assistant-2.png), [3](screens/previews/assistant-3.png), [4](screens/previews/assistant-4.png) | Approved |
| [Call](screens/call.html) | The call on a phone, and the folded call. See [the talking screens](../talking-screens.md) | [1](screens/previews/call-1.png), [2](screens/previews/call-2.png), [3](screens/previews/call-3.png) | Approved |
| [Stage](screens/stage.html) | The stage from 600 wide. See [the talking screens](../talking-screens.md) | [1](screens/previews/stage-1.png), [2](screens/previews/stage-2.png), [3](screens/previews/stage-3.png), [4](screens/previews/stage-4.png), [5](screens/previews/stage-5.png) | Approved |
| [Chat](screens/chat.html) | The chat at every width, with the list of conversations. See [the talking screens](../talking-screens.md) | [1](screens/previews/chat-1.png), [2](screens/previews/chat-2.png), [3](screens/previews/chat-3.png), [4](screens/previews/chat-4.png) | Approved |

| [Listening](screens/listening.html) | The listening page of the desktop settings (Voice group): first start, a key set with always listening on, choosing a key in the app, choosing on Wayland, and the two notices. See [the desktop's design](../desktop.md) | [1](screens/previews/listening-1-light.png), [2](screens/previews/listening-2-light.png), [3](screens/previews/listening-3-light.png), [4](screens/previews/listening-4-light.png), [5](screens/previews/listening-5-light.png), [6](screens/previews/listening-6-light.png), each also as `-dark` | Approved |

`screens/screen.css` is the shared frame of the talking screens pages,
and `screens/figure/` holds the stills of the butterfly used on them.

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
| [Voice enrolment, recording](motion/voice-enrolment.html) | The recording step on the phone, from sentence 5 of 5 to "Juno knows your voice now", with the real butterfly clips. It is played frame by frame, so `?capture` does not play it | Approved |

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
- **Screens** live in `screens/<name>.html`, drawn from the two levels
  above. `screens/screens.css` and `screens/screens.js` hold what the
  screen pages share: the device frames and the example content.
- **A state has a class** as well as its real form, so that a page can
  show it as a still: `is-hover`, `is-pressed`, `is-focus`,
  `is-disabled`, `is-on`, `is-selected`, `is-changed`, `is-error` and
  `is-waiting`. See [base.css](core/base.css).
- **The pages are examples, not the implementation.** Every client is
  drawn from one shared component library, written in React and
  TypeScript from the same tokens, and the page is what each component is
  checked against. See [clients](../../technical/clients/README.md).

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
