# The Rust core in a browser

Research into compiling the shared Rust core to WebAssembly, so that a
browser client after the first release runs the same core under a
JavaScript UI. It follows
[a JavaScript front end](javascript-front-end.md). Nothing here is
decided. The questions it raises are in
[the open questions](../open-questions.md).

Researched on 29 November 2026 from documentation, source code and
engineering articles. Nothing was built or measured. A claim is verified
where a source is named, and assumed where it says so.

Since this research the admin panel runs the core in the browser, without
stored data, so the browser build is part of the first release (decisions
706, 709 and 748). The server's own certificate authority was chosen
(decision 736). A full [web app](../design/technical/clients/web-voice.md)
with the same core and a saved copy is part of the first release (decisions
2544 to 2546). Where this research says otherwise, that design holds: about
the release, the admin panel, timers, and how sound is sent.

Built since, for the web app: the core keeps the saved copy in the browser's
IndexedDB and answers `device_copy.*` with the same code as the installed app
(`crates/device-store`, `crates/device-copy`). `crates/bridge-wasm` fills in
what the browser does itself: its tasks, `fetch` for the files of home, and the
console for its log lines. Timers are kept up to date there, and do not ring
yet. The page at `/app` runs on this core and sets a browser up with it. After
that it has only a simple first screen.

## The web app's core and its page

The page is in `packages/bridge/src/saved-copy-worker.ts`, the core in
`crates/bridge-wasm`. What the web app has beside the installed app:

- **A sign-in counts once the browser stored it.** When it did not, the page
  gets `signin.not_saved` in place of `signin.granted`, and nothing is synced.
  The core holds the grant in memory. `session.keep_sign_in_again` tries the
  store again and is answered with one of those two. The core also tries by
  itself when it connects again. While it cannot, the welcome names no
  device. The installed apps do not have this (`holding_unkept_grants`).
- **A household device that waits** keeps its token, name and room with
  `device_copy.waiting_registration_save`, `_read` and `_forget`. The page
  announces the device again with them; the core does not. They go in the
  write that keeps the sign-in.
- **Another person pairs a browser that holds somebody's copy.** The core
  ends, clears the whole copy, also without room, and stores only the new
  sign-in. Then the page
  hears `startAgain` and loads anew. When the browser refuses, it hears
  `startAgainFailed`. Whatever goes wrong in between, the new sign-in never
  stands next to the first person's data: at worst the browser is not set up.
- **Clearing does not open the copy.** `clearSavedCopy` runs in a worker of
  its own, for a reset, a sign-out and a damaged copy. It takes the place from
  any other tab, also a paused one, and works without room. Only when the
  browser's own stores are broken does it delete the whole IndexedDB database.
  Every tab that runs lets go of it for that. A paused tab does not: then it
  fails as `other` after 10 seconds, and so does opening the copy until that
  tab wakes or is closed. `place_taken` is only for a place that is lost, since
  the page then starts another core by itself.
- **When home removed the browser and there is no room to note it,** the core
  first deletes what home can send again: figures, photos of people and
  wallpaper pictures. Nothing that waits to be sent is touched. It tries once
  more after 3 seconds, as a browser may free the room a little later. If the
  note is still refused, the copy stays hidden while the page is open, the page hears
  `device_copy.save_failed`, and the note goes along with every later write.
  What is left: a page that is closed before any write fits, and is opened
  again without home, shows the copy until home is reached. So the page loads
  anew only once the note is stored: `device_copy.waiting_registration_forget`
  is answered then. Until that it shows nothing of the last person, and offers
  "Try again" when it cannot be stored.
- **A damaged copy has its own reason,** `damaged`: blocks are missing, or
  SQLite calls the file corrupt or no database, when the copy is opened. A
  damaged part that only a later read meets fails that read.
- **A tab connects only while it has the saved copy.** The core asks the
  browser before each attempt and before it says hello. A tab that lost the
  copy never connects again, so it cannot end the newer tab's connection.
- **The answer to the device's own removal** is the notice `ownRemoval`:
  `unanswered`, `removed`, `refused` or `confirmation_needed`.

## The web app's core and its page

The page is in `packages/bridge/src/saved-copy-worker.ts`, the core in
`crates/bridge-wasm`. What the web app has beside the installed app:

- **A sign-in counts once the browser stored it.** When it did not, the page
  gets `signin.not_saved` in place of `signin.granted`, and nothing is synced.
  The core holds the grant in memory. `session.keep_sign_in_again` tries the
  store again and is answered with one of those two. The core also tries by
  itself when it connects again. While it cannot, the welcome names no
  device. The installed apps do not have this (`holding_unkept_grants`).
- **A household device that waits** keeps its token, name and room with
  `device_copy.waiting_registration_save`, `_read` and `_forget`. The page
  announces the device again with them; the core does not. They go in the
  write that keeps the sign-in.
- **Another person pairs a browser that holds somebody's copy.** The core
  ends, clears the whole copy, also without room, and stores only the new
  sign-in. Then the page
  hears `startAgain` and loads anew. When the browser refuses, it hears
  `startAgainFailed`. Whatever goes wrong in between, the new sign-in never
  stands next to the first person's data: at worst the browser is not set up.
- **Clearing does not open the copy.** `clearSavedCopy` runs in a worker of
  its own, for a reset, a sign-out and a damaged copy. It takes the place from
  any other tab, also a paused one, and works without room. Only when the
  browser's own stores are broken does it delete the whole IndexedDB database.
  Every tab that runs lets go of it for that. A paused tab does not: then it
  fails as `place_taken` after 10 seconds, and so does opening the copy until
  that tab wakes or is closed.
