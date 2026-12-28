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
- **The app is the product.** Notifications, kiosk mode, the share
  sheet and timers while home cannot be reached need the app.
- **A smaller first release.** The page is nice to have, not needed to
  start.

The first release still proves that the core builds and runs in a
browser, through the [admin panel](web-admin.md).

## What the first release lacks

Without the voice page, the first release has no way to talk to an
assistant from a browser. A guest with only a browser cannot talk to a
guest assistant.

The first release accepts this gap and says so. It offers no way in, such
as a typed chat in the browser.

## Design

- **It is a web page in TypeScript,** drawn with the same component
  library as the app and the admin panel. See [the clients](README.md).
- **It runs the same Rust core as the admin panel,** compiled for the
  browser. Permissions are part of the one message interface, so the same
  core serves both. See
  [the Rust core in a browser](../../../reference/core-in-the-browser.md).
- **The page streams audio to the server,** and the server detects the wake
  word. The page stays small. See [wake word](../voice/wake-word.md).
- **It shows the assistant's figure and any screen the assistant
  presents,** as the app does.
- **The character is drawn as in every client,** with three.js and
  `@pixiv/three-vrm` on a canvas, through WebGL 2, with the pose from the
  Rust core. See [the figure framework](../figure/README.md).
- **It works only while the page is visible.**
- **Browsers require HTTPS** for the microphone. See
  [networking](../server/networking.md).

## Verified and assumed

Assumed, needing a build to confirm:

- Detecting the wake word on the server scales to several pages on a
  low-power box.
- The figure runs well enough through WebGL 2 in the browser of a tablet
  of about four years old.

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
  assistant: there a guest reaches it without set-up, and a quiet link on
  the page leads to the set-up. Voice also needs HTTPS that this browser
  already trusts. That holds either when the household's own certificate is
  installed on that device, or, once it exists after the first release,
  through the household's own public name and certificate. Without it the guest can type but not talk. See
  [identity and sharing](../server/identity-and-sharing.md).

## Voice and chat

The page folds as the app does: the call, and the call folded into a chat.

- By default the page is spoken to.
- **A button opens the conversation as text.** It shows what has been said
  so far. The person's final text is added when their turn has ended.
- **A person can also chat by typing,** to keep things quiet. The
  assistant then answers in text and does not speak.

## Open questions

The owner (28 December 2026) wants a web version that is much like the
Android app and runs in any browser, for example on a TV. It is mainly for
household devices, and personal devices are allowed too.

- When is it built: now, or after the first release as decisions 430, 749
  and 1642 say?
- How does a browser get HTTPS that it trusts, on a device such as a TV
  where the household's own certificate may not be installable? The
  microphone needs it.
- Does it replace the voice page, which is the talking screen only?
  Suggested answer: yes. There is one web page, and it is the whole app:
  talking, Overview, lists, timers and settings.
- What does it do while home cannot be reached?
  Suggested answer: it says so and waits. It keeps no copy of household
  data, as decision 1390 has it for timers.
- How is it used on a TV, which has a remote and often no microphone or
  touch?
  Suggested answer: every screen works with the arrow keys, OK and Back of
  the remote, from the first version. Without a microphone the buttons for
  talking are hidden.
- When does a personal browser show notifications?
  Suggested answer: only while the page is open. Notifications to a closed
  page go through Google, Apple or Mozilla, and are left out.
- At which address does it open?
  Suggested answer: `/app` on the server's own address. The admin panel
  stays where it is.
