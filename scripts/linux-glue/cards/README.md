# Proofs of the notification cards

They run the real desktop app on test desktops and check the window of its
notification cards. No test in CI sees that window. The design is in
[desktop](../../../docs/design/technical/clients/desktop.md#notifications).

## How to run

```sh
scripts/linux-glue/cards/run-card-proofs.sh Heem.AppImage [OUT]
```

- **It needs** Docker, and `bun` for the stand-in server. The first run downloads
  the packages of the two images.
- **The app** is an AppImage. The workflow "Desktop" builds one for a pull request
  that changes the packaging, as its artifact `desktop`:
  `gh run download RUN_ID -n desktop`.
- **It takes** about five minutes. The checks are printed, and the pictures and
  the app's logs are in `OUT` (a new temporary folder when left out).
- **It is safe to run on a computer in use.** Each case has a container of its own
  with a virtual screen, without a network or a sound device. It opens no window
  and makes no sound outside.

Remove the images afterwards with
`docker rmi heem-card-desktops heem-card-mutter`.

## The cases

| Case | Desktop | What it checks |
|---|---|---|
| `mutter` | GNOME 42's window manager on X11 | The card shows with the main window closed, takes no focus, a click stops the ring, and it shows over a full-screen window |
| `mutter-early-close` | The same | The same, with the main window closed as soon as it is there |
| `openbox` | A light window manager on X11 | The same, without the full-screen window: a known limit |
| `sway`, `sway-early-close` | Wayland with the layer shell | The card shows, also over a full-screen window |
| `weston` | Wayland without the layer shell, as GNOME | A ringing timer is a system notification |
| `removed-sign-in` | GNOME 42's window manager on X11 | The server refuses the sign-in: the card goes, and nothing rings after it |

## On GNOME with Wayland

Our GNOME extension places the window there. That has a proof of its own, on
GNOME 42, 50 and 51, each in about a minute:

```sh
scripts/linux-glue/gnome-cards-proof.sh                        # with a stand-in window
APPIMAGE=Heem.AppImage scripts/linux-glue/gnome-cards-proof.sh # with the real app
```

The first checks the place, two screens, the keyboard, a click, a full-screen
window, and that a shared screen can be seen in PipeWire. The second checks that
the real app uses it, and hides the label of a timer while the screen is shared.
`EXTENSION=folder` runs it with an older extension, to see that the app brings it
up to date.

## How it works

`proofs/common.sh` starts the app once, so that it makes its store, and then
writes a signed-in device and its timers into it. There is no real server:
`refusing-server.ts` only says that it knows no device. A change of the tables
`timers`, `signed_in_device`, `signed_in_person` or `kept_sign_in` may need a
change there.

Not covered: sound, a real lock and unlock, several screens, and a notification
or a clipboard item that comes from a server.
