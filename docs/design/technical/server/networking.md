# Networking

The home network, remote access and certificates. Part of
[the server design](README.md).

Status: draft.

## Home network by default

By default devices are given only the home-network address of the server.
Data stays in the house unless the household chooses otherwise.

## Remote access

Remote access is opt-in, through Tailscale, and is hidden behind one
`tailnet` crate with three backends. The server listens on every address
of the machine, a Tailscale address included. Switching remote access on
is what gives devices the Tailscale address.

1. **The installed Tailscale app.** Works on every platform now. The
   server is reached on its Tailscale address.
2. **Embedded `tailscale-rs`,** on the server and the desktop, as an
   experimental setting.
3. **Embedded `libtailscale`,** on phones, if it proves workable from the
   Rust core.

A device stores the server's home-network address and its Tailscale
address at pairing, and tries the home network first.

An embedded Tailscale keeps its node state (keys, login) in its own
state folder inside the data folder, in the library's own format, like
the vendor tools. The vault holds only the auth key, which is used once.

## When home cannot be reached

A desktop client or a phone or tablet app that reaches the server by
neither address works from its saved copy, keeps what can wait in its
outbox and says that home is out of reach. The admin panel stores no household data
or system setting in the browser, only session-related things in the
tab's temporary storage, and says that the server cannot be reached. See [data and sync](data-and-sync.md).

## Ports and addresses

- **HTTPS on port 443** serves the admin panel and the connection, at
  the path `/connection`.
- **Plain HTTP on port 80** serves one page only: the certificate of the
  server's own certificate authority as a download, with the steps to
  trust it, and a link to the HTTPS address. This is where a browser
  gets the certificate authority.
- **Both ports can be changed** when the server is started.
- **The server listens on every address of the machine,** IPv4 and
  IPv6, a Tailscale address included. Remote access only decides whether
  that address is given out to devices.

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
- **A browser that is not set up** can reach the guest assistant when the
  household setting allows guest access. Voice is a separate condition:
  it needs HTTPS that the browser already trusts, which means the
  server's own certificate installed on that device. The voice page comes
  after the first release; the admin panel is the browser client of the
  first release. A guest on a browser
  without it gets no microphone. A certificate that browsers already
  trust, which the public name per household gives, lifts that. See
  [pairing](pairing.md).

## Verified and assumed

Verified on 25 November 2026:

- `tailscale-rs` is version 0.7.1 and experimental. It does not support
  Android or iOS.
- `libtailscale` is an official C library that covers iOS and Android.

Assumed, needing a build to confirm:

- `libtailscale` works from a Rust core on phones.

## Open questions

1. In the package "Tailscale": what counts as "a test client outside the
   home network" for its "Done when"? (The development machine has one
   network; the package does not say how the client gets outside it.)
   Reading: a client in a network of its own on the development machine
   (a container that joins the tailnet with the test key) that can reach
   the server only on the server's tailnet address. A test from a real
   outside network, such as a phone on mobile data, is not part of the
   package.
