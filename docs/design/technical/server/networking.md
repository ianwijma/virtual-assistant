# Networking

The home network, remote access and certificates. Part of
[the server design](README.md).

Status: draft.

## Home network by default

Data stays in the house unless the household chooses otherwise. The server
has only its home-network addresses, until somebody installs Tailscale on
its computer.

## Remote access

Remote access goes through Tailscale, and is hidden behind one `tailnet`
crate with three backends. The server listens on every address of the
machine, a Tailscale address included. Installing Tailscale on the server's
computer is the choice for remote access: devices then get the Tailscale
address by themselves, with no switch in the admin panel. Only a device in
the same Tailscale network can use it.

1. **The installed Tailscale app.** Works on every platform now. The
   server is reached on its Tailscale address.
2. **Embedded `tailscale-rs`,** on the server and the desktop, as an
   experimental setting.
3. **Embedded `libtailscale`,** on phones, if it proves workable from the
   Rust core.

An embedded Tailscale keeps its node state (keys, login) in its own
state folder inside the data folder, in the library's own format, like
the vendor tools. The vault holds only the auth key, which is used once.

## The household's address

The household has one address that everything builds on: a number address or
a proper domain name. It is chosen at the beginning (decision 2551).

- **It is chosen in the first set-up of the server** (decision 2590). The
  set-up suggests the number address the server has now, with the advice to keep
  it fixed in the router. Or an admin enters a domain name they own that
  leads to the server. It is part of the household pane, travels as
  `household_address` in `setup.household`, and is kept as a household
  setting. It is fixed once the AI provider is saved, the step after it,
  which makes the default assistant. From then on browsers can be set up,
  and the same message does not change the address, also when that assistant
  is deleted later.
- **At home the [web app](../clients/web-voice.md) always opens at it**
  (decision 2590). The link in the admin panel leads to `/app` at the household's
  address, and `/app` at another address of the server sends the browser on
  to it, with the HTTPS port the server uses. That starts once the address
  is fixed. A server that was set up without one sends nobody on (decision
  2616).
- **The set-up warns when the address does not lead to this server**
  (decision 2595), and lets the admin go on anyway: a name may be made
  later, or be known only to the router. This holds for a number address
  that is not one of the server's too (decision 2599).
- **A `.local` name and a Tailscale address may be chosen too** (decision
  2596). Only what can lead no other device to the server is refused, such
  as `localhost` or an address with a mistake in its form.
- **The set-up asks for it in one field,** "Address", under the name and
  the time zone (decision 2597). It is filled with the number address of
  now, with the advice under it.
- **The Tailscale address is the exception** (decision 2579). `/app` opened
  there stays there, and so do the links of an admin panel or a certificate
  page that is open there. The household's address may not be reachable from
  away.
- **The server's certificate names it,** next to the addresses of the
  machine. When it is chosen, the server serves a new certificate at once.
- **The installed apps use it too,** and still try the other addresses they
  know. The server tells it first, with the kind `household`. A chosen
  Tailscale address, a number or a `.ts.net` name, keeps the kind `tailscale` and its place after the home
  addresses, so that a device still changes to home when it comes home.
