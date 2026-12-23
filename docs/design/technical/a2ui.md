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
- **A screen is always written as the input of one of our tools,** for
  every provider. A wrong screen then comes back as that tool's error,
  and the words for speech stay apart from it. With a vendor's loop this
  is the only way to send it back in the same turn. See
  [harness backends](harness/backends.md).
- **The Express compiler is the community `a2ui-express` crate, used as
  it is and pinned to the exact version 0.3.0.** It takes our catalogue
  at run time, on top of the basic one, and compiles each statement as
  soon as the model has written it. We do not fork it and do not write
  our own compiler. A fork stays possible later.
- **We add what the crate lacks around it, in our own code:**
  - A type check. The crate does not check the type of a value, so
    text where a number belongs passes. The server checks every
    compiled component against its schema in the catalogue.
  - A screen is held back until it checks out. The crate hands out
    messages before it meets a mistake, so the server sends a device
    nothing of a screen that is later rejected.
- **The crate reports one mistake at a time,** and a checking mistake
  comes with the type of the component and no line number. The model
  gets only the first mistake each round.
- **The crate brings in `foldhash`, which is under the Zlib licence.**
  It comes in through `serde_json`. Zlib is permissive, goes with GPLv3
  and allows hardware that is sold. No tool checks licences, so nothing
  needs adding for it.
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

## Newer layouts from the server

How the server sends a newer layout of one of our feature screens.

- **A device reports the layouts it has** with the message
  `layouts.held`: the screen name and layout version of each, and its
  A2UI catalog version (`a2ui_catalog`). It sends it after connecting,
  after `session.welcome`. The server answers it also for a device that
  is connected but not signed in yet.
- **The server answers from that message alone** and keeps nothing about
  a device: no stored catalog and no stored list of held layouts. A
  device never tells the server that its catalog changed.
- **The server keeps the newest layout of each screen** in the table
  `screen_layouts`, one row per screen. The layouts module has its own
  migration folder. The table and column names are approved.
- **The server sends a newer layout on connecting**, in answer to
  `layouts.held`. There is no live push: a changed layout reaches a
  device the next time it connects and sends `layouts.held`.
- **The server build publishes the layouts.** Layouts ship in the server
  build. At start the server stores each built-in layout that is newer
  than the row in `screen_layouts`.
- **A layout version is a whole number per screen** (u32) that rises
  by one with each new layout.
- **Each layout names the lowest A2UI catalog version it needs**
  (`min_a2ui_catalog`). A device whose catalog is lower does not get it
  and keeps its bundled layout.
- **A layout is sent as A2UI 1.0 JSON**, not Express.
- **A device does not keep or announce a layout whose shape is not valid
  A2UI.** When a kept layout fails to draw, the screen falls back to the
  bundled layout.
- **Only for screens the device reported.** A screen the device does not
  report is not sent.
- **The built-in set is empty for now.** Tests bring their own.

The bundled layouts of the lists screens draw from the device's own list
tables. The A2UI renderer and bundled layouts package fills them: it
copies synced list changes into the device's list tables and adds a
device-copy read for lists. That code sits in the client's sync path,
outside the package's own folders. See
[lists](server/lists.md).

The "A2UI renderer and bundled layouts" package is checked in tests
against the real server: the device copy with a real server, and the
layouts drawn in React. The running desktop app is checked by "Shared
screens: lists and timers", which mounts the screens.

A Household row of the lists screen shows every household person as
avatars: a household list belongs to everyone in the household. The
device knows only each list's owner, not who shares it.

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
  run time, depends directly only on `serde_json` and `thiserror`, and builds for
  WebAssembly. It has one maintainer and was first published on 22
  November 2026. See
  <https://github.com/Niach/a2ui-express-compiler-rust>.
- The official grammar of Express is `Express.g4` in the A2UI
  repository. See
  <https://github.com/a2ui-project/a2ui>.

Measured on 2 December 2026, by building and running `a2ui-express`
0.3.0 with a trial catalogue of seven of our components:

- It builds on our pinned Rust version and for WebAssembly, and passes
  all 282 cases of the upstream conformance suite for A2UI 1.0.
- It compiles a card with a compact and an opened form, a data binding,
  a list from a template, actions and a choice value against our own
  catalogue.
- It catches an unknown component, an unknown property, a missing
  required property, a wrong choice value, a binding where none is
  allowed, and a syntax error with its line and column.
- It does not catch a wrong type: six of six tries passed.
- It stops at the first mistake.
- Compiling a whole text in one call does not find a child that does not
  exist or a component that nothing refers to. The streaming path finds
  both.
- On the streaming path an error loses its kind and help text, and its
  line number counts from the text not yet compiled.
- A screen of 20 KB that arrives in 1,021 pieces is compiled in 64 ms in
  total, and the slowest piece takes 0.77 ms. Compiling the whole text
  again at each piece takes 852 ms.
