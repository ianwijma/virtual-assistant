# Protocol

How devices and the server talk. Part of [the server design](README.md).

Status: draft. The message set is not designed yet.

## Design

- Every device holds one WebSocket connection to the server.
- Message types live in the `protocol` crate, which every Rust binary
  imports. Swift and Kotlin shells get them through generated bindings.
- A device acts as a node of the server:
  - it **sends events up**, such as a copied item or a desktop
    notification;
  - it **offers abilities down**, such as showing a screen, controlling
    windows or playing media.
- A plain command is preferred over a described screen when the device has
  a native way to do the job. "Play this URL" is a command. See
  [A2UI](../a2ui.md).

## Device capabilities

The server keeps a record of what each device can do.

- A device states its capabilities when it is registered, and again
  whenever it is updated or they change.
- Examples: it has a screen, it can draw A2UI and which catalog it
  supports, it shows the assistant's character, it has a microphone, it has a
  speaker, it can play media, it
  can control windows.
- The capabilities of the device in use are sent to the AI model with a
  request, so the reply fits the device. For example, the model composes
  an [A2UI](../a2ui.md) screen only when the device can draw one, and
  otherwise answers in words to be spoken.
- The server uses the same record to decide what it may send to a device,
  such as a command or a notification with actions.
- A device needs a screen or voice to be used with an assistant. One with
  neither cannot be interacted with.

## Pairing

See [pairing](pairing.md).

## The messages

One WebSocket connection per device carries everything. Control
messages are JSON text, which is easy to read while the system is young.
Audio travels on the same connection as binary frames.

| Group | From device to server | From server to device |
|---|---|---|
| Session | Hello, with protocol version, device and capabilities | Welcome, or "update needed" |
| Sync | Events from the outbox; how far it has read | New events; confirmation of received events |
| Notifications | A local notification; an action on a notification: open, acknowledge, reply, snooze with a time, delete, a move to another section, seen | A notification to show or speak; a change of its section, snooze or seen state |
| Commands | The result of a command | A command to carry out, such as "play this" or "open this" |
| Voice | A wake word report with how well it was heard; audio; "stopped talking"; typed text to the assistant; a correction of who is speaking; mute | The device's new state; speech audio; tag events; who was recognised; the text of what was heard and of what the assistant says, as it goes; that the conversation is closing, and that it has closed |
| Screens | What the person did on a described screen | A screen to show; new data for it |
| Sign-in | Email address, code, invite | Credential; "waiting for approval" |
| Health | Ping | Pong |

Every command carries a number, and its result carries the same number.

## What the messages must carry

The shapes are not designed. What must be carried follows from the
design. Which group carries approvals, glance bars and settings is a
question below.

- **A notification's state.** Its section, whether it needs an answer,
  whether it was seen, and when a snooze ends. Every change, made by a
  person on a device or by the server, reaches every device of that
  person. See
  [notifications and routing](notifications-and-routing.md).
- **An action on a notification,** with its snooze time where there is
  one. An action for the device that holds the source waits for it, as
  described there.
- **Who is speaking.** When an assistant recognises a person, the
  server tells the device the person's name, photo and accent, so that
  a household device can show them for as long as the conversation
  lasts. The device can correct the match, by touch or by voice, and
  that correction goes up. See
  [speaker identification](../voice/speaker-identification.md).
- **The state of the assistant,** such as listening, thinking or
  speaking, so that a device can show its character, and when a
  conversation is about to close and has closed. The server decides
  when a conversation closes, after a time without speech, 30 seconds at
  first. The device shows no countdown. See
  [character](../voice/character.md).
- **Mute.** The person mutes the microphone on the device, and the
  character looks muted. Where the state of mute is held is a question
  in [assistants](../voice/assistants.md#open-questions).
- **The text of the conversation as it happens:** what the person said,
  as heard, what they typed, and what the assistant says, each marked
  apart. A client shows the live chat from all of it, and the line of
  words under the figure from the assistant's words only.
- **The assistants of a device.** The server tells a device which
  assistants are assigned to it, with their characters, so that a
  tablet can show one figure at a time and change between them.
- **Approvals and questions from an assistant,** and the answer. See
  [approvals](approvals.md).
- **A changed setting.** The device receives the settings that apply to
  it, and a change made elsewhere reaches it, such as a change of
  accent, density or how dark a tablet gets. See [settings](settings.md).
- **Glance bars** for a household device with an idle screen. See
  [glance bars](glance-bars.md).

## Versions

- **The aim is to stay compatible, backwards and forwards.** Adding a
  message or a field never breaks anything; a device or a server ignores
  what it does not know.
- **A breaking change happens only at a major version.**
- **Both sides support several versions at once.** The server speaks to
  older apps, and an app speaks to an older server, across a major
  version change.
- **The hello message carries the version,** so each side knows what the
  other speaks.
- **On a mismatch that cannot be bridged, the older side is asked to
  update:** the app says "update this app", or "the server needs an
  update", whichever is behind.
- **Updating the server warns first** when it will need newer apps.

## The list of capabilities

| Capability | Meaning |
|---|---|
| Screen | It can show things |
| A2UI | It can draw described screens, with the catalog version it knows |
| Character | It shows the assistant's character |
| Text input | It can be typed to |
| Microphone | It can hear |
| Speaker | It can speak and ring |
| Wake word on the device | It detects the wake word itself; otherwise it streams audio |
| Media | It can play audio and video |
| Notifications: source | It forwards notifications from local applications |
| Notifications: actions | It can carry out a reply or an "open" for its own notifications |
| Clipboard | It captures and restores clipboard items |
| Window control | It can control other applications' windows |
| Start applications | It can open an application or a link |
| Always on | It is expected to stay on, such as a tablet in kiosk mode |
| Idle screen | It shows an idle screen with glance bars while nobody uses it |

The catalog version is one number. The server sends a device only
components that its version knows.

## Open questions

- Whether approvals, glance bars and settings travel in the agreed
  groups or in groups of their own. Options: approvals with
  Notifications, since they are items there; settings through Sync,
  since they are kept in the logs; glance bars as a group of their own.
  Recommendation: those three choices.
- Whether choosing an accent in the admin panel sends a preview to the
  real devices, or the panel only draws how it would look on each.
  Recommendation: the panel draws it, and no message is needed.
- Whether audio on the same connection is fast enough, or needs its own.
  To be measured when the first voice device exists.
- Whether JSON is fast enough for sync of large histories, or a compact
  format is needed.
