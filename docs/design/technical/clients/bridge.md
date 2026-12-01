# The bridge

The one message interface between a UI and the Rust core. Part of
[clients](README.md).

Status: draft. The first version is built; see the open questions for
what waits for approval.

## What it is

- **One interface for every UI.** The screens talk to the core through
  it and through nothing else. See [the UI](README.md#the-ui).
- **It carries the envelope.** A message between a UI and the core is
  the same envelope as between a device and the server: `type`, `id`,
  `re` and `body`. An unknown `type` or field is ignored. See
  [the envelope](../server/protocol.md#the-envelope).
- **It holds no logic.** The core does the logic. The bridge and its
  bindings only carry messages.
- **The types are generated from Rust.** See
  [repository](../repository.md).

## Where it lives

| Part | Folder | Holds |
|---|---|---|
| The interface in Rust | `crates/bridge` | Built natively and for the browser |
| The browser binding | `crates/bridge-wasm` | The same interface as WebAssembly. Its build is written into `packages/bridge/wasm` and is not kept in git |
| The TypeScript side | `packages/bridge` | The interface the screens use, with three adapters |

## The three adapters

| Adapter | Used by | The core runs |
|---|---|---|
| Tauri | The desktop client and the phone and tablet app | Natively, inside the app |
| Browser worker | The admin panel, and the voice page later | As WebAssembly in a background worker of the page |
| Mock | Screens and components while they are built | Nowhere: it replays [the reference conversation](../server/protocol.md) from fixture data |

## Open questions

Each is also in [the open questions list](../../../open-questions.md).

- What does the core answer itself, so that a UI can tell the bridge
  works?
  Suggested answer: a UI checks the core with `health.ping`, the message
  a device checks the server with, and the core answers `health.pong`
  itself. Until the core has logic of its own, a stand-in behind the
  bridge answers only this message.
- What shape does the bridge have?
  Suggested answer: one envelope as JSON text in each direction. In
  Rust the core sits behind one trait: it gets every message from the
  UI, and a handle with which it sends to the UI at any time. A message
  for the UI that is made before a page listens is kept, and handed
  over in order once it does. In TypeScript there is one `Bridge` with
  send, request (send and wait for the answer), subscribe, on (one
  type) and close. An adapter only carries text.
- How does the mock replay the reference conversation?
  Suggested answer: the page plays the device. When the page sends a
  message, the mock moves to the next device message of that type in
  the recording and delivers the server's messages around it, with `re`
  pointing at the page's own message. It can also deliver every server
  message at once, for a story that only wants the data. A dropped
  connection in the recording is passed over, since no message tells a
  UI about the connection yet.
- Where do the Tauri glue and the demo live?
  Suggested answer: the Tauri glue is in `crates/bridge` behind a Cargo
  feature that is off by default, since CI has no WebKitGTK; the desktop
  shell switches it on. The demo that sends one message round is in
  `packages/bridge/demo`, with its small Tauri app outside the Cargo
  workspace. It is removed once the desktop shell and the admin panel
  exist. The licences of Tauri's own dependencies are checked when the
  desktop shell brings Tauri into the workspace.
