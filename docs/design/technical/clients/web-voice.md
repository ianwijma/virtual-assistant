# Web app

The phone and tablet app in a browser, so that nobody has to install
anything. Part of [the clients design](README.md).

Status: draft. The web app is part of the first release, as a personal and
as a household device (decision 2544). It replaces the voice page, which
was the talking screen only (decision 2545). How it looks is in
[the visual design of the web app](../../visual/voice-page.md).

## What it is

One web page that is the [phone and tablet app](mobile.md) in a browser. It
is not a design of its own. Like the app, it is one app in two forms:

| Set up as | What it is |
|---|---|
| Household, the main use | The household screen in a room, made for talking, as on the [household tablet](household-tablet.md) |
| Personal | The full app: talking, Overview, Timeline, lists, timers and settings, as on a person's phone |

It is for devices the app does not support, and for people who do not want
to install the app.

## Where it opens

- **At `/app` on the server's own address** (decision 2549). The admin
  panel stays where it is. The server serves both, so the page knows its
  server and does not search for it.
- **The admin panel has a link to it** (decision 2550).
  Reading: it is called "Open web app".
- **A browser ties the page to the address it was opened at.** The sign-in,
  the saved copy and changes that wait belong to that address.
  Reading: the web app always opens at
  [the household's address](../server/networking.md#the-households-address).
  When that changes, each browser is set up again, until moving to a new
  address is built.
- **A public domain comes later.** The same page on a domain of the project
  would need no certificate to be installed. That is
  [issue 905](https://github.com/ianwijma/virtual-assistant/issues/905).

## The certificate

It works as for the admin panel (decision 2547). The plain HTTP address
serves the page with the household's own certificate and the steps to
install it, and a link to the HTTPS address. See
[networking](../server/networking.md#ports-and-addresses).

A browser that does not trust the certificate first shows a warning. Where
the browser lets a person go past it, the page opens, but it is not relied
on for the microphone or for opening without home. Some browsers do not let
a person past it.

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
  the page leads to the set-up. Without a trusted certificate the guest has
  to go past the browser's warning, and can then type but not talk. See
  [identity and sharing](../server/identity-and-sharing.md).

## While home cannot be reached

The web app keeps working, like the app (decision 2546). It keeps a saved
copy in the browser, writes there first, and sends what waits when home is
back. See [data and sync](../server/data-and-sync.md). The assistant and
voice need home, as on every client.

- **The page itself is kept in the browser too,** by a service worker with
  a cache, so that it opens without home. That needs a trusted certificate
  and one earlier visit while home could be reached.
- **A timer rings only while the page is open.** A closed page cannot ring.
  A page in the background may be paused by the browser, and sound may need
  one touch on the page first. Then the ring goes to another device, see
  [timers](../server/timers.md).
- **A browser may delete the copy.** Safari may do so after 7 days on which
  the browser was used but nobody touched this site. A web app that is
  opened from the Home Screen keeps its own copy, for which this does not
  hold. A change that was not sent yet is lost with the copy, and the page
  is set up again.

## Voice and chat

- **The page streams audio to the server,** and the server detects the wake
  word. See [wake word](../voice/wake-word.md).
- **It listens only while the page is visible.** Browsers differ in what a
  hidden page may do, so the web app does not listen there.
- By default the household form is spoken to.
- **A button opens the conversation as text.** It shows what has been said
  so far. The person's final text is added when their turn has ended.
- **A person can also chat by typing,** to keep things quiet. The
  assistant then answers in text and does not speak.

## Notifications

A personal page shows notifications only while it is open (decision 2548).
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
- **What needs the installed app is left out:** kiosk mode, being a target
  in the share sheet of other apps, listening with the screen off, and alarms while the app is closed.

## Verified and assumed

Assumed, needing a build to confirm:

- Detecting the wake word on the server scales to several pages on a
  low-power box.
- The figure runs well enough through WebGL 2 in the browser of a tablet
  of about four years old.

## Open questions

- A timer is due on a web app that cannot make a sound. What happens?
  Reading: after 10 seconds it rings on the phone of the person who set it,
  or on the other household devices when nobody was recognised. Without any
  of these nothing rings. (To confirm.)
- When and how is the household's address chosen?
  Reading: in the first set-up of the server, and the web app always opens
  at it. See [networking](../server/networking.md#the-households-address).
  (To confirm.)
- What is the link in the admin panel called?
  Reading: "Open web app". (To confirm.)
- What does the household form show besides talking?
  Reading: the same as the household tablet: the idle screen, talking, and
  the household's lists and timers. (To confirm.)
- How does the web app work away from home, when the household's address
  only works at home?
  Suggested answer: it does not. The set-up of the server and the link say
  so, and an address that is also reachable over Tailscale lifts it.
- The web app is open in two tabs of one browser. What happens?
  Suggested answer: one tab works at a time. The other says that Heem is
  open in another tab, with the button "Use here".
- Someone uses a personal web app on a computer that others use too. What
  protects their lists and chats?
  Suggested answer: the set-up explains it, and says to sign out.
- A notification comes while the page is open, but the person is in another
  tab. Where does it show?
  Suggested answer: also as a message of the browser, when the person allows
  that.
