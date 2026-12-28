# Web app

The phone and tablet app in a browser, so that nobody has to install
anything. Part of [the clients design](README.md).

Status: draft. The web app is part of the first release, as a personal and
as a household device (decision 2441). It replaces the voice page, which
was the talking screen only (decision 2442). How it looks is in
[the visual design of the web app](../../visual/voice-page.md).

## What it is

One web page that is the [phone and tablet app](mobile.md) in a browser. It
is not a design of its own. Like the app, it is one app in two forms:

| Set up as | What it is |
|---|---|
| Household, the main use | The household screen in a room, made for talking, as on the [household tablet](household-tablet.md) |
| Personal | The full app: talking, Overview, Timeline, lists, timers and settings, as on a person's phone |

It is for devices the app does not support, such as a TV, and for people
who do not want to install the app.

## Where it opens

- **At `/app` on the server's own address** (decision 2447). The admin
  panel stays where it is. The server serves both, so the page knows its
  server and does not search for it.
- **The admin panel has a link to it,** "Open web app" (decision 2448).
- **A public domain comes later.** The same page on a domain of the project
  would need no certificate to be installed. That is
  [issue 905](https://github.com/ianwijma/virtual-assistant/issues/905).

## The certificate

It works as for the admin panel (decision 2444). The plain HTTP address
serves the page with the household's own certificate and the steps to
install it, and a link to the HTTPS address. See
[networking](../server/networking.md#ports-and-addresses).

A browser that does not trust the certificate has no microphone, and
cannot open the page while home cannot be reached.

## Personal or household

When the page is first opened, the person chooses to use it as a personal
or as a household device, with the same choice screen and the same set-up
as in the [phone app](mobile.md). A personal page is signed in with an
email address and a code. A household page joins as a household device does
and waits for an admin's approval. See [pairing](../server/pairing.md).

- **The page remembers how it was set up,** in that browser. It can be
  reset from its settings.
- **A page that is not set up shows the choice screen first.** The
  exception is a household that allows any browser to reach its guest
  assistant: there a guest reaches it without set-up, and a quiet link on
  the page leads to the set-up. Without a trusted certificate the guest can
  type but not talk. See
  [identity and sharing](../server/identity-and-sharing.md).

## While home cannot be reached

The web app keeps working, like the app (decision 2443). It keeps a saved
copy in the browser, writes there first, and sends what waits when home is
back. See [data and sync](../server/data-and-sync.md). The assistant and
voice need home, as on every client.

- **The page itself is kept in the browser too,** so that it opens without
  home. A browser allows that only with a trusted certificate.
- **A timer rings only while the page is open.** A closed page cannot ring.
- **A browser may delete the copy.** Safari does so after 7 days without
  use, unless the page is on the Home Screen. A change that was not sent
  yet is then lost, and the page is set up again.

## Voice and chat

- **The page streams audio to the server,** and the server detects the wake
  word. See [wake word](../voice/wake-word.md).
- **It listens only while the page is visible.** A browser cannot listen in
  the background.
- By default the household form is spoken to.
- **A button opens the conversation as text.** It shows what has been said
  so far. The person's final text is added when their turn has ended.
- **A person can also chat by typing,** to keep things quiet. The
  assistant then answers in text and does not speak.

## On a TV

A TV only shows things (decision 2445): the clock, the timers, the figure
and the cards. It is controlled by voice where it has a microphone, and
otherwise from another device. The screens are not made for the remote.

- **An admin sets "Only show" for the device,** in the admin panel. It hides
  every button. The set-up itself is done once with whatever the TV's
  browser offers.

## Notifications

A personal page shows notifications only while it is open (decision 2446).
Notifications to a closed page would go through Google, Apple or Mozilla.
Who wants them at any time installs the app.

## How it is built

- **It is a web page in TypeScript,** drawn with the same component library
  and the same shared screens as the app. See [the clients](README.md).
- **It runs the same Rust core as the admin panel,** compiled for the
  browser, with a store that lasts. See
  [the Rust core in a browser](../../../reference/core-in-the-browser.md).
- **The character is drawn as in every client,** with three.js and
  `@pixiv/three-vrm` on a canvas, through WebGL 2, with the pose from the
  Rust core. See [the figure framework](../figure/README.md).
- **What only the installed app can do is left out:** kiosk mode, the share
  sheet, listening with the screen off, and alarms while the app is closed.

## Verified and assumed

Assumed, needing a build to confirm:

- Detecting the wake word on the server scales to several pages on a
  low-power box.
- The figure runs well enough through WebGL 2 in the browser of a tablet
  of about four years old, and in that of a TV.
- The browser of a TV can open the page. Whether a TV can install the
  household's certificate was not tested.

## Open questions

- How does a page know that it only shows things, as on a TV?
  Reading: an admin sets "Only show" for that device in the admin panel.
  (To confirm.)
- What is the link in the admin panel called?
  Reading: "Open web app". (To confirm.)
- What does the household form show besides talking?
  Reading: the same as the household tablet: the idle screen, talking, and
  the household's lists and timers. (To confirm.)