- **Moving to a new address comes later,** for every client (decision
  2552). It is
  [issue 907](https://github.com/ianwijma/virtual-assistant/issues/907).

## Finding home at home and away

A device that is set up once keeps finding home by itself. This holds for
the installed apps. A browser ties the web app and all it keeps to the one
address it was opened at. See
[web app](../clients/web-voice.md#where-it-opens).

- **The server tells its addresses** to every signed-in device, with
  `session.server_addresses`: after each sign-in, and to all of them when
  they change. Each address has a kind: `household`
  ([the household's address](#the-households-address)), `home`, `home_name`
  (the computer's `.local` name) or `tailscale`. Loopback and link-local
  addresses, and those of container and virtual machine networks, are left
  out. The server looks at its own addresses every 10 seconds, so a
  Tailscale that starts after the server is found too.
- **The device keeps one row per address,** in the table
  `server_addresses`, with the server's key fingerprint. The address it was
  set up with stays in there, whatever the server tells.
- **Home first, the others right next to it.** The device tries the
  addresses in the order household, home, home name, Tailscale. The next one starts
  after 300 milliseconds, or at once when the one before fails. The first
  that answers with the right key is used, and the others are dropped.
- **The key is checked before anything is sent.** Another device on the
  server's old address, a server in another home with the same address
  range, or the page of a hotel's network has another key. The device
  drops it during the TLS handshake and goes on with the next address. The
  sign-in is never sent to it. Only an address a person types, with no key
  known, trusts the first key it sees, and only that address is tried. That
  key is kept only after a Heem server has welcomed the device.
- **When the network changes** the device notices within 3 seconds: its
  own address towards the server is another one. It asks the system for
  that and sends nothing. It then sends a ping on the open connection.
  Only when that stays silent for 5 seconds, or has ended, it connects
  again at once. A connection that still works goes on, also when a cable,
  a VPN or a new IPv6 address changes the way of the next one.
- **A name may give more than one address,** an old and a new one. Each is
  tried up to and including the key.
- **Coming home.** A device on Tailscale changes to the home address as
  soon as home answers, but not during a conversation or while a timer
  rings.
- **Changing address is not a sign-out.** The sign-in belongs to the
  server's key, not to an address. The device's copy, its outbox and its
  alarms stay as they are.
- **A conversation ends when the network changes** in the middle of it.
  The device is connected again within seconds and the person asks again.
  A conversation that goes on is
  [issue 890](https://github.com/ianwijma/virtual-assistant/issues/890).

## When home cannot be reached

A desktop client, a phone or tablet app or a web app that reaches the
server by none of its addresses works from its saved copy, keeps what can wait in its
outbox and says that home is out of reach. The admin panel stores no household data
or system setting in the browser, only session-related things in the
tab's temporary storage, and says that the server cannot be reached. See [data and sync](data-and-sync.md).

## Ports and addresses

- **HTTPS on port 443** serves the admin panel, the
  [web app](../clients/web-voice.md) at the path `/app`, and the
  connection at the path `/connection`.
- **Plain HTTP on port 80** serves one page only: the certificate of the
  server's own certificate authority as a download, with the steps to
  trust it, and the buttons "Open web app" and "Open admin panel" to the
  HTTPS address (decision 2614). This is where a browser gets the
  certificate authority. It looks like the other pages of Heem, light and
  dark, with the logo and with pictures of the steps (decision 2615). Its
  three cards are download, trust and open (decision 2618). The second one
  shows the steps of the device the page is opened on, as far as the browser
  tells which that is, and those of another device with a touch. The
  pictures are drawn for now, and real screenshots replace them later
  (decision 2619). The page is one file that works in a browser without
  scripts. `/app` shows the same page, for who types the address without
  `https` (decision 2617).
- **Both ports can be changed** when the server is started.
- **The server listens on every address of the machine,** IPv4 and
  IPv6, a Tailscale address included.
- **The certificate names every address** of the machine. When they change,
  the server signs a new one with the same key and serves it at once,
  without a restart.

## Certificates

- **Native apps** need no web certificate. They pin the server's key at
  pairing.
- **The server's key** is the public key of the server's certificate. It
  is made once and kept, so it stays the same when the certificate is
  renewed. Its fingerprint is the SHA-256 of that public key. A native
  app pins the fingerprint, and an invite or a QR code carries it. See
  [pairing](pairing.md#finding-the-server).
- **Browsers** need HTTPS to use the microphone. For now the browser
  pages use the server's own certificate authority, which each browser
  device trusts once and which needs no internet. After the first
  release, and once the web address is chosen, a household can get a
  name of its own with a public certificate, as Plex does. The project
  runs the small DNS service this needs. It is optional for a household,
  and the server's own certificate authority stays the way without it.
- **The certificate comes over plain HTTP, without a code to compare**
  (decision 2584). Somebody on the home network could hand out a false one.
  That is accepted for now, for the admin panel and the web app alike. Who
  wants to can open "Check the certificate first" on the page: it tells how to
  compare the fingerprint with the server's log (decision 2620).
- **Voice in a browser** needs HTTPS that the browser already trusts, which
  means the server's own certificate installed on that device. A browser
  without it gets no microphone. A certificate that browsers already
  trust, which the public name per household gives, lifts that.

## Verified and assumed

Verified on 25 November 2026:

- `tailscale-rs` is version 0.7.1 and experimental. It does not support
  Android or iOS.
- `libtailscale` is an official C library that covers iOS and Android.

Assumed, needing a build to confirm:

- `libtailscale` works from a Rust core on phones.

## Open questions

- A device that is connected over Tailscale comes back home. When does it
  change to the home address?
  Reading: as soon as home answers there, but not in the middle of a
  conversation or while a timer rings. (To confirm.)
