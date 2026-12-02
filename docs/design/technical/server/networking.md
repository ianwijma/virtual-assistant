# Networking

The home network, remote access and certificates. Part of
[the server design](README.md).

Status: draft.

## Home network by default

By default the server is reachable only on the home network. Data stays in
the house unless the household chooses otherwise.

## Remote access

Remote access is opt-in, through Tailscale, and is hidden behind one
`tailnet` crate with three backends:

1. **The installed Tailscale app.** Works on every platform now. The
   server also listens on its Tailscale address.
2. **Embedded `tailscale-rs`,** on the server and the desktop, as an
   experimental setting.
3. **Embedded `libtailscale`,** on phones, if it proves workable from the
   Rust core.

A device stores the server's home-network address and its Tailscale
address at pairing, and tries the home network first.

## When home cannot be reached

A desktop client or a phone or tablet app that reaches the server by
neither address works from its saved copy, keeps what can wait in its
outbox and says that home is out of reach. The admin panel stores nothing
in the browser and says that the server cannot be reached. See [data and sync](data-and-sync.md).

## Certificates

- **Native apps** need no web certificate. They pin the server's key at
  pairing.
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

- On which ports does the server listen, and where does a browser get
  the server's certificate authority? Suggested answer: HTTPS on port
  443, for the admin panel and for the connection, at the path
  `/connection`. Plain HTTP on port 80 serves one page only: the
  certificate of the server's own certificate authority as a download,
  with the steps to trust it, and a link to the HTTPS address. Both ports
  can be changed when the server is started.
- What is "the server's key" that a native app pins and an invite
  carries, and how is the server named on mDNS? Suggested answer: the
  fingerprint is the SHA-256 of the public key of the server's
  certificate. That key is made once and kept, so the fingerprint stays
  the same when the certificate is renewed. The mDNS service is
  `_heem._tcp`, and its record holds the household's name, the
  fingerprint and the protocol version.
- On which network addresses does the server listen? It listens on every
  IPv4 address of the machine now, which includes a Tailscale address
  before remote access is switched on, and it does not listen on IPv6
  although mDNS may give out an IPv6 address.
