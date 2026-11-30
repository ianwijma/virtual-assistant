# Voice page

The app's talking screen in a browser, for talking to an assistant from
any device with one. Part of [the clients design](README.md).

Status: draft. The voice page comes after the first release. The app for
phones and tablets is the first way to talk to an assistant. The look is
in [the visual design of the voice page](../../visual/voice-page.md).

## What it is

A quick way to reach an assistant from a browser. It is not a design of
its own: it is the talking screen of the [phone and tablet app](mobile.md)
in a browser, with the same call and stage, the same controls, the same
set-up screen and the same reset in its settings. On a wide screen the page
is the stage. See [the clients](README.md).

## Why it comes after the first release

- **A browser cannot keep listening for the wake word.** A page works only
  while it is visible, and the server detects the wake word from streamed
  audio. A native app can listen with the screen off.
- **The native app is the product.** Notifications, kiosk mode, the share
  sheet and timers while home cannot be reached need the native shell.
- **The character and the blur are heaviest in a browser,** on the old
  tablets where it would be used most.
- **A smaller first release.** The page is nice to have, not needed to
  start.

## What the first release lacks

Without the voice page, the first release has no way to talk to an
assistant from a browser. This leaves out two cases:

- **A tablet too old for the app** cannot be a household device.
- **A guest with only a browser** cannot talk to a guest assistant.

The first release accepts this gap and says so. It offers neither of
them a way in, such as a typed chat in the browser.

## Design

- **The page streams audio to the server,** and the server detects the wake
  word. The page stays small. See [wake word](../voice/wake-word.md).
- **It shows the assistant's figure and any screen the assistant
  presents,** as the app does.
- **The character is drawn by the shared renderer,** compiled to
  WebAssembly, through wgpu's WebGPU backend, or WebGL2 in a browser
  without WebGPU. Whether it runs well enough on an old tablet's browser
  is measured when the page is built; three-vrm is the fallback. See
  [character control](../voice/character-control.md). This was answered
  by an agent at the owner's request and is under "To confirm" in
  [the open questions](../../../open-questions.md).
- **It works only while the page is visible.**
- **Browsers require HTTPS** for the microphone. See
  [networking](../server/networking.md).
- **An old tablet's browser gets the simpler glass and reduced motion.**
  See [the clients](README.md).

## Verified and assumed

Assumed, needing a build to confirm:

- Detecting the wake word on the server scales to several pages on a
  low-power box.
- The shared renderer runs well enough through WebGL2 in an old tablet's
  browser.

## Personal or household

When the page is opened, the person chooses to use it as a personal
device or as a household device, with the same choice screen and the same
set-up as in the [phone app](mobile.md). A personal page is signed in with
an email address and a code, and a household page joins as a household
device does and waits for an admin's approval. See
[pairing](../server/pairing.md).

- **The page remembers how it was set up,** in that browser. It can be
  reset from the page.
- **A page that is not set up shows the choice screen first.** The
  exception is a household that allows any browser to reach its guest
  assistant: there a guest can talk at once, and a quiet link on the page
  leads to the set-up. See
  [identity and sharing](../server/identity-and-sharing.md).

## Voice and chat

The page folds as the app does: the call, and the call folded into a chat.

- By default the page is spoken to.
- **A button opens the conversation as text.** It shows what has been said
  so far and updates live while the person talks.
- **A person can also chat by typing,** to keep things quiet. The
  assistant then answers in text and does not speak.

## Open questions

- Can the shared Rust core be compiled for the browser, so that a later
  voice page reuses the core and the components, as the admin panel
  already does with Rust and Leptos? This is for research, and nothing
  has been checked. The alternative is a small page that only relays
  audio.