- **When home removed the browser and there is no room to note it,** the core
  first deletes what home can send again: figures, photos of people and
  wallpaper pictures. Nothing that waits to be sent is touched. If the note is
  still refused, the copy stays hidden while the page is open, the page hears
  `device_copy.save_failed`, and the note goes along with every later write.
  What is left: a page that is closed before any write fits, and is opened
  again without home, shows the copy until home is reached.
- **A damaged copy has its own reason,** `damaged`: blocks are missing, or
  SQLite calls the file corrupt or no database, when the copy is opened. A
  damaged part that only a later read meets fails that read.
- **A tab connects only while it has the saved copy.** The core asks the
  browser before each attempt and before it says hello. A tab that lost the
  copy never connects again, so it cannot end the newer tab's connection.
- **The answer to the device's own removal** is the notice `ownRemoval`:
  `unanswered`, `removed`, `refused` or `confirmation_needed`.

## In short

- **The core can run in a browser.** Protocol, sync, storage and the
  logic of the system features run as they are.
- **The edges are browser features called from Rust,** some through a
  few lines of JavaScript: the microphone, playing sound, notifications,
  the clipboard.
- **Some things no page can do:** work in the background, find the
  server on the network, open plain sockets, watch the clipboard.
- **HTTPS is the hard part, not WebAssembly.** A page served over plain
  HTTP from an address in the home gets no microphone.
- **The core has to be written for this from the first commit.**

## Capability by capability

| Capability | From Rust in the browser | What a page cannot do |
|---|---|---|
| Microphone | Rust asks the browser for it (assumed). The browser cancels echo and noise. About 30 lines of JavaScript carry the sound to the core. The Rust sound library `cpal` cannot capture on the web (verified in its source, 0.18.2) | No microphone without HTTPS. iOS stops the sound when the screen locks |
| Wake word | A small model can run in WebAssembly (`sherpa-onnx`, Apache-2.0). Its cost was not measured | Not while the tab is hidden. The page streams to the server instead |
| Sending sound | WebSocket. Opus through the browser's own encoder, except in Firefox on Android; plain samples as the fallback | |
| Playing speech | Decoded in Rust, played through the browser | Sound starts only after a touch |
| Network | `fetch` and WebSocket | No plain sockets and no discovery on the network: the page is opened by its address. The browser does the encryption, so the server's key is checked inside our own protocol (assumed) |
| Tasks and threads | One thread. Only a small part of the Tokio runtime works | Threads need special headers on the server and are not relied on |
| Storage | SQLite through `rusqlite`, since its version 0.38. Its fast storage works only in a background worker | Safari deletes a page's data after 7 days without use, unless the page is on the Home Screen. Browser data is a cache |
| Notifications | Web Push through a service worker. On iOS only for a page on the Home Screen | Push goes through Apple, Google or Mozilla. Without it, notifications show only while the page is open |
| Timers | The logic runs in the core | None fires with the tab closed. The server keeps them |
| Clipboard | On a touch, in the open page | No watching in the background |
| Keeping the screen awake | The browser's wake lock | |
| Keys and identity | The Rust cryptography libraries work. The device key is kept by the browser so that it cannot be copied out (assumed) | No system key store. Clearing the site's data loses the key, and the page pairs again |
| Size | Element's Rust core is 2.1 MB compressed and Bitwarden's 3.4 MB (measured from their packages) | |

The core runs in a background worker of the page, because the fast
storage only works there. The page keeps the UI, the microphone and the
piece that carries the sound.

## Rules for the core from the first commit

- **The core does no input or output itself.** It takes events in and
  gives effects out. Storage, network, clock, random numbers, sound in,
  sound out, notifications and clipboard are each an interface that the
  platform fills in. Element's cryptography core and Crux are built this
  way.
- **No files, sockets, threads or system clock in the core's crates.**
  Tokio stays in the native parts.
- **No call that blocks.**
- **One message interface on the core.** It travels to the worker in a
  browser, through Tauri in the apps, and through generated bindings in
  a native shell.
- **The binding crates hold no logic.**
- **CI builds the core for the browser** from the first commit.

Element found the costs in practice: no system time, trouble with types
that must be safe to send between threads, and about 10,000 lines of
bindings written by hand.

## HTTPS for the home server

A browser gives the microphone only to a page it trusts, and a page over
HTTPS cannot open a plain WebSocket. So the server must serve the page
and the connection under a name with a certificate the browser accepts.

| Way | Works for guests | Cost |
|---|---|---|
| The server's own certificate authority | No | Installed once on every device. On iOS it also needs a switch in the settings |
| A public name per household that points to the home address, as Plex does | Yes | The project runs a DNS service, and renewal needs the internet. Public certificates will last 47 days by 2029, so renewal must be automatic. Some routers block such names |
| A certificate for the address itself from Let's Encrypt | | Needs an address reachable from the internet, so not for a home network (assumed) |
| Tailscale's certificates | No | Every device needs Tailscale |

How a browser gets HTTPS it trusts is already in the open questions,
under networking.

## The core inside the Tauri app

The WebAssembly core could also run inside the web view of the Tauri
app. It should not: there it would lose discovery, sockets, the system
key store, threads, a real database file and work in the background,
which are what the native shell is for. In Tauri the core stays native
Rust, behind the same message interface.

## The admin panel

The admin panel needs none of this. It is served by the server and used
only while the server is reachable, so a TypeScript front end can talk
straight to the server.

## What the findings point to

This is the researcher's reading. The owner decides.

- **A browser client on the same core is possible after the first
  release,** if the core follows the rules above from the start.
- **What a browser client can be is narrower than the app:** it works
  while it is open, and the server does the rest.
