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
  device trusts once and which needs no internet. A name per household
  with a public certificate, as Plex does, can be added later. It would
  need the project's web address and a small DNS service run by the
  project.
- **A browser that is not set up** can reach the guest assistant when the
  household setting allows guest access. Voice is a separate condition:
  it needs HTTPS that the browser already trusts, which means the
  server's own certificate installed on that device. A guest on a browser
  without it gets no microphone. A certificate that browsers already
  trust, which the public name per household would give, lifts that. See
  [pairing](pairing.md).

## Verified and assumed

Verified on 25 November 2026:

- `tailscale-rs` is version 0.7.1 and experimental. It does not support
  Android or iOS.
- `libtailscale` is an official C library that covers iOS and Android.

Assumed, needing a build to confirm:

- `libtailscale` works from a Rust core on phones.

## Open questions

- A name per household with a public certificate, for browsers, so that
  nobody has to trust the server's own certificate authority. It needs
  the project's web address and a small DNS service run by the project.
  This is for after the first release.

  Suggested answer: yes, after the first release and once the web address is
  chosen. The project runs the small DNS service. It is optional for a
  household, and the server's own certificate authority stays the way
  without it.
