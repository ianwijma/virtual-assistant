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

Native shells (Jetpack Compose on Android, SwiftUI on iOS) over the shared
Rust core, joined by generated bindings (UniFFI). Official A2UI renderers
exist for both. The blur on Android is drawn with the Haze library on
Android 12 and later, with a flat tint on Android 11 and earlier. See
[the clients](README.md).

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
- Do the phone and tablet app stay on native screens over the Rust
  core? No Rust toolkit can draw the phone app within the design today.
  Slint is the nearest, and has no screen reader on a phone yet. Flutter
  is the proven other way, with its UI in Dart. See
  [UI toolkits for each client](../../../reference/ui-toolkits.md).
- Is the state of each screen kept in the Rust core, so that the
  native side of the phone app only draws? This is the architecture of
  Crux. It makes more of the app Rust, and one core then serves the phones
  and the browser.
- How glass is drawn over the character on Android. The blur
  library for Compose cannot blur one kind of GPU surface, and the other
  kind is not confirmed.
- Is the voice service on Android designed as its own piece in
  Kotlin over the Rust core, apart from the shell that draws the
  screens? Listening with the screen off, kiosk mode, push without
  Google, sound routing and the light sensor are Kotlin of our own in
  Tauri and in Capacitor alike, and the core needs an entry point that
  works without the screens. See
  [Tauri 2 as the shell](../../../reference/tauri.md).
