# A2UI

How screens are described and sent to devices. Part of
[the technical design](README.md).

Status: draft.

## What it is for

A2UI (<https://a2ui.org/>) lets an agent, or our own code, describe a
screen that a device then draws with its native components. It is a core
part of the system, for two purposes:

- **Building screens quickly.** New screens and features do not each need
  hand-written UI on every platform.
- **Screens made by AI.** An assistant can create a screen on the fly,
  such as a view that answers a request.

Not everything is a described screen. The cheapest way that does the job
is used.

## Screens and voice

A2UI is part of the assistant on every device that has a screen.

| Device | How an answer is given |
|---|---|
| Has a screen | A described screen, with speech as well if voice is on |
| No screen, voice on | Spoken |

Every described screen therefore carries a spoken form of its content, so
the same answer works on both kinds of device.

A device with no screen and no voice cannot be interacted with, so an
assistant never answers on one.

The server knows what each device can do from its recorded
[capabilities](server/protocol.md), including whether it can draw A2UI.
These are given to the AI model with a request, so the model answers in a
form the device can present.

## Three tiers

| Tier | What is sent | Example |
|---|---|---|
| 1. Command | A plain protocol message; the device uses its own native screen | "Play this URL" opens the native video player |
| 2. Catalog component | The name of a component built natively once per platform | A timer card, a list, a media player |
| 3. Generated surface | A screen an agent composes from catalog components | A one-off view that answers a request |

- A common screen, such as a video player, is a command or a catalog
  component, so that its description is not sent every time.
- A generated surface is kept by the server as a template. Next time only
  the new data is sent.
- We add our own catalog on top of A2UI's basic one. The catalog belongs
  to the system, not to [modules](modules/README.md).
- Catalog components use the same [design tokens](design-tokens.md), so a
  generated screen matches the rest. A screen an assistant composed looks
  like a built-in one and carries no mark.

## Renderers

| Platform | Renderer |
|---|---|
| Android | The official Jetpack Compose renderer |
| iOS | The official SwiftUI renderer |
| Desktop | A Rust renderer for Slint, which we expect to write or contribute to |

The Rust renderer is the likely first library we contribute to or create.
It is kept separate from the application so that others can use it. It
is on the [list of crates that could be
published](repository.md#crates-that-could-be-published).

## Requirements from the desktop brief

- Screens we define ourselves must still meet the desktop's speed and
  scale targets, including lists of hundreds of thousands of items.
- A generated screen may take longer to arrive, but must draw smoothly
  once it does.
- Actions inside a described screen must work with the keyboard shortcut
  system.

## Verified and assumed

Verified on 25 November 2026:

- A2UI's basic catalog includes `Video` and `AudioPlayer`.
- Official SwiftUI and Compose renderers exist.

Assumed, needing a build to confirm:

- Surface templates can be kept and reused with new data.

## Who words the spoken form

It depends on the content:

- **A fixed sentence comes from the system feature,** with no AI model
  involved, such as "Ian, you have a notification". The audio of a
  sentence that does not change can be kept and reused. See
  [text to speech](voice/text-to-speech.md).
- **The AI model words it** when the content is raw data that has to be
  turned into a sentence, when it needs the assistant's character, such
  as a joke, or when a conversation may follow.

## Hand-built and described screens

- **The core of a client is hand-built:** whatever must be instant and
  must work without the server. That is the launcher, the clipboard, the
  Notifications, window control and sign-in.
- **Feature screens are described with A2UI:** lists, timers and the
  like, and everything an assistant shows. A new feature then needs no
  new release of each client.
- **Settings pages are made by hand,** so that they belong together. A
  page generated from a feature's description is allowed where making
  one by hand is not worth it, so the description must be able to carry a
  settings page, built from the settings fields of the catalog.
- A generated screen lives in the conversation it was made in. Saving one
  for reuse is not in the first release.
- **A composed screen is recorded.** The server records it in the chat's
  history and in the request timeline of the admin panel. The history
  shows that a screen was composed, and which tools were used, only in an
  advanced mode, which is a setting. See
  [components](../visual/components.md).

## Untrusted content

Content from an untrusted source, such as the text of an email, is only
ever shown as plain text. It cannot add buttons or links that act, and an
assistant does not follow instructions found in it.

## Our catalog

These are the components we add on top of A2UI's basic catalog for the
first release. Each has a spoken form.

| Component | Used for |
|---|---|
| Timer card, alarm card | Timers and alarms, with stop and snooze |
| Checklist, note | [Lists](server/lists.md) |
| Notification card | A notification with its actions |
| Email card | The plain text of a new email, with its actions |
| Approval prompt | Yes or no to a stated request, such as searching the clipboard or sending a reply |
| Device picker, person picker | Choosing where or to whom something goes |
| Settings fields | A group of settings |
| Feedback preview | A report as it will be sent |
| Media player | Audio and video |

- **A card has a compact and an opened form.** The description of a
  card holds both. The compact form is a row with an icon, two lines of
  text and at most two buttons; the rest is in the opened form. On a
  touch, the card opens into a sheet over the dimmed screen, which has
  room for the whole content. A card does not draw the character; see
  the Character component below. (To confirm.)
- **A card is small by default and large for a moment when asked for.**
  When a person asks for something, its card shows large for 10 seconds
  by default, and then returns to its small form. The time is set for the
  household, and a device can differ. The client tells the character that
  a card is on screen.
- **A column of cards shows as many as fit and then scrolls.**
- **A notification is the same card as any other,** placed by the width
  of the screen. See
  [notifications and routing](server/notifications-and-routing.md).
- **The catalog has no Character component.** There is never more than
  one character on a screen, and it is not drawn inside an A2UI screen.
  The client shows the character around the screen the assistant
  composed, as in [the figure framework](figure/README.md). While the
  character is on the screen, no card, row or notification draws it a
  second time; the character on the screen reacts instead, also to a
  notification. Only when it is not visible, for example when a chat
  covers it, the client shows a small view framed on its face, animated
  and talking. See [character](voice/character.md).
- **The catalog is modular.** A larger component, such as the media
  player, is one thing everywhere, so it looks and behaves the same on
  every device.
- **Smaller parts exist too,** such as buttons and choice boxes, to
  compose a screen from where no larger component fits. They come from
  A2UI's basic catalog where it has them, and are added by us where it
  does not. They are added as the need shows.
- **The catalog also holds base components,** so that an assistant can ask
  a person for anything inside a card: a text field, a select, a toggle, a
  slider, a segmented control, radio choices, a button and a label. They
  are the core components of the component library, with the same look and
  tokens. An assistant composes them into a card or a sheet when no
  ready-made card fits. They are the smaller parts above, and they fall
  under the same limit as any composed screen: an assistant composes only
  from the catalog, and content from an untrusted source stays plain text
  inside them. See [components](../visual/components.md).

## Open questions

- Whether any Rust implementation of A2UI exists, and whether the A2UI
  project would accept or list one.
- Whether A2UI suits screens our own code defines locally, and what it
  costs in latency.
- How each AI provider produces A2UI screens, including through a
  command-line tool.
- Email, note, feedback preview and media player cards of
  A2UI have no design. They need previews approved before anyone builds
  them. What do they look like?
- Which base components does the catalog hold at the first release, and
  may an assistant lay them out freely or only in set arrangements?
- How is what a person enters in a composed card checked and sent back to
  the assistant?
