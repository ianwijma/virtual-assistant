# A2UI

How screens are described and sent to devices. Part of
[the technical design](README.md).

Status: draft.

## What it is for

A2UI (<https://a2ui.org/>) lets an agent, or our own code, describe a
screen that a device then draws with the components of the shared library. It is a core
part of the system, for two purposes:

- **Building screens quickly.** New screens and features do not each need
  hand-written UI.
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
| 1. Command | A plain protocol message; the device uses its own screen | "Play this URL" opens the video player |
| 2. Catalog component | The name of a component built once in the component library | A timer card, a list, a media player |
| 3. Generated surface | A screen an agent composes from catalog components | A one-off view that answers a request |

- A common screen, such as a video player, is a command or a catalog
  component, so that its description is not sent every time.
- A generated surface is kept by the server as a template, inside the
  conversation it was made in, so that later updates send only the data.
- We add our own catalog on top of A2UI's basic one. The catalog belongs
  to the system, not to [modules](modules/README.md).
- Catalog components use the same [design tokens](design-tokens.md), so a
  generated screen matches the rest. A screen an assistant composed looks
  like a built-in one and carries no mark.

## Renderers

The UI of every client is TypeScript, written in React, so every client
draws described screens with the official renderer for React,
`@a2ui/react` (Apache-2.0). It is pinned to an exact version, because
recent versions each changed something incompatibly. We map it onto our
own components through a catalog. We build against A2UI version 1.0. See
[clients](clients/README.md).

## How screens are produced

- **The model writes a screen in A2UI's compact text format, "Express".**
  The server compiles it into A2UI JSON, checks it against our catalog,
  and sends it back to the model to fix when it is wrong. This is one path
  for every provider, command-line tools included. See
  [AI providers](server/ai-providers.md).
- **The Express compiler is built on the community `a2ui-express` crate
  if it covers all we need.** That is tried first. If it falls short, we
  fork it or write our own compiler and checking.
- **Our own feature screens, such as lists and timers, are A2UI screens**
  sent by the server and built from our catalog components. The app's
  frame, navigation, shortcuts and core screens (the launcher, the
  clipboard, Notifications, window control and sign-in) are plain React.
  A changed layout then needs only a server update.
- **Feature screens work while the server cannot be reached, in the
  clients that store data:** the desktop client and the phone and tablet
  app. Their layouts ship inside the client build, and the client keeps
  any newer layout the server sends. The data comes from the device's own
  copy, so a running timer keeps running and a list can be read and
  changed. At the next sync, independent changes are all kept. When two
  changes touch the same item, the first one accepted by the server
  stands. The admin panel stores nothing in the browser, so its screens
  need the server. See [data and sync](server/data-and-sync.md) and
  [lists](server/lists.md).
- **A very long list is its own catalog component** that takes a data
  source and loads rows as needed, because A2UI's basic list draws every
  child.

## Requirements from the desktop brief

- Screens we define ourselves must still meet the desktop's speed and
  scale targets, including very long lists, such as 100,000 items. The
  number is an example and not a target.
- A generated screen may take longer to arrive, but must draw smoothly
  once it does.
- Actions inside a described screen must work with the keyboard shortcut
  system.

## Verified and assumed

Verified on 25 November 2026:

- A2UI's basic catalog includes `Video` and `AudioPlayer`.
- Official A2UI web renderers exist for React, Lit and Angular.

Verified on 30 November 2026:

- `@a2ui/react` is under the Apache-2.0 licence, is at version 0.16.1,
  and draws A2UI version 1.0.
- A2UI's basic list draws every child.
- Express used about 63% fewer output tokens than A2UI JSON in Google's
  own test. That is Google's figure.

Verified on 29 November 2026, in
[GPUI, and A2UI on it](../../reference/gpui.md):

- Version 1.0 of A2UI is the stable specification.

Verified from documentation and source code on 30 November 2026:

- The `a2ui-express` crate is a Rust port of the A2UI project's own
  Express compiler, under the Apache-2.0 licence. It passes the upstream
  conformance suite for A2UI 1.0, checks against a catalogue given at
  run time, depends only on `serde_json` and `thiserror`, and builds for
  WebAssembly. It has one maintainer and was first published on 22
  November 2026. See
  <https://github.com/Niach/a2ui-express-compiler-rust>.
- The official grammar of Express is `Express.g4` in the A2UI
  repository. See
  <https://github.com/a2ui-project/a2ui>.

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

- **The core of a client is hand-built:** the launcher, the clipboard,
  the Notifications, window control and sign-in. The desktop client and
  the phone and tablet app also draw the shipped feature screens while the
  server cannot be reached.
- **Feature screens are described with A2UI:** lists, timers and the
  like, and everything an assistant shows. A new feature then needs no
  new release of each client.
- **Settings pages are made by hand,** so that they belong together. A
  page generated from a feature's description is allowed where making
  one by hand is not worth it, so the description must be able to carry a
  settings page, built from the settings fields of the catalog.
- A generated screen lives in the conversation it was made in, where the
  server keeps it as a template. Saving one for reuse outside that
  conversation is not in the first release.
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
  the Character component below.
- **A card is small by default and large for a moment when asked for.**
  When a person asks for something, its card shows large for 10 seconds
  by default, and then returns to its small form. The time is set for the
  household, and a device can differ. The client tells the character that
  a card is on screen.
- **A column of cards shows as many as fit and then scrolls.**
- **The email card, the note card, the feedback preview and the media
  player are designed:** a row and an opened sheet each, drawn and approved
  in [components](../visual/components.md#email-card). The media player has
  Previous and Next, so it can hold several items in a row, such as the
  tracks of an album.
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

- Reading: lists and timers work in full while the server cannot be
  reached, in the clients that store data: the desktop client and the
  phone and tablet app. A running timer keeps running on the device, a
  list the device knows is kept on the device, and at the next sync
  independent changes are all kept, while for two changes to the same
  item the first one accepted stands. For that, the layouts of our own
  feature screens ship inside those client builds, and the client keeps
  any newer layout the server sends. The admin panel stores nothing in
  the browser.
- Does the community `a2ui-express` crate (version 0.3.0, Apache-2.0,
  published 26 November 2026) cover all we need: our own catalogue, the
  checking, and compiling while the model still writes? This is tried
  when the server is built.
- What does the renderer cost in time against plain React? This is
  measured when it is built.
- Reading: the media player can hold several items in a row, such as the
  tracks of an album, since it has Previous and Next. Who gives it the
  items, and whether a video ever has a next one, is not recorded.
- Which base components does the catalog hold at the first release, and
  may an assistant lay them out freely or only in set arrangements?
- How is what a person enters in a composed card checked and sent back to
  the assistant?