- The surface is created when the `root` line is complete.
- The repository has one maintainer, was made on 22 November 2026, and
  its code is mostly written by a bot. Between versions 0.2 and 0.3, two
  days apart, the interface changed incompatibly. The crate is 16,900
  lines.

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
| Timer card, alarm card | Timers and alarms, with stop and snooze, which act on the ring notification that references the card's timer ([timers](server/timers.md)). A ringing alarm snoozed from the card returns after 10 minutes. The card's pause, resume, +1 minute, cancel and restart buttons are drawn switched off; "Timer commands from a client" builds their messages and "Shared screens: lists and timers" switches them on |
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
  in [components](../visual/components.md#email-card). The media player can
  hold several items in a row, such as the tracks of an album. Previous and
  Next move between them. A video can have a next one, like music. The
  media source gives the player its items.
- **The media player's music comes from self-hosted media servers and
  YouTube** (decisions 1207, 1208 and 1522 to 1526). The player's front
  end is built in the package Cards an assistant composes. The backend
  package "Media sources" builds the integrations in the first release,
  and the player waits for it. The research is in
  [media sources](media-sources.md).
- **Self-hosted servers: OpenSubsonic and Jellyfin.** One OpenSubsonic
  integration serves Navidrome, Gonic, LMS, Ampache, Airsonic-Advanced and
  others. Jellyfin has its own. Both are plain HTTP; no code of those
  servers is linked, so their licences do not bind Heem. The Heem server
  adds the login to the stream and passes it on; the login never reaches
  the device. Plex is left out of the first release and looked at again
  after it.
- **YouTube is video only,** by the one route its terms allow: the
  official search API and YouTube's own embedded player inside the media
  player card. A person sees the video the whole time, at least 200 by
  200. There is no audio-only play and no play in the background, and the
  player is not covered or restyled. The opened card shows YouTube's own
  player with YouTube's controls, and Heem's own controls are not drawn
  over it. The card does not fold into a row while a YouTube item plays,
  and closing the card stops it (decision 1526). The owner of each install brings
  their own Google API key, kept in the vault. Tools that extract
  YouTube's streams are not used.
- **Spotify is not in the first release** (decision 1525). It comes after
  it, through a client the user adds in a container; see
  [media sources](media-sources.md#spotify).
- **Other platforms come after the first release,** not in it (decision
  1613).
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
- **An assistant may lay out the base components freely.** It is told
  that its layouts must be responsive and work on small and large
  devices.
- **What a person fills in on a composed card is sent to the assistant
  as it was typed.** The assistant checks it, and asks again when
  something is wrong.

## Open questions

- Which of the three container routes brings Spotify to the media
  player after the first release: Soloist, the desktop client, or
  go-librespot? The user adds the client; Heem ships only its own side.
- Can a model repair a screen well enough from one mistake per round,
  with no line number on a checking mistake? This is tried with a real
  model when the cards are built.
- Does `@a2ui/react` draw a surface whose components come from two
  catalogues, the basic one and ours?
  Suggested answer: yes. The merged renderer is given both catalogues,
  and the test of the timers layout in
  `packages/screens/layouts/layouts.test.tsx` draws one surface with
  components from both.
- What does the renderer cost in time against plain React? This is
  measured when it is built.
- Is a screen an assistant composed recorded in the request timeline of
  the admin panel now?
  Suggested answer: yes, as the last pull request of the package. The
  design states it, though the package's "Done when" does not need it.
  It gets a table of its own, `request_timeline_screens`, with the
  columns `request_timeline_id`, `screen_number`, `rounds_needed` and
  `shown_at_ms`, and no text of the screen. Only voice requests have a
  timeline.
- On the email card, what do Reply, Summarise and Ask a question do, and
  with which assistant on the Overview? No message sends a typed reply;
  only the assistant's tool `email_reply` sends one.
  Suggested answer: all three open Chat with the assistant last used
  there. Summarise is sent at once; the other two wait for the person's
  words. The reply goes through `email_reply` with its approval, so it is
  sent only after the person says so.
- Who puts the approval prompt in Chat? The model cannot: after asking
  for an approval it gets no more tools and never sees the approval's id.
  Suggested answer: the server sends the approval card itself. An
  approval is a card on the stage on a device in a conversation.
- Can a composed card be answered more than once?
  Suggested answer: no. After one answer the card stays visible with its
  controls off. To ask again, the assistant shows a new card, which fits
  decision 1664.
- Where is the feedback preview mounted? The design puts the review in
  the admin panel, and no tool gives a model a report id.
  Suggested answer: build the component and its story, and use it for an
  admin's own report notification on the desktop. The admin panel page
  takes it in its own package.
- What does Chat show as the person's line after they answer a composed
  card?
  Suggested answer: the words of the button, such as "Save". The entered
  values stay readable in the card.
- Which of A2UI's basic components may the model use on a composed card?
  Suggested answer: only `Text`, `Row`, `Column`, `List`, `Divider`,
  `Icon`, `Card`, `Button`, `TextField`, `CheckBox`, `ChoicePicker`,
  `Slider` and `DateTimeInput`, with no functions that act. The inputs
  and the button are drawn with our core components, and text is plain.
  Untrusted text could otherwise bring links and remote pictures.
- Are the timer, alarm, reminder, checklist and note cards offered to the
  model in the first build of composed cards? They take plain values, so
  a composed timer would stand still and its buttons would act on
  nothing.
  Suggested answer: not yet. They need an id property first, which is a
  small change of its own.
- Does music from the media player go on when the person leaves Chat?
  Suggested answer: yes for self-hosted sources, while the app runs.
  YouTube always stops.
- Does the media player card play by itself?
  Suggested answer: only when the model sets `play_now`, because the
  person asked to play.
- For "Open in mail" on the desktop, how is the person's mail application
  known?
  Suggested answer: Gmail addresses get the Gmail search link, all others
  a `mid:` link. When it cannot open, the card says so in one line. "Open
  the inbox elsewhere" has no portable way on Linux.
- Are these built with the composed cards or later: a card shown large
  for 10 seconds with a household setting, the advanced line "Screen
  composed. Tools: ...", and new data for a card already shown?
  Suggested answer: later, each as its own piece of work. The package's
  text names none of them.
