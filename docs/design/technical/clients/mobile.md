# Phone and tablet app

The app for phones and tablets, in personal use and as a household voice
device. Part of [the clients design](README.md).

Status: draft. Android is in the first release. iOS follows after it and
is planned for from the start.

## Two uses

| Use | Device | What it does |
|---|---|---|
| Personal | A person's phone | Their notifications, shared clipboard and assistants. It also receives household events, such as a broadcast, and can be targeted directly |
| Household | A tablet in a room, in kiosk mode | A voice device for everyone, with a screen. See [household tablet](household-tablet.md) |

It is one app. When it is installed, the person chooses to set it up as a
personal device or as a household device, and each choice has its own
sign-in flow. The app is set up with the same panes as every new device.
See [pairing](../server/pairing.md).

The rest of this file is the personal use. The layout follows the width of
the screen, so the phone app on a tablet gets the layout of its width. See
[the clients](README.md).

## The main screens

The app has several main screens and no fixed first one. A person chooses
which screen it opens on, in the settings of the app on that device.

| Screen | What it is |
|---|---|
| Overview | Notifications, with the assistant's card on top |
| Assistant | The character has the screen, ready to be talked to |
| Timeline | Everything of today in one stream, newest first |
| Chat | The conversation with an assistant as text |

- **The bar has four buttons that the person sets, and one fixed
  "All" button.** The fixed button opens a sheet with every area: the
  lists, the clipboard, the settings and any module added later. An
  Edit button there changes the four. A new person's four are Overview,
  the assistant, Timeline and Chat. Anything can be one of the four: an
  area, a single list such as Shopping, and later a screen of a module.
  The four are set per device, on that device. See
  [settings](../server/settings.md).
- **The Overview is Notifications.** It has the same three sections as on
  every device, with the assistant's card on top and no greeting. The
  settled section is folded to one line with a count. A new notification
  enters the top of the list and stays there until it has been seen, also
  one that needs no answer. While another area is open, a dot on the
  Overview button shows that something new arrived. The model is in
  [notifications and routing](../server/notifications-and-routing.md).
- **Talking is a call.** The figure has the whole screen, with Mute, Chat
  and End. A line of text under the figure can be switched on with a
  button, and the app remembers it. Chat folds the call into the
  conversation without leaving it. What an assistant shows pops up as a
  sheet over the lower part of the screen. See
  [the clients](README.md).
- **A touch on a clipboard item copies it to the phone.** Holding it
  opens the item, with its whole content and where and when it was
  copied. Its buttons are the actions of the desktop: Copy, Open, Save to
  a file, Pin, Send to a device and Delete. See
  [clipboard](../server/clipboard.md).

## Personal use

- A person signs in with their email address and a one-time code sent to
  it. See
  [identity and sharing](../server/identity-and-sharing.md).
- The phone cannot read the clipboard in the background. It uses a share
  action, a shortcut or a keyboard. See
  [clipboard](../server/clipboard.md).
- Remote access uses the installed Tailscale app first. See
  [networking](../server/networking.md).
- Vibration is a setting of the device, off in a conversation unless
  switched on.

## How it is built

The UI is TypeScript, drawn with the shared component library in the
system web view of Android. It is the Tauri 2 project that also builds
the desktop client: one project for Linux and Android, and for iOS later.
The Rust core runs natively inside it. See [the clients](README.md).

Some parts stay native Kotlin on Android, whatever draws the screens:

- the voice service, which listens for the wake word with the screen off
  and runs the core without the screens;
- kiosk mode;
- push without Google's service, sound focus and Bluetooth routing, the
  light in the room and sync in the background.

Tauri offers none of these, and its team does not plan kiosk mode
(Tauri issue 12634). See
[Tauri 2 as the shell](../../../reference/tauri.md).

The blur is CSS `backdrop-filter` in the system web view. On Android 11
and earlier the client shows a flat tint. How iOS is drawn is not yet
looked into.

## Settings

The app has a settings screen for this device, with the Save bar and a
section for dangerous actions such as a reset. At first, a person's own
settings live in the [admin panel](web-admin.md). The app has a quick link
that opens it already signed in, using the app's own sign-in. A household
device announces itself or uses an admin's invite, and waits for an
admin's approval. See [pairing](../server/pairing.md).

## iOS and macOS

iOS and macOS are built after the first release. A Mac is planned to be
available by then; until then a macOS build can be made in GitHub's CI.
The project publishes its own builds for each platform. Someone who
builds their own version publishes it themselves.

## Open questions

- The App Store's terms conflict with the GPL. How the project's own iOS
  build is published is still to be worked out, before iOS is built.
- How notifications reach a phone when the app is closed. To compare:
  what works on Android without Google's push service, what iOS allows,
  and accepting Google's and Apple's push services with a small relay if
  one is needed. This is research still to do.
- Is the state of each screen kept in the Rust core? The UI is a
  presentation layer, and the open part is how far that goes: whether
  the state of each screen is also kept in the Rust core, which is the
  architecture of Crux, or in TypeScript. In the core it makes more of
  the app Rust, and one core then serves the phones and the browser.
- Is the voice service on Android designed as its own piece in Kotlin
  over the Rust core, apart from the screens that Tauri draws? Listening
  with the screen off, kiosk mode, push without Google, sound routing
  and the light sensor are Kotlin of our own, and the core needs an
  entry point that works without the screens. See
  [Tauri 2 as the shell](../../../reference/tauri.md).
- Whether glass drawn with CSS looks right over the figure, which is
  drawn in a canvas, in the Android web view. It is assumed to look right
  in Chromium and Safari; no source was found.
- Which is the lowest version of Android the app supports? See
  [household tablet](household-tablet.md).
