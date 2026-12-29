# The bridge

The one message interface between a UI and the Rust core. Part of
[clients](README.md).

Status: draft. The first version is built.

## What it is

- **One interface for every UI.** The screens talk to the core through
  it and through nothing else. See [the UI](README.md#the-ui).
- **It carries the envelope.** A message between a UI and the core is
  the same envelope as between a device and the server: `type`, `id`,
  `re` and `body`. The bridge passes every envelope on; the screen or
  the core that receives it ignores an unknown `type` or field. See
  [the envelope](../server/protocol.md#the-envelope).
- **It holds no logic.** The core does the logic. The bridge and its
  bindings only carry messages.
- **The types are generated from Rust.** See
  [repository](../repository.md).

## Its shape

- **One envelope as JSON text, in each direction.** An adapter or a
  binding only carries envelopes as text. The one exception is the
  browser worker: when the core refuses a message, the worker tells the
  page which one, so that the page can fail the request for it.
- **A page makes its bridge once and keeps it.** In the app, a page's
  message ids go on across a reload, so that an answer for the page
  before it never answers a new request.
- **In Rust the core sits behind one trait.** It gets every message
  from the UI, and a handle with which it sends to the UI at any time.
- **Nothing is lost at the start.** A message for the UI that is made
  before a page listens is kept, and handed over in order once it does.
  The page itself keeps at most 1,000 messages that no listener has
  taken yet, and drops the oldest beyond that.
- **Messages wait while a page is away.** Once the app sees that a
  page reloads, or has handled the page closing its bridge, the core's
  messages are kept again until the page listens once more.
- **In TypeScript there is one `Bridge`:** send, request (send and wait
  for the answer), subscribe, on (one type) and close.
- **A UI checks the core with `health.ping`,** the message a device
  checks the server with. The core answers `health.pong` itself. Until
  the core has logic of its own, a stand-in behind the bridge answers
  only this message.
- **The saved copy answers `device_copy.*`** in the installed app and in the
  web app, also without home. In the web app the core itself tells home that
  a notification was received, once it is stored. The page does not.

## Where it lives

| Part | Folder | Holds |
|---|---|---|
| The interface in Rust | `crates/bridge` | Built natively and for the browser |
| The Tauri glue | `crates/bridge`, behind a Cargo feature | Off by default, since CI has no WebKitGTK. The desktop shell switches it on |
| The browser binding | `crates/bridge-wasm` | The same interface as WebAssembly. Its build for the admin panel is written into `packages/bridge/wasm`. The one for the web app, with the saved copy (Cargo feature `saved-copy`), goes into `packages/bridge/wasm-app`. Neither is kept in git |
| The TypeScript side | `packages/bridge` | The interface the screens use, with three adapters |
| The demo | `packages/bridge/demo` | A plain page and a small Tauri app that send one message round. The Tauri app is outside the Cargo workspace. Removed once the desktop shell and the admin panel exist |

The licences of Tauri's own dependencies are checked when the desktop
shell brings Tauri into the workspace.

## The three adapters

| Adapter | Used by | The core runs |
|---|---|---|
| Tauri | The desktop client and the phone and tablet app | Natively, inside the app |
| Browser worker | The admin panel and the web app | As WebAssembly in a background worker of the page |
| Mock | Screens and components while they are built | Nowhere: it replays [the reference conversation](../server/protocol.md) from fixture data |

## The mock

- **The page plays the device.** When the page sends a message, the
  mock moves to the next device message of that type in the recording
  and delivers the server's messages around it.
- **`re` points at the page's own message.** An answer to a message the
  page did not send carries no `re`.
- **It can deliver every server message at once,** for a story that
  only wants the data.
- **A dropped connection in the recording is passed over,** since no
  message tells a UI about the connection yet.

## More than one window

When an app has more than one window, each window has its own bridge to
the one core. An answer goes only to the window that asked, and a
message the core sends on its own goes to every window. This is not
built yet: it is built with the first package that opens a second
window. Until then an app has one window on the bridge. The work is
kept as
[issue 20](https://github.com/ianwijma/virtual-assistant/issues/20),
which stays open until it is built.

## Open questions

None at the moment.
