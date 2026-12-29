# Proofs of the assistant's window

They run the real desktop app on test desktops and check the assistant's own
window. No test in CI sees that window. The design is in
[desktop](../../../docs/design/technical/clients/desktop.md#the-assistants-window).

```sh
scripts/linux-glue/assistant-window/run-window-proofs.sh Heem.AppImage [OUT]
```

- **It needs** Docker. It uses the images and the shared part of
  [the proofs of the cards](../cards/README.md).
- **The app** is an AppImage. The workflow "Desktop" builds one for a pull
  request that changes this folder or the packaging, as its artifact
  `desktop`: `gh run download RUN_ID -n desktop`.
- **It takes** about three minutes, and is safe to run on a computer in use: each
  case has a container of its own with a virtual screen, without a network or
  a sound device.

| Case | Desktop | What it checks |
|---|---|---|
| `mutter` | GNOME 42's window manager on X11 | The app opens the launcher and no other window, and a list of the device's own copy opens in it. The launcher opens the assistant; the three sizes, their place and which stays on top; closing hides it; it opens again in the size used last. A person drags the launcher's edge: it gets wider, stays open and keeps that size. The settings open in a window of their own, and closing it asks first when something changed. The icon opens the launcher |
| `openbox` | A light window manager on X11 | The same |
| `sway` | Wayland | It opens, changes its size and closes, and has the app's id |
| `signs` | A light window manager on X11, with a sound server that starts late and a stand-in that says whether the computer is locked | The start at login is set once a person is signed in, opens no window and finds the speaker when the sound server comes; a talk key shows the bar without taking the keyboard, and it goes again; the tray says why nothing is heard; the microphone and the speaker are found again after the sound server was gone; a second start opens the launcher |
| `tray-mutter`, `tray-openbox` | As `mutter` and `openbox` | A start in the tray opens no window. The key opens the launcher, with the keyboard, and a list of the device's own copy opens in it |
| `setup-mutter`, `setup-openbox` | As `mutter` and `openbox` | The set-up goes on with its last step. It ends by itself, as home does not answer: the launcher opens, with the keyboard, the window of the set-up goes, and a list opens |

Not covered: a conversation, as there is no server; GNOME on Wayland and KDE;
several screens.

Remove the images afterwards with
`docker rmi heem-assistant-desktops heem-card-desktops heem-card-mutter`.
